// SPDX-License-Identifier: AGPL-3.0-only
//! The configuration file of the HTPC. The file is KEY=value lines and is
//! parsed as data, with the same rules as config_get in lib/htpc.sh.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

pub(crate) const DEFAULT_CONFIG: &str = "/etc/x86-linux-htpc/htpc.conf";
pub(crate) const DEFAULT_PORT: u16 = 8780;
const DEFAULT_NAME: &str = "HTPC";

/// The mpv program of jellyfin-mpv-shim, from JELLYFIN_MPV
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MpvBuild {
    /// The mpv package of the distribution
    #[default]
    System,
    /// The mpv with the CB1 Dolby Vision engine, on its own VT
    Cb1,
}

#[derive(Clone, Debug)]
pub(crate) struct Config {
    pub port: u16,
    pub dlna: bool,
    /// Whether phones find VacuumTube with DIAL, from CONTROL_DIAL
    pub dial: bool,
    /// The name in Home Assistant and in the DLNA apps
    pub name: String,
    /// The desktop IDs of the home screen, in their order
    pub home_screen_apps: Vec<String>,
    pub jellyfin_mpv: MpvBuild,
    pub home: PathBuf,
    /// The folder for the sockets and scripts of this service
    pub runtime_dir: PathBuf,
}

impl Config {
    /// A missing file gives the defaults, because the service also runs
    /// before the setup writes the file. A file that cannot be read and a
    /// value that does not parse are errors, so a typo never turns into a
    /// default.
    pub(crate) fn load(path: &Path) -> Result<Config> {
        // config_get reads bytes, so a comment in another encoding is no error.
        let text = match std::fs::read(path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
        };
        Config::from_values(&parse(&text)).with_context(|| format!("wrong value in {}", path.display()))
    }

    fn from_values(values: &HashMap<String, String>) -> Result<Config> {
        let get = |key: &str| values.get(key).map(String::as_str).unwrap_or_default();
        let name = [get("CONTROL_NAME"), get("JELLYFIN_PLAYER_NAME")]
            .into_iter()
            .find(|name| !name.is_empty())
            .map(String::from)
            .or_else(host_name)
            .unwrap_or_else(|| DEFAULT_NAME.into());
        Ok(Config {
            port: port(get("CONTROL_API_PORT"))?,
            dlna: switch("CONTROL_DLNA", get("CONTROL_DLNA"))?,
            dial: switch("CONTROL_DIAL", get("CONTROL_DIAL"))?,
            name,
            home_screen_apps: get("HOME_SCREEN_APPS").split_whitespace().map(String::from).collect(),
            jellyfin_mpv: mpv_build(get("JELLYFIN_MPV"))?,
            home: env_path("HOME").unwrap_or_else(|| "/".into()),
            runtime_dir: env_path("XDG_RUNTIME_DIR").unwrap_or_else(std::env::temp_dir),
        })
    }
}

/// An empty value means the default, as in htpc.conf.example.
fn port(value: &str) -> Result<u16> {
    if value.is_empty() {
        return Ok(DEFAULT_PORT);
    }
    match value.parse::<u16>() {
        Ok(port) if port > 0 => Ok(port),
        Ok(_) | Err(_) => bail!("CONTROL_API_PORT must be a port number, not {value}"),
    }
}

/// A setting that is on unless the value is "no"
fn switch(key: &str, value: &str) -> Result<bool> {
    match value {
        "" | "yes" => Ok(true),
        "no" => Ok(false),
        _ => bail!("{key} must be yes or no, not {value}"),
    }
}

fn mpv_build(value: &str) -> Result<MpvBuild> {
    match value {
        "" | "system" => Ok(MpvBuild::System),
        "cb1" => Ok(MpvBuild::Cb1),
        _ => bail!("JELLYFIN_MPV must be system or cb1, not {value}"),
    }
}

#[cfg(test)]
impl Config {
    /// The defaults, with a home folder for the files of a test
    pub(crate) fn for_test(home: PathBuf) -> Config {
        let mut config = Config::from_values(&HashMap::new()).expect("no value is wrong");
        config.name = "Test HTPC".into();
        config.runtime_dir = home.clone();
        config.home = home;
        config
    }
}

/// The last line of a key wins, and one pair of double quotes around the
/// value is removed.
fn parse(text: &str) -> HashMap<String, String> {
    text.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| valid_key(key))
        .map(|(key, value)| {
            let value = value.strip_suffix('"').unwrap_or(value);
            let value = value.strip_prefix('"').unwrap_or(value);
            (key.to_string(), value.to_string())
        })
        .collect()
}

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn host_name() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/hostname").ok().map(|name| name.trim().to_string()).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn parses_like_config_get() {
        let values = parse("# A=1\nA=2\nB=\"x y\"\n  C=3\nA=4\nbad line\n");
        assert_eq!(values["A"], "4");
        assert_eq!(values["B"], "x y");
        assert_eq!(values["C"], "3");
        assert!(!values.contains_key("bad line"));
    }

    #[test]
    fn reads_the_values() {
        let config = Config::from_values(&parse("CONTROL_NAME=Living room\nCONTROL_API_PORT=9000\nCONTROL_DLNA=no\nCONTROL_DIAL=no\nJELLYFIN_MPV=cb1\n")).unwrap();
        assert_eq!(config.name, "Living room");
        assert_eq!(config.port, 9000);
        assert!(!config.dlna);
        assert!(!config.dial);
        assert_eq!(config.jellyfin_mpv, MpvBuild::Cb1);
    }

    #[test]
    fn loads_a_file_that_is_not_utf8() {
        let folder = Folder::new("encoding");
        let file = folder.join("htpc.conf");
        std::fs::write(&file, b"# K\xfcche\nCONTROL_NAME=K\xfcche\nCONTROL_API_PORT=9000\n").unwrap();
        let config = Config::load(&file).unwrap();
        assert_eq!(config.port, 9000);
        assert_eq!(config.name, "K\u{fffd}che");
    }

    #[test]
    fn refuses_each_wrong_value() {
        for line in ["CONTROL_API_PORT=many", "CONTROL_API_PORT=0", "CONTROL_API_PORT=70000", "CONTROL_DLNA=No", "CONTROL_DIAL=off", "JELLYFIN_MPV=other"] {
            let error = Config::from_values(&parse(line)).unwrap_err().to_string();
            assert!(error.contains(line.split('=').next().unwrap()), "{line}: {error}");
        }
    }

    #[test]
    fn an_empty_value_is_the_default() {
        let config = Config::from_values(&parse("CONTROL_API_PORT=\nCONTROL_DLNA=\nCONTROL_DIAL=\"\"\nJELLYFIN_MPV=\n")).unwrap();
        assert_eq!(config.port, DEFAULT_PORT);
        assert!(config.dlna && config.dial);
        assert_eq!(config.jellyfin_mpv, MpvBuild::System);
    }

    /// The setup scripts read the same file with config_get of lib/htpc.sh.
    #[test]
    fn reads_a_file_as_config_get_does() {
        let lines = "# A=1\nA=2\nB=\"x y\"\n  C=3\nA=4\nbad line\nD=a=b\nE=\nF=\"open\nG='q'\n";
        let folder = Folder::new("parity");
        let file = folder.join("htpc.conf");
        std::fs::write(&file, lines).unwrap();
        let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lib/htpc.sh");
        let values = parse(lines);
        for key in ["A", "B", "C", "D", "E", "F", "G", "MISSING"] {
            let value = values.get(key).map(String::as_str);
            assert_eq!(shell(&library, &file, "config_get", key), value.unwrap_or("unset"), "{key}");
            // For the keys of control, an empty value is the default.
            assert_eq!(shell(&library, &file, "config_value", key), value.filter(|v| !v.is_empty()).unwrap_or("unset"), "{key}");
        }
    }

    /// One answer of a reader of lib/htpc.sh, with the default "unset"
    fn shell(library: &Path, file: &Path, function: &str, key: &str) -> String {
        let output = std::process::Command::new("bash")
            .args(["-c", "source \"$1\"; \"$2\" \"$3\" unset", "bash"])
            .arg(library)
            .args([function, key])
            .env("HTPC_CONFIG", file)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap().trim_end_matches('\n').to_string()
    }
}
