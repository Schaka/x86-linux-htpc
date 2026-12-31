// SPDX-License-Identifier: AGPL-3.0-only
//! The command line of htpc-control:
//!
//!   htpc-control [serve]   runs the service
//!   htpc-control openapi   prints the OpenAPI document as YAML

#![cfg_attr(not(test), deny(clippy::too_many_lines))]

use std::process::ExitCode;

const USAGE: &str = "Usage: htpc-control [serve | openapi | --version]";
/// The exit status for a command line that is wrong
const USAGE_ERROR: u8 = 2;

#[tokio::main]
async fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        None | Some("serve") => htpc_control::serve().await,
        Some("openapi") => print_openapi(),
        Some("--version") => {
            println!("htpc-control {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("Unknown command {other}. {USAGE}");
            ExitCode::from(USAGE_ERROR)
        }
    }
}

fn print_openapi() -> ExitCode {
    match htpc_control::openapi_yaml() {
        Ok(yaml) => {
            print!("{yaml}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ERROR: {error:#}");
            ExitCode::FAILURE
        }
    }
}
