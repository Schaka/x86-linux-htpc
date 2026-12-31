#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# The reader of the configuration file.
# lib/htpc.sh sources this file.

# Configuration

# Prints the value of KEY from the configuration file, or the default value.
# The file is parsed, not sourced, so a wrong line cannot run a command.
config_get() {
	local key="$1" default="${2:-}" line value
	if [[ -r "${HTPC_CONFIG}" ]]; then
		line="$(grep -E "^[[:space:]]*${key}=" "${HTPC_CONFIG}" | tail -n 1 || true)"
		if [[ -n "${line}" ]]; then
			value="${line#*=}"
			value="${value%\"}"
			value="${value#\"}"
			printf '%s\n' "${value}"
			return 0
		fi
	fi
	printf '%s\n' "${default}"
}

# The same, but an empty value also gives the default. For the keys that
# htpc-control reads, which treats an empty value this way.
config_value() {
	local value
	value="$(config_get "$1")"
	printf '%s\n' "${value:-$2}"
}

config_require() {
	local key="$1" value
	value="$(config_get "${key}")"
	[[ -n "${value}" ]] || fail "Set ${key} in ${HTPC_CONFIG}. htpc.conf.example describes it."
	printf '%s\n' "${value}"
}
