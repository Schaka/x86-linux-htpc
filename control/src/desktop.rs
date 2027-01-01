// SPDX-License-Identifier: AGPL-3.0-only
//! The session of the TV: the screen of the players, the windows of the apps
//! and the Flatpak apps.

use std::future::Future;
use std::path::Path;
use std::time::Duration;

use tokio::process::Command;

use crate::process;

const SCRIPT_NAME: &str = "htpc-control-home";

/// The KWin script of minimize_windows
const MINIMIZE_SCRIPT: &str = "for (const w of workspace.windowList()) {
    if (w.normalWindow && !w.minimized) w.minimized = true;
}
";

/// KWin runs the script after the call returns. The script must stay
/// loaded until then.
const SCRIPT_RUN_TIME: Duration = Duration::from_millis(500);

/// The file that names the VT in front
pub(crate) const ACTIVE_VT: &str = "/sys/class/tty/tty0/active";
/// The VT of the CB1 mpv. components/jellyfin-mpv-shim/install.sh sets it.
const PLAYER_VT: &str = "tty8";
const CLOSE_CHECKS: u32 = 10;
const CLOSE_CHECK_INTERVAL: Duration = Duration::from_millis(500);

/// Frees the screen when the CB1 mpv still holds it without media, as with
/// the library screen of jellyfin-mpv-shim. Then Plasma is not visible, and
/// Kodi does not start. Asks until another VT is in front, because the shim
/// can open its window a moment after a stop.
pub(crate) async fn free_player_screen<F: Future<Output = ()>>(active_vt: &Path, ask: impl Fn() -> F) {
    for _ in 0..CLOSE_CHECKS {
        match tokio::fs::read_to_string(active_vt).await {
            Ok(vt) if vt.trim() == PLAYER_VT => ask().await,
            Ok(_) | Err(_) => return,
        }
        tokio::time::sleep(CLOSE_CHECK_INTERVAL).await;
    }
    tracing::warn!("the player screen did not close. Restart the service jellyfin-mpv-shim.");
}

/// Asks htpc-screen.run to close an idle window of its mpv
pub(crate) async fn close_idle_player_window() {
    // pkill ends with 1 when no script runs, which is no error.
    if let Err(error) = process::run(Command::new("pkill").args(["--signal", "URG", "--full", "scripts/htpc-screen\\.run"])).await {
        tracing::warn!("cannot ask the player to close its window: {error}");
    }
}

/// Minimizes all app windows through a KWin script. The home screen of
/// Plasma Bigscreen is the desktop, so it shows when no app window is open.
/// The shortcut of the Home key toggles the home screen, and Bigscreen
/// reports no state, so a toggle could hide the home screen instead.
pub(crate) async fn minimize_windows(runtime_dir: &Path) {
    let path = runtime_dir.join(format!("{SCRIPT_NAME}.js"));
    if let Err(error) = tokio::fs::write(&path, MINIMIZE_SCRIPT).await {
        tracing::warn!("cannot write the KWin script {}: {error}", path.display());
        return;
    }
    // A script of an earlier call with the same name blocks the load.
    unload_script().await;
    let script_path = path.display().to_string();
    let loaded = kwin_scripting(&["loadScript", "ss", &script_path, SCRIPT_NAME]).await;
    // busctl prints the answer as its type and value, for example "i 3".
    let script_id = loaded.as_deref().and_then(|answer| answer.split_whitespace().nth(1)).filter(|id| id.chars().all(|c| c.is_ascii_digit()));
    if let Some(script_id) = script_id {
        let object = format!("/Scripting/Script{script_id}");
        busctl(&["call", "org.kde.KWin", &object, "org.kde.kwin.Script", "run"]).await;
        tokio::time::sleep(SCRIPT_RUN_TIME).await;
    }
    unload_script().await;
    if let Err(error) = tokio::fs::remove_file(&path).await {
        tracing::debug!("cannot remove {}: {error}", path.display());
    }
}

/// Ends a Flatpak app with all its processes.
pub(crate) async fn kill_flatpak(app_id: &str) {
    match process::run(Command::new("flatpak").args(["kill", app_id])).await {
        Ok(output) if output.status.success() => {}
        Ok(output) => tracing::warn!("flatpak kill {app_id} failed: {}: {}", output.status, String::from_utf8_lossy(&output.stderr).trim()),
        Err(error) => tracing::warn!("{error}"),
    }
}

async fn unload_script() {
    kwin_scripting(&["unloadScript", "s", SCRIPT_NAME]).await;
}

/// Calls a method of the scripting interface of KWin.
async fn kwin_scripting(method_and_arguments: &[&str]) -> Option<String> {
    let mut args = vec!["call", "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting"];
    args.extend_from_slice(method_and_arguments);
    busctl(&args).await
}

/// Runs busctl on the session bus and returns its output.
async fn busctl(args: &[&str]) -> Option<String> {
    let output = process::run(Command::new("busctl").arg("--user").args(args)).await.inspect_err(|error| tracing::warn!("{error}")).ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::testing::Folder;

    /// Runs free_player_screen with a screen that closes after `closes_after`
    /// requests, and returns the number of requests.
    async fn requests(front: &str, closes_after: u32) -> u32 {
        let folder = Folder::new("player-screen");
        let file = folder.join("active");
        std::fs::write(&file, format!("{front}\n")).unwrap();
        let count = AtomicU32::new(0);
        free_player_screen(&file, || async {
            if count.fetch_add(1, Ordering::Relaxed) + 1 == closes_after {
                std::fs::write(&file, "tty1\n").unwrap();
            }
        })
        .await;
        count.load(Ordering::Relaxed)
    }

    #[tokio::test]
    async fn asks_until_the_player_screen_is_free() {
        assert_eq!(requests("tty1", 1).await, 0);
        assert_eq!(requests("tty9", 1).await, 0);
        assert_eq!(requests("tty8", 1).await, 1);
        assert_eq!(requests("tty8", 3).await, 3);
        assert_eq!(requests("tty8", u32::MAX).await, CLOSE_CHECKS);
    }
}
