// SPDX-License-Identifier: AGPL-3.0-only
//! The one way to run another program and wait for it. Each program has a
//! time limit, `RUN_LIMIT`, and is stopped when it passes it, so no request
//! and no poll waits without end.

use std::process::{Output, Stdio};
use std::time::Duration;

use tokio::process::Command;

use crate::error::{Error, Result};

/// The programs that the service runs only send a message, so they end in
/// less than a second.
const RUN_LIMIT: Duration = Duration::from_secs(20);

/// Runs the command to its end and returns its status and output.
pub(crate) async fn run(command: &mut Command) -> Result<Output> {
    run_within(command, RUN_LIMIT).await
}

async fn run_within(command: &mut Command, limit: Duration) -> Result<Output> {
    let program = command.as_std().get_program().to_string_lossy().into_owned();
    command.stdin(Stdio::null()).kill_on_drop(true);
    tokio::time::timeout(limit, command.output())
        .await
        .map_err(|_elapsed| Error::player(format!("{program} did not end in {limit:?}.")))?
        .map_err(|error| Error::player(format!("Cannot run {program}: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn returns_status_and_output() {
        let output = run(Command::new("sh").args(["-c", "echo out; echo err >&2; exit 3"])).await.unwrap();
        assert_eq!(output.status.code(), Some(3));
        assert_eq!(output.stdout, b"out\n");
        assert_eq!(output.stderr, b"err\n");
    }

    #[tokio::test]
    async fn stops_a_program_at_the_limit() {
        let error = run_within(Command::new("sleep").arg("30"), Duration::from_millis(100)).await.unwrap_err();
        assert!(error.message.contains("sleep did not end"), "{error}");
    }

    #[tokio::test]
    async fn names_a_program_that_does_not_exist() {
        let error = run(&mut Command::new("htpc-no-such-program")).await.unwrap_err();
        assert!(error.message.contains("Cannot run htpc-no-such-program"), "{error}");
    }
}
