# The Rust rules in x86-linux-htpc

`SKILL.md` in this folder holds the rules. It is a copy of the file that other Rust projects of the maintainer share, without a change. Do not edit it here. This file names what belongs to this project alone, and it wins where the two differ.

## The crate

`control/` is one crate, `htpc-control`, in edition 2024, with a library and a binary. It is not a workspace. `src/main.rs` reads the arguments and calls one function of `src/lib.rs`. The doc comment of `lib.rs` names the parts. The lint table is `[lints]` in `control/Cargo.toml`, and `control/clippy.toml` holds what tests may do. The settings of rustfmt are in `control/rustfmt.toml`, and `control/rust-toolchain.toml` fixes the version. `control/deny.toml` holds the rules of `cargo deny check`.

## Homes

| Question | Home |
|---|---|
| A program that the service runs and waits for | `process.rs`: `process::run`, with its time limit |
| A program that keeps running, such as an app | `apps::run_detached` |
| A lock of a `std::sync::Mutex` | `sync.rs` |
| A cast from seconds to whole numbers | `numbers.rs` |
| A value of the configuration file | `config.rs`. Its test compares it with `config_get` of `lib/htpc/config.sh`. |
| The folder of a test | `testing::Folder`, which removes itself |
| Text in XML | `dlna/xml.rs` |

## What holds for this project alone

- Errors are the type `Error` of `error.rs`, with the enum `ErrorKind`, because the REST API and the DLNA renderer turn the kind into their answer. `anyhow` is for the start of the service.
- A message of `Error` is a sentence for a person, with a capital and a full stop, because the API and the apps show it.
- Tests of a whole cast are in `src/workflow_tests.rs` and not in `tests/`, because they replace the start of a program, which the public surface of the crate does not allow.
- The service has no authentication, by design. It is for the local network.
- `process::run` stops the program that it started, but not the programs that this program started. The programs that the service runs are small senders that start none. A program that starts others needs `apps::run_detached`, where systemd ends the whole group.
- A change of what a player answers gets a test with a real answer, with missing, null and unknown fields.
- The project has no git calls, no file locks and no text for models. The rules of `SKILL.md` for these do not apply.

## Examples of each form

- An error that names the next step: `Config::load` and `wake_tv`.
- A decision apart from effects, with a table test: `dial/ssdp.rs`, `is_phone_search`.
- An answer of another program as a typed struct: `players/kodi.rs`.
- A program replaced by a closure in a test: `players::mpv::Spawner`.
