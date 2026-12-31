#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# What runs as the HTPC user or changes its home folder.
# lib/htpc.sh sources this file.

# The HTPC user

htpc_user() {
	config_require HTPC_USER
}

htpc_user_home() {
	getent passwd "$(htpc_user)" | cut -d: -f6
}

# Copies a file into the home folder of the HTPC user. The copy runs as that
# user, so the new folders and the file belong to the user, not to root.
install_user_file() {
	local source="$1" relative_target="$2" mode="${3:-0644}" target
	target="$(htpc_user_home)/${relative_target}"
	if [[ -f "${target}" ]] && cmp -s "${source}" "${target}"; then
		return 0
	fi
	# The user cannot read a private temporary file of root.
	chmod a+r "${source}"
	runuser -u "$(htpc_user)" -- install -D -m "${mode}" "${source}" "${target}"
	info "Installed ${target}"
}

# Installs a systemd user unit for the HTPC user and enables it for the
# target in its WantedBy line. The symbolic link is what "systemctl --user
# enable" makes, but this works also while the user is not logged in.
enable_user_service() {
	local unit_file="$1" name wanted_by link
	name="$(basename "${unit_file}")"
	wanted_by="$(sed -n 's/^WantedBy=//p' "${unit_file}")"
	[[ -n "${wanted_by}" ]] || fail "${name} has no WantedBy line."
	install_user_file "${unit_file}" ".config/systemd/user/${name}"
	# A running user manager reads a changed unit only after a reload.
	run_as_htpc_user systemctl --user daemon-reload 2>/dev/null || true
	link=".config/systemd/user/${wanted_by}.wants/${name}"
	if [[ ! -L "$(htpc_user_home)/${link}" ]]; then
		runuser -u "$(htpc_user)" -- mkdir -p "$(htpc_user_home)/$(dirname "${link}")"
		runuser -u "$(htpc_user)" -- ln -s "../${name}" "$(htpc_user_home)/${link}"
		info "Enabled ${name} for ${wanted_by}"
	fi
}

disable_user_service() {
	local name="$1" home
	home="$(htpc_user_home)"
	find "${home}/.config/systemd/user" -path "*.wants/${name}" -delete 2>/dev/null || true
	remove_file "${home}/.config/systemd/user/${name}"
}

# Sets keys in a JSON file of the HTPC user and keeps all other keys.
# Each argument is KEY=VALUE, with VALUE in JSON, for example fullscreen=true.
merge_user_json() {
	local relative_target="$1"
	shift
	runuser -u "$(htpc_user)" -- python3 "${HTPC_REPO_ROOT}/lib/merge-json.py" \
		"$(htpc_user_home)/${relative_target}" "$@"
}

# Runs a command as the HTPC user, with the variables that systemctl --user
# and other session tools need to find the session of that user.
run_as_htpc_user() {
	local user uid
	user="$(htpc_user)"
	uid="$(id -u "${user}")" || fail "The user ${user} from HTPC_USER does not exist."
	runuser -u "${user}" -- env \
		XDG_RUNTIME_DIR="/run/user/${uid}" \
		DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/${uid}/bus" \
		"$@"
}
