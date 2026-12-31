#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# Files of the system, the firewall and logind.
# lib/htpc.sh sources this file.

# Files

# Copies a file to the system and reports the change. A file with the same
# content stays untouched, so a second install run changes nothing.
install_file() {
	local source="$1" target="$2" mode="${3:-0644}"
	if [[ -f "${target}" ]] && cmp -s "${source}" "${target}"; then
		return 0
	fi
	install -D -m "${mode}" "${source}" "${target}"
	info "Installed ${target}"
}

remove_file() {
	local target="$1"
	if [[ -e "${target}" ]]; then
		rm -f "${target}"
		info "Removed ${target}"
	fi
}

# Firewall

# Allows one port or service in the zone, in the running and in the
# permanent configuration. A reload of firewalld would drop the runtime
# rules of other programs, for example the bridge of Waydroid, so the
# function never reloads. The arguments are the zone, the add option, the
# query option and a name for the message, for example
# firewall_allow public --add-port=80/tcp --query-port=80/tcp "port 80/tcp".
firewall_allow() {
	local zone="$1" add="$2" query="$3" name="$4" mode
	for mode in "" --permanent; do
		# shellcheck disable=SC2086 # mode is empty or one option
		if ! firewall-cmd ${mode} --zone="${zone}" "${query}" >/dev/null; then
			firewall-cmd ${mode} --zone="${zone}" "${add}" >/dev/null
			[[ -n "${mode}" ]] && info "Allowed ${name} in the firewall zone ${zone}"
		fi
	done
	return 0
}

# Takes back a rule of firewall_allow. The arguments are the zone, the
# remove option, the query option and a name for the message.
firewall_deny() {
	local zone="$1" remove="$2" query="$3" name="$4" mode
	for mode in "" --permanent; do
		# shellcheck disable=SC2086 # mode is empty or one option
		if firewall-cmd ${mode} --zone="${zone}" "${query}" >/dev/null; then
			firewall-cmd ${mode} --zone="${zone}" "${remove}" >/dev/null
			[[ -n "${mode}" ]] && info "Closed ${name} in the firewall zone ${zone}"
		fi
	done
	return 0
}

# logind

# The HTPC stays on at all times, so the component bigscreen makes logind
# ignore the power key, the sleep key, the lid and the idle time. Other
# components check the same file before they use such a key.
# shellcheck disable=SC2034 # the components use it
HTPC_LOGIND_DROPIN=/etc/systemd/logind.conf.d/x86-linux-htpc.conf

# True if the drop-in of this project sets KEY to ignore.
logind_ignores() {
	grep -qx "$1=ignore" "${HTPC_LOGIND_DROPIN}" 2>/dev/null
}
