#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# The messages of the scripts, and the check for root.
# lib/htpc.sh sources this file.

# Messages

info() {
	printf '%s\n' "$*"
}

warn() {
	printf 'WARNING: %s\n' "$*" >&2
}

fail() {
	printf 'ERROR: %s\n' "$*" >&2
	exit 1
}

require_root() {
	[[ "${EUID}" -eq 0 ]] || fail "Run this script as root."
}
