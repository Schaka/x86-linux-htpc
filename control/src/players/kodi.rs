// SPDX-License-Identifier: AGPL-3.0-only
//! Controls Kodi through its JSON-RPC interface on TCP port 9090.
//!
//! The component kodi-dv lets Kodi accept JSON-RPC from localhost only.
//! The TCP interface sends JSON objects without a separator, and also
//! sends notifications between the answers, so the reader takes one
//! complete object after the other and keeps the one with its ID.

use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::error::{Error, Result};
use crate::numbers::whole;
use crate::status::{PlayState, Source, Status};

const PORT: u16 = 9090;
const TIMEOUT: Duration = Duration::from_secs(3);
const REQUEST_ID: i64 = 1;
const READ_SIZE: usize = 8192;

/// One object that Kodi sends. A notification has no ID.
#[derive(Deserialize)]
struct Answer {
    id: Option<i64>,
    error: Option<Value>,
    #[serde(default)]
    result: Value,
}

#[derive(Deserialize)]
struct ActivePlayer {
    playerid: i64,
}

/// A time that the player of Kodi reports
#[derive(Default, Deserialize)]
#[serde(default)]
struct KodiTime {
    hours: f64,
    minutes: f64,
    seconds: f64,
    milliseconds: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Properties {
    time: Option<KodiTime>,
    totaltime: Option<KodiTime>,
    speed: Option<f64>,
}

/// The media of the player. Kodi gives -1 for an unknown season or episode.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Item {
    title: String,
    label: Option<String>,
    showtitle: String,
    season: Option<i64>,
    episode: Option<i64>,
}

#[derive(Deserialize)]
struct ItemAnswer {
    #[serde(default)]
    item: Item,
}

pub(crate) async fn running() -> bool {
    super::port_open(PORT).await
}

pub(crate) async fn call(method: &str, params: Value) -> Result<Value> {
    tokio::time::timeout(TIMEOUT, call_without_timeout(method, params)).await.map_err(|_elapsed| Error::player("Kodi did not answer in time."))?
}

async fn call_without_timeout(method: &str, params: Value) -> Result<Value> {
    let mut stream = TcpStream::connect(("127.0.0.1", PORT)).await.map_err(|_refused| Error::offline("Kodi does not run."))?;
    let request = json!({"jsonrpc": "2.0", "id": REQUEST_ID, "method": method, "params": params});
    stream.write_all(request.to_string().as_bytes()).await?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; READ_SIZE];
    loop {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Err(Error::player("Kodi closed the connection."));
        }
        buffer.extend_from_slice(chunk.get(..read).unwrap_or_default());
        let mut objects = serde_json::Deserializer::from_slice(&buffer).into_iter::<Answer>();
        let mut consumed = 0;
        // The last object can be incomplete. It stays in the buffer until
        // the next read completes it.
        while let Some(Ok(answer)) = objects.next() {
            consumed = objects.byte_offset();
            if answer.id == Some(REQUEST_ID) {
                if let Some(error) = answer.error {
                    return Err(Error::player(format!("Kodi refused {method}: {error}")));
                }
                return Ok(answer.result);
            }
        }
        buffer.drain(..consumed);
    }
}

async fn query<T: DeserializeOwned>(method: &str, params: Value) -> Result<T> {
    let result = call(method, params).await?;
    serde_json::from_value(result).map_err(|error| Error::player(format!("Kodi gave an unknown answer to {method}: {error}")))
}

async fn active_player() -> Result<Option<i64>> {
    let players: Vec<ActivePlayer> = query("Player.GetActivePlayers", json!({})).await?;
    Ok(players.first().map(|player| player.playerid))
}

async fn required_player() -> Result<i64> {
    active_player().await?.ok_or_else(Error::nothing_plays)
}

/// The media that Kodi plays, or None in the menus
pub(crate) async fn status() -> Result<Option<Status>> {
    let Some(player) = active_player().await? else {
        return Ok(None);
    };
    let properties: Properties = query("Player.GetProperties", json!({"playerid": player, "properties": ["time", "totaltime", "speed"]})).await?;
    let answer: ItemAnswer = query("Player.GetItem", json!({"playerid": player, "properties": ["title", "showtitle", "season", "episode", "file"]})).await?;
    let item = answer.item;
    let title = non_empty(&item.title).map(String::from).or_else(|| item.label.clone());
    let state = if properties.speed == Some(0.0) { PlayState::Paused } else { PlayState::Playing };
    Ok(Some(Status {
        source: Source::Kodi,
        state,
        title,
        subtitle: episode_line(&item),
        position: properties.time.as_ref().map(seconds),
        duration: properties.totaltime.as_ref().map(seconds).filter(|d| *d > 0.0),
        ..Status::default()
    }))
}

pub(crate) async fn open(file: &str) -> Result<()> {
    call("Player.Open", json!({"item": {"file": file}})).await?;
    Ok(())
}

pub(crate) async fn set_paused(paused: bool) -> Result<()> {
    let player = required_player().await?;
    call("Player.PlayPause", json!({"playerid": player, "play": !paused})).await?;
    Ok(())
}

pub(crate) async fn stop() -> Result<()> {
    let player = required_player().await?;
    call("Player.Stop", json!({"playerid": player})).await?;
    Ok(())
}

pub(crate) async fn seek(position: f64) -> Result<()> {
    let player = required_player().await?;
    call("Player.Seek", json!({"playerid": player, "value": {"time": kodi_time(position)}})).await?;
    Ok(())
}

/// Kodi then exits, and its launcher switches back to Plasma.
pub(crate) async fn quit() -> Result<()> {
    call("Application.Quit", json!({})).await?;
    Ok(())
}

/// The address of a Jellyfin item in the add-on "Jellyfin for Kodi". The
/// add-on starts at the position of the parameter timestamp, in seconds.
/// Without it, the add-on starts at the beginning.
pub(crate) fn jellyfin_addon_file(item_id: &str, start: Option<f64>) -> String {
    let id = item_id.replace('-', "");
    match start.filter(|start| *start >= 1.0) {
        Some(start) => format!("plugin://plugin.video.jellyfin/?mode=play&id={id}&timestamp={}", whole(start)),
        None => format!("plugin://plugin.video.jellyfin/?mode=play&id={id}"),
    }
}

fn non_empty(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.is_empty())
}

/// "Series, S1 E2" for an episode
fn episode_line(item: &Item) -> Option<String> {
    let show = non_empty(&item.showtitle)?;
    match (item.season, item.episode) {
        (Some(season), Some(episode)) if season >= 0 && episode >= 0 => Some(format!("{show}, S{season} E{episode}")),
        _ => Some(show.to_string()),
    }
}

fn seconds(time: &KodiTime) -> f64 {
    time.hours * 3600.0 + time.minutes * 60.0 + time.seconds + time.milliseconds / 1000.0
}

/// A Kodi time for a position in seconds. A negative position becomes 0.
/// Kodi takes whole numbers only.
fn kodi_time(position: f64) -> Value {
    let millis = whole((position * 1000.0).round());
    json!({"hours": millis / 3_600_000, "minutes": millis / 60_000 % 60, "seconds": millis / 1000 % 60, "milliseconds": millis % 1000})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_times() {
        let time = kodi_time(3725.25);
        assert_eq!(time, json!({"hours": 1, "minutes": 2, "seconds": 5, "milliseconds": 250}));
        assert!((seconds(&serde_json::from_value(time).unwrap()) - 3725.25).abs() < f64::EPSILON);
    }

    #[test]
    fn reads_answers_with_missing_odd_and_unknown_fields() {
        let properties: Properties = serde_json::from_value(json!({"speed": 0, "time": {"seconds": -1}, "cached": true})).unwrap();
        assert!(properties.totaltime.is_none());
        assert!((seconds(&properties.time.unwrap()) + 1.0).abs() < f64::EPSILON);
        let answer: ItemAnswer = serde_json::from_value(json!({"item": {"label": "file.mkv", "type": "unknown", "id": 3}})).unwrap();
        assert_eq!(answer.item.label.as_deref(), Some("file.mkv"));
        assert_eq!(episode_line(&answer.item), None);
    }

    #[test]
    fn writes_addon_files() {
        assert_eq!(jellyfin_addon_file("0123-abcd", Some(90.7)), "plugin://plugin.video.jellyfin/?mode=play&id=0123abcd&timestamp=90");
        assert_eq!(jellyfin_addon_file("0123abcd", Some(0.5)), "plugin://plugin.video.jellyfin/?mode=play&id=0123abcd");
    }

    #[test]
    fn writes_episode_lines() {
        let episode: Item = serde_json::from_value(json!({"showtitle": "Show", "season": 1, "episode": 2})).unwrap();
        assert_eq!(episode_line(&episode).as_deref(), Some("Show, S1 E2"));
        let movie: Item = serde_json::from_value(json!({"showtitle": "", "season": -1, "episode": -1})).unwrap();
        assert_eq!(episode_line(&movie), None);
    }
}
