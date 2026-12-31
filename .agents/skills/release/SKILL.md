---
name: release
description: Use when you make a release of this project. A release is a tag that publishes htpc-control with a written message.
---

# Make a release

A release is a tag `vX.Y.Z` on `main`. The workflow `.github/workflows/release.yml` runs the checks of CI at that tag, builds `htpc-control` and publishes it with its OpenAPI document.

1. Set `version` in `control/Cargo.toml` to `X.Y.Z`.
2. Run `cargo build` in `control/`, so that `Cargo.lock` follows.
3. Write the message of the release into `.github/releases/X.Y.Z.md`. Write it for a person who uses the HTPC: what changes for them, and what they must do. Load the skill `simple-english`.
4. Merge these changes into `main`.
5. Tag the merged commit with `vX.Y.Z` and push the tag.

The workflow refuses a tag that differs from the version in `control/Cargo.toml`, and a tag without a message. A run by hand, without a tag, builds everything and publishes nothing.

A release is never a prerelease, also with a suffix such as `-beta1`. The component `control-api` downloads from the latest release, and GitHub leaves prereleases out of it.
