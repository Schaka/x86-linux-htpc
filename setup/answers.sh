#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# How setup.sh gets the answers: from the terminal, from a file or from an
# earlier run.
# setup.sh sources this file. It declares the variables of the answers, so
# the linter cannot see them here.
# shellcheck disable=SC2004,SC2154

print_defaults() {
	local key default
	while IFS='|' read -r key _ default _; do
		[[ "${default}" == @* ]] && default="$("${default#@}")"
		answer[${key}]="${default}"
		printf '%s=%s\n' "${key}" "${default}"
	done < <(questions)
}

# On a second run, the choices of the last run follow from COMPONENTS and
# the audio formats of the configuration file.
earlier_choice() {
	local key="$1" installed
	[[ -f "${HTPC_CONFIG}" ]] || return 1
	installed=" $(config_get COMPONENTS) "
	[[ "${installed}" != "  " ]] || return 1
	has() { [[ "${installed}" == *" $1 "* ]] && printf 'yes\n' || printf 'no\n'; }
	case "${key}" in
	SETUP_JELLYFIN) has jellyfin-mpv-shim ;;
	SETUP_DOLBY_VISION) has kernel-dv ;;
	SETUP_KODI) has kodi-dv ;;
	SETUP_YOUTUBE) has youtube-tv ;;
	SETUP_CONTROL) has control-api ;;
	SETUP_POWER_KEY) has power-key ;;
	SETUP_AIRPLAY) has airplay ;;
	SETUP_REMOTE) [[ "$(has remote-keys)" == yes ]] && printf 'air-mouse\n' || printf 'keyboard\n' ;;
	SETUP_AV_RECEIVER) [[ " $(config_get AUDIO_PASSTHROUGH_FORMATS) " == *" truehd "* ]] && printf 'yes\n' || printf 'no\n' ;;
	*) return 1 ;;
	esac
}

ask() {
	local key="$1" text="$2" default="$3" allowed="$4" value earlier
	if [[ "${key}" != SETUP_* && -f "${HTPC_CONFIG}" ]] && grep -q "^${key}=" "${HTPC_CONFIG}"; then
		# A second run keeps the values of the last run as defaults.
		default="$(config_get "${key}")"
	elif earlier="$(earlier_choice "${key}")"; then
		default="${earlier}"
	elif [[ "${default}" == @* ]]; then
		default="$("${default#@}")"
	fi
	if [[ "${interactive}" == no ]]; then
		value="${given[${key}]-${default}}"
		valid "${key}" "${value}" "${allowed}" || fail "The answer ${key}=${value} is not valid."
		answer[${key}]="${value}"
		printf '%s=%s\n' "${key}" "${value}"
		return 0
	fi
	printf '\n%s\n' "${text}"
	[[ "${key}" == AIR_MOUSE_USB_IDS ]] && { printf 'USB devices of this machine:\n'; describe_usb_devices; }
	while true; do
		read -r -p "${key} [${default}]: " value
		value="${value:-${default}}"
		valid "${key}" "${value}" "${allowed}" && break
	done
	answer[${key}]="${value}"
}

read_answers() {
	local line key value
	[[ -r "${answers_file}" ]] || fail "Cannot read ${answers_file}."
	while IFS= read -r line || [[ -n "${line}" ]]; do
		[[ "${line}" =~ ^[[:space:]]*(#|$) ]] && continue
		[[ "${line}" =~ ^[[:space:]]*([A-Z][A-Z0-9_]*)=(.*)$ ]] || fail "Not KEY=value in ${answers_file}: ${line}"
		key="${BASH_REMATCH[1]}"
		value="${BASH_REMATCH[2]}"
		value="${value%\"}"
		value="${value#\"}"
		given[${key}]="${value}"
	done <"${answers_file}"
	for key in "${!given[@]}"; do
		questions | cut -d'|' -f1 | grep -qx "${key}" && continue
		# Other keys of the configuration file go into it unchanged.
		grep -q "^${key}=" "${example}" ||
			fail "${answers_file} has the unknown key ${key}. See ./setup.sh --questions and htpc.conf.example."
		extra+=("${key}=${given[${key}]}")
	done
}

ask_all() {
	local key text default allowed
	while IFS='|' read -r key text default allowed; do
		applies "${key}" || continue
		ask "${key}" "${text}" "${default}" "${allowed}"
	done < <(questions)
	# A skipped question keeps an empty answer, so later steps can read it.
	while IFS='|' read -r key _; do
		[[ -v "answer[${key}]" ]] || answer[${key}]=""
	done < <(questions)
}
