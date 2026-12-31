#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# The PASS and FAIL lines of the check scripts.
# lib/htpc.sh sources this file.

# Checks

HTPC_CHECKS_FAILED=0

check_pass() {
	printf 'PASS %s\n' "$*"
}

check_fail() {
	printf 'FAIL %s\n' "$*"
	HTPC_CHECKS_FAILED=1
}

# Runs a command quietly and records PASS or FAIL with the description.
check() {
	local description="$1"
	shift
	if "$@" >/dev/null 2>&1; then
		check_pass "${description}"
	else
		check_fail "${description}"
	fi
}

checks_done() {
	exit "${HTPC_CHECKS_FAILED}"
}
