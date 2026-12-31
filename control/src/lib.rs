// SPDX-License-Identifier: AGPL-3.0-only
//! htpc-control: the REST API, the DLNA renderer and the DIAL launcher of
//! the HTPC.
//!
//! The parts, from the outside to the inside:
//!
//! - `api`, `dlna` and `dial` take the requests of Home Assistant, the apps
//!   and the phones.
//! - `control` decides which player plays and sends it the commands.
//! - `players`, `apps` and `desktop` talk to the programs on the HTPC, and
//!   `process` runs them.
//! - `status`, `error` and `config` are the types that all parts share.
//! - `server` puts the parts together and runs them.

#![cfg_attr(not(test), deny(clippy::too_many_lines))]

mod api;
mod apps;
mod config;
mod control;
mod desktop;
mod dial;
mod dlna;
mod error;
mod numbers;
mod players;
mod process;
mod server;
mod status;
mod sync;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod workflow_tests;

pub use server::{openapi_yaml, serve};
