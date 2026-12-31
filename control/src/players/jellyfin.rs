// SPDX-License-Identifier: AGPL-3.0-only
//! Plays Jellyfin items on jellyfin-mpv-shim through the Jellyfin server.
//!
//! The shim has no local API. It is a session on the Jellyfin server, and
//! the server sends it play commands. This service uses the login of the
//! shim, so it needs no own API key. The request carries only the token:
//! the server then takes the client and device names of the token, so the
//! requests count as the shim itself and add no second session.

use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::{Method, StatusCode, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};
use crate::numbers::whole_signed;
use crate::status::{PlayState, Source, Status};

const TICKS_PER_SECOND: f64 = 10_000_000.0;
const TIMEOUT: Duration = Duration::from_secs(5);
const SHIM_DIR: &str = ".config/jellyfin-mpv-shim";
/// The login of the add-on "Jellyfin for Kodi"
const KODI_ADDON_DATA: &str = ".kodi/userdata/addon_data/plugin.video.jellyfin/data.json";

/// A play state command of the Jellyfin remote control
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayCommand {
    Pause,
    Unpause,
    Stop,
}

impl PlayCommand {
    fn as_str(self) -> &'static str {
        match self {
            PlayCommand::Pause => "Pause",
            PlayCommand::Unpause => "Unpause",
            PlayCommand::Stop => "Stop",
        }
    }
}

pub(crate) struct Jellyfin {
    http: reqwest::Client,
    shim_dir: PathBuf,
    kodi_data: PathBuf,
}

struct Login {
    server: Url,
    token: String,
    user_id: String,
    device_id: String,
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The token stays out of the logs.
        f.debug_struct("Login").field("server", &self.server.as_str()).finish_non_exhaustive()
    }
}

/// A login of a Jellyfin client, as the shim and the Kodi add-on keep it
#[derive(Deserialize)]
struct Credential {
    address: Option<String>,
    #[serde(rename = "AccessToken")]
    token: Option<String>,
    #[serde(rename = "UserId")]
    user_id: Option<String>,
}

/// users.json of the shim
#[derive(Deserialize)]
struct Users {
    active: Option<String>,
    users: Option<Vec<User>>,
}

#[derive(Deserialize)]
struct User {
    id: Option<String>,
    device_id: Option<String>,
    credentials: Option<Vec<Credential>>,
}

/// conf.json of the shim
#[derive(Deserialize)]
struct ShimSettings {
    client_uuid: Option<String>,
}

/// data.json of the Kodi add-on
#[derive(Deserialize)]
struct AddonData {
    #[serde(rename = "Servers")]
    servers: Option<Vec<Credential>>,
}

/// A session on the Jellyfin server
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Session {
    id: String,
    now_playing_item: Option<Item>,
    play_state: Option<Playback>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Playback {
    is_paused: bool,
    position_ticks: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Item {
    id: Option<String>,
    name: Option<String>,
    series_name: Option<String>,
    parent_index_number: Option<i64>,
    index_number: Option<i64>,
    run_time_ticks: Option<f64>,
    user_data: Option<UserData>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct UserData {
    playback_position_ticks: f64,
}

impl Jellyfin {
    pub(crate) fn new(http: reqwest::Client, home: &Path) -> Jellyfin {
        Jellyfin { http, shim_dir: home.join(SHIM_DIR), kodi_data: home.join(KODI_ADDON_DATA) }
    }

    fn read_shim_file<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        read_json(&self.shim_dir.join(name))
    }

    /// The shim writes its login to users.json. Older versions of the shim
    /// write cred.json. The file is read for each request, because the shim
    /// writes a new token at a new login.
    fn login(&self) -> Result<Login> {
        let not_logged_in = || Error::offline("jellyfin-mpv-shim has no Jellyfin login.");
        // A users.json that does not parse is an error, and not a reason to
        // take the older login of cred.json.
        let (credential, device_id) = if let Some(users) = self.read_shim_file::<Users>("users.json")? {
            let user = active_user(users).ok_or_else(not_logged_in)?;
            (first_credential(user.credentials).ok_or_else(not_logged_in)?, user.device_id)
        } else {
            let credentials = self.read_shim_file::<Vec<Credential>>("cred.json")?;
            (first_credential(credentials).ok_or_else(not_logged_in)?, None)
        };
        let device_id = match device_id {
            Some(device_id) => device_id,
            None => self.read_shim_file::<ShimSettings>("conf.json")?.and_then(|settings| settings.client_uuid).ok_or_else(not_logged_in)?,
        };
        let address = credential.address.ok_or_else(not_logged_in)?;
        let server = Url::parse(&address).map_err(|error| Error::offline(format!("The Jellyfin address of jellyfin-mpv-shim is not valid: {error}")))?;
        Ok(Login { server, token: credential.token.ok_or_else(not_logged_in)?, user_id: credential.user_id.ok_or_else(not_logged_in)?, device_id })
    }

    fn request(&self, login: &Login, method: Method, path: &str) -> reqwest::RequestBuilder {
        self.http.request(method, endpoint(&login.server, path)).header("Authorization", format!("MediaBrowser Token=\"{}\"", login.token)).timeout(TIMEOUT)
    }

    async fn session(&self, login: &Login) -> Result<Option<Session>> {
        let sessions: Vec<Session> =
            self.request(login, Method::GET, "/Sessions").query(&[("deviceId", login.device_id.as_str())]).send().await?.error_for_status()?.json().await?;
        Ok(sessions.into_iter().next())
    }

    async fn online_session(&self, login: &Login) -> Result<Session> {
        self.session(login).await?.ok_or_else(|| Error::offline("The session of jellyfin-mpv-shim is not on the Jellyfin server."))
    }

    /// Sends a command to the session of the shim. The path follows
    /// /Sessions/ID/Playing.
    async fn send_to_session(&self, path: &str, query: &[(&str, String)]) -> Result<()> {
        let login = self.login()?;
        let session = self.online_session(&login).await?;
        self.request(&login, Method::POST, &format!("/Sessions/{}/Playing{path}", session.id)).query(query).send().await?.error_for_status()?;
        Ok(())
    }

    /// The media that the shim plays, or None
    pub(crate) async fn status(&self) -> Result<Option<Status>> {
        let login = self.login()?;
        let Some(session) = self.session(&login).await? else {
            return Ok(None);
        };
        let Some(item) = session.now_playing_item else {
            return Ok(None);
        };
        let play_state = session.play_state.unwrap_or_default();
        let state = if play_state.is_paused { PlayState::Paused } else { PlayState::Playing };
        Ok(Some(Status {
            source: Source::Jellyfin,
            state,
            title: item.name.clone(),
            subtitle: episode_line(&item),
            position: play_state.position_ticks.map(seconds),
            duration: item.run_time_ticks.map(seconds),
            image: item.id.as_ref().map(|id| endpoint(&login.server, &format!("/Items/{id}/Images/Primary")).into()),
            media_id: item.id,
            ..Status::default()
        }))
    }

    /// The resume position of the item for the Jellyfin user of the shim
    pub(crate) async fn resume_position(&self, item_id: &str) -> Result<Option<f64>> {
        let login = self.login()?;
        self.resume_position_of(&login, item_id).await
    }

    /// The resume position of the item for the Jellyfin user of the Kodi
    /// add-on. The add-on can use another user than the shim, and it does
    /// not resume by itself when it gets an item to play.
    pub(crate) async fn kodi_resume_position(&self, item_id: &str) -> Result<Option<f64>> {
        let login = self.kodi_login()?;
        self.resume_position_of(&login, item_id).await
    }

    fn kodi_login(&self) -> Result<Login> {
        let no_login = || Error::offline("The Kodi add-on Jellyfin for Kodi has no login.");
        let data: AddonData = read_json(&self.kodi_data)?.ok_or_else(no_login)?;
        let server = data.servers.and_then(|servers| servers.into_iter().next()).ok_or_else(no_login)?;
        let address = server.address.ok_or_else(no_login)?;
        let url = Url::parse(&address).map_err(|error| Error::offline(format!("The Jellyfin address of the Kodi add-on is not valid: {error}")))?;
        Ok(Login { server: url, token: server.token.ok_or_else(no_login)?, user_id: server.user_id.ok_or_else(no_login)?, device_id: String::new() })
    }

    async fn resume_position_of(&self, login: &Login, item_id: &str) -> Result<Option<f64>> {
        let path = format!("/Users/{}/Items/{item_id}", login.user_id);
        let response = self.request(login, Method::GET, &path).send().await?;
        if matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST) {
            return Err(Error::not_found(format!("Jellyfin has no item {item_id}.")));
        }
        let item: Item = response.error_for_status()?.json().await?;
        let ticks = item.user_data.unwrap_or_default().playback_position_ticks;
        Ok((ticks > 0.0).then(|| seconds(ticks)))
    }

    pub(crate) async fn play(&self, item_id: &str, start: Option<f64>) -> Result<()> {
        let mut query = vec![("playCommand", "PlayNow".to_string()), ("itemIds", item_id.to_string())];
        if let Some(start) = start {
            query.push(("startPositionTicks", ticks(start).to_string()));
        }
        self.send_to_session("", &query).await
    }

    pub(crate) async fn command(&self, command: PlayCommand) -> Result<()> {
        self.send_to_session(&format!("/{}", command.as_str()), &[]).await
    }

    pub(crate) async fn set_paused(&self, paused: bool) -> Result<()> {
        self.command(if paused { PlayCommand::Pause } else { PlayCommand::Unpause }).await
    }

    pub(crate) async fn seek(&self, position: f64) -> Result<()> {
        self.send_to_session("/Seek", &[("seekPositionTicks", ticks(position).to_string())]).await
    }

    /// The item ID of a stream address of the Jellyfin server of the shim,
    /// for example /Videos/ID/stream or /Items/ID/Download. Home Assistant
    /// and DLNA apps send such addresses. The shim then plays the item
    /// itself, and Jellyfin keeps the watched state and the resume position.
    pub(crate) fn item_id_from_url(&self, url: &Url) -> Option<String> {
        let login = self.login().ok()?;
        let same_server = url.host_str() == login.server.host_str() && url.port_or_known_default() == login.server.port_or_known_default();
        if !same_server {
            return None;
        }
        item_id_from_path(url.path())
    }
}

/// A Jellyfin item ID: 32 hex digits, with or without the dashes of a UUID
pub(crate) fn valid_item_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// The path on the server, also for a server under a base path such as
/// https://example.org/jellyfin
fn endpoint(server: &Url, path: &str) -> Url {
    let mut url = server.clone();
    let base = url.path().trim_end_matches('/').to_string();
    url.set_path(&format!("{base}{path}"));
    url
}

fn seconds(ticks: f64) -> f64 {
    ticks / TICKS_PER_SECOND
}

fn ticks(seconds: f64) -> i64 {
    whole_signed(seconds * TICKS_PER_SECOND)
}

/// A login file of another program. None when the file does not exist.
fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::offline(format!("Cannot read {}: {error}", path.display()))),
    };
    serde_json::from_str(&text).map(Some).map_err(|error| Error::offline(format!("The login file {} is not valid: {error}", path.display())))
}

/// The user that is active in the shim, or else the first user
fn active_user(users: Users) -> Option<User> {
    let Users { active, users } = users;
    let mut users = users.unwrap_or_default();
    let index = users.iter().position(|user| user.id == active).unwrap_or(0);
    (index < users.len()).then(|| users.swap_remove(index))
}

fn first_credential(credentials: Option<Vec<Credential>>) -> Option<Credential> {
    credentials?.into_iter().find(|credential| credential.token.is_some())
}

fn item_id_from_path(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    parts.windows(2).find_map(|pair| {
        let [kind, id] = pair else { return None };
        let media_path = matches!(kind.to_ascii_lowercase().as_str(), "videos" | "items" | "audio");
        (media_path && id.len() >= 32 && valid_item_id(id)).then(|| id.replace('-', "").to_lowercase())
    })
}

/// "Series, S1 E2" for an episode
fn episode_line(item: &Item) -> Option<String> {
    let series = item.series_name.as_deref()?;
    match (item.parent_index_number, item.index_number) {
        (Some(season), Some(episode)) => Some(format!("{series}, S{season} E{episode}")),
        _ => Some(series.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use serde_json::{Value, json};

    /// A new empty home folder for one test
    fn test_home(name: &str) -> Folder {
        let home = Folder::new(name);
        std::fs::create_dir_all(home.join(SHIM_DIR)).unwrap();
        home
    }

    fn write(path: PathBuf, value: &Value) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, value.to_string()).unwrap();
    }

    fn credential(address: &str, token: &str) -> Value {
        json!({"address": address, "AccessToken": token, "UserId": "user-1"})
    }

    #[test]
    fn reads_the_login_of_the_active_user() {
        let home = test_home("users");
        write(
            home.join(SHIM_DIR).join("users.json"),
            &json!({"active": "b", "users": [
                {"id": "a", "device_id": "dev-a", "credentials": [credential("http://a:8096", "ta")]},
                {"id": "b", "device_id": "dev-b", "credentials": [{"address": "x"}, credential("http://b:8096", "tb")]},
            ]}),
        );
        let login = Jellyfin::new(reqwest::Client::new(), &home).login().unwrap();
        assert_eq!(login.server.as_str(), "http://b:8096/");
        assert_eq!(login.token, "tb");
        assert_eq!(login.device_id, "dev-b");
        assert_eq!(login.user_id, "user-1");
    }

    #[test]
    fn reads_the_old_login_file() {
        let home = test_home("cred");
        write(home.join(SHIM_DIR).join("cred.json"), &json!([credential("https://example.org/jellyfin", "t")]));
        let jellyfin = Jellyfin::new(reqwest::Client::new(), &home);
        // Without conf.json, the shim has no device ID.
        assert_eq!(jellyfin.login().unwrap_err().kind, crate::error::ErrorKind::Offline);
        write(home.join(SHIM_DIR).join("conf.json"), &json!({"client_uuid": "dev-c"}));
        let login = jellyfin.login().unwrap();
        assert_eq!(login.device_id, "dev-c");
        assert_eq!(endpoint(&login.server, "/Sessions").as_str(), "https://example.org/jellyfin/Sessions");
    }

    #[test]
    fn reads_the_login_of_the_kodi_addon() {
        let home = test_home("kodi");
        let jellyfin = Jellyfin::new(reqwest::Client::new(), &home);
        assert!(jellyfin.kodi_login().is_err());
        write(home.join(KODI_ADDON_DATA), &json!({"Servers": [credential("http://k:8096", "tk")]}));
        let login = jellyfin.kodi_login().unwrap();
        assert_eq!(login.token, "tk");
        assert_eq!(login.server.host_str(), Some("k"));
    }

    #[test]
    fn a_broken_users_file_does_not_fall_back_to_the_older_login() {
        let home = test_home("broken");
        write(home.join(SHIM_DIR).join("cred.json"), &json!([credential("http://old:8096", "old")]));
        write(home.join(SHIM_DIR).join("conf.json"), &json!({"client_uuid": "dev"}));
        std::fs::write(home.join(SHIM_DIR).join("users.json"), "{not json").unwrap();
        let error = Jellyfin::new(reqwest::Client::new(), &home).login().unwrap_err();
        assert!(error.message.contains("users.json is not valid"), "{error}");
    }

    #[test]
    fn a_user_without_credentials_does_not_break_the_login() {
        let home = test_home("null");
        write(
            home.join(SHIM_DIR).join("users.json"),
            &json!({"active": "b", "users": [{"id": "a", "credentials": null}, {"id": "b", "device_id": "d", "credentials": [credential("http://b:8096", "t")]}]}),
        );
        assert_eq!(Jellyfin::new(reqwest::Client::new(), &home).login().unwrap().token, "t");
    }

    #[test]
    fn reads_a_session_with_missing_null_and_unknown_fields() {
        let sessions: Vec<Session> = serde_json::from_value(json!([
            {"Id": "s", "Client": "x", "PlayState": null, "NowPlayingItem": {"Id": "i", "Name": "Film", "IndexNumber": null, "UserData": null}},
            {"Id": "idle"},
        ]))
        .unwrap();
        let item = sessions[0].now_playing_item.as_ref().unwrap();
        assert_eq!(item.name.as_deref(), Some("Film"));
        assert_eq!(episode_line(item), None);
        assert!(sessions[1].now_playing_item.is_none());
    }

    #[test]
    fn checks_item_ids() {
        assert!(valid_item_id("0123abcd-ef01"));
        assert!(!valid_item_id(""));
        assert!(!valid_item_id("../etc"));
        assert_eq!(ticks(1.5), 15_000_000);
        assert!((seconds(15_000_000.0) - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn finds_item_ids_in_stream_paths() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(item_id_from_path(&format!("/Videos/{id}/stream.mkv")).as_deref(), Some(id));
        assert_eq!(item_id_from_path(&format!("/jellyfin/Items/{id}/Download")).as_deref(), Some(id));
        assert_eq!(item_id_from_path(&format!("/Audio/{id}/universal")).as_deref(), Some(id));
        assert_eq!(item_id_from_path("/Videos/short/stream"), None);
        assert_eq!(item_id_from_path("/web/index.html"), None);
    }

    #[test]
    fn writes_episode_lines() {
        let episode: Item = serde_json::from_value(json!({"SeriesName": "Show", "ParentIndexNumber": 1, "IndexNumber": 2})).unwrap();
        assert_eq!(episode_line(&episode).as_deref(), Some("Show, S1 E2"));
        assert_eq!(episode_line(&Item::default()), None);
    }

    #[test]
    fn keeps_the_base_path_of_the_server() {
        let server = Url::parse("https://example.org/jellyfin/").unwrap();
        assert_eq!(endpoint(&server, "/Sessions").as_str(), "https://example.org/jellyfin/Sessions");
    }

    #[test]
    fn picks_the_active_user() {
        let pick = |users: Value| active_user(serde_json::from_value(users).unwrap()).and_then(|user| user.id);
        assert_eq!(pick(json!({"active": "b", "users": [{"id": "a"}, {"id": "b"}]})).as_deref(), Some("b"));
        assert_eq!(pick(json!({"active": "c", "users": [{"id": "a"}]})).as_deref(), Some("a"));
        assert_eq!(pick(json!({"active": "c", "users": []})), None);
    }
}
