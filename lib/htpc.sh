#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# Shared functions for install.sh and the component scripts.
# Source this file. It does not run anything by itself.

# shellcheck disable=SC2034 # install.sh and the components use it
HTPC_REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HTPC_CONFIG="${HTPC_CONFIG:-/etc/x86-linux-htpc/htpc.conf}"

# shellcheck source=htpc/messages.sh
source "${HTPC_REPO_ROOT}/lib/htpc/messages.sh"
# shellcheck source=htpc/packages.sh
source "${HTPC_REPO_ROOT}/lib/htpc/packages.sh"
# shellcheck source=htpc/system.sh
source "${HTPC_REPO_ROOT}/lib/htpc/system.sh"
# shellcheck source=htpc/config.sh
source "${HTPC_REPO_ROOT}/lib/htpc/config.sh"
# shellcheck source=htpc/user.sh
source "${HTPC_REPO_ROOT}/lib/htpc/user.sh"
# shellcheck source=htpc/check.sh
source "${HTPC_REPO_ROOT}/lib/htpc/check.sh"
