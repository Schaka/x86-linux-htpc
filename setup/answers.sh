#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# Which questions apply, which answers are valid, and how setup.sh gets them.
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

# Questions that do not apply to the earlier answers are skipped.
applies() {
	case "$1" in
	JELLYFIN_SERVER_URL | JELLYFIN_PLAYER_NAME) [[ "${answer[SETUP_JELLYFIN]}" == yes ]] ;;
	TWITCH_PROXY_URL) [[ " ${answer[ANDROID_APPS]} " == *" s0undtv "* ]] ;;
	AIR_MOUSE_USB_IDS) [[ "${answer[SETUP_REMOTE]}" == air-mouse ]] ;;
	POWER_WEBHOOK_URL) [[ "${answer[SETUP_POWER_KEY]}" == yes ]] ;;
	POWER_OFF_COMMAND) [[ "${answer[SETUP_POWER_KEY]}" == yes && -z "${answer[POWER_WEBHOOK_URL]}" ]] ;;
	SETUP_BUILD | CB1_BUILD_DIR | KERNEL_PACKAGES_DIR)
		[[ "${answer[SETUP_DOLBY_VISION]}" == yes || "${answer[SETUP_KODI]}" == yes ]]
		;;
	*) true ;;
	esac
}

valid() {
	local key="$1" value="$2" allowed="$3" item
	if [[ -n "${allowed}" && " ${allowed} " != *" ${value} "* ]]; then
		printf 'Answer one of: %s\n' "${allowed}" >&2
		return 1
	fi
	case "${key}" in
	HTPC_USER)
		getent passwd "${value}" >/dev/null || {
			printf 'The user %s does not exist. Create it first, for example with useradd -m.\n' "${value}" >&2
			return 1
		}
		;;
	DISPLAY_MODE)
		[[ "${value}" =~ ^[0-9]+x[0-9]+@[0-9.]+$ ]] || {
			printf 'Use WIDTHxHEIGHT@RATE, for example 3840x2160@60.\n' >&2
			return 1
		}
		;;
	POWER_WEBHOOK_URL)
		[[ -z "${value}" || "${value}" =~ ^https?://[^[:space:]]+$ ]] || {
			printf 'Use an address that starts with http:// or https://.\n' >&2
			return 1
		}
		;;
	POWER_OFF_COMMAND)
		[[ "${value}" != *'"'* ]] || {
			printf 'Use single quotes inside the command. The configuration file cannot hold a double quote.\n' >&2
			return 1
		}
		;;
	JELLYFIN_SERVER_URL)
		[[ "${value}" =~ ^https?://[^[:space:]]+$ ]] || {
			printf 'Use an address that starts with http:// or https://.\n' >&2
			return 1
		}
		;;
	ANDROID_APPS)
		for item in ${value}; do
			read_package_list "${HTPC_REPO_ROOT}/components/android-apps/files/apps.conf" |
				awk -v name="${item}" '$1 == name {found = 1} END {exit !found}' || {
				printf 'Unknown app: %s\n' "${item}" >&2
				return 1
			}
		done
		;;
	AIR_MOUSE_USB_IDS)
		for item in ${value}; do
			[[ "${item}" =~ ^[0-9a-fA-F]{4}:[0-9a-fA-F]{4}$ ]] || {
				printf 'Use VENDOR:PRODUCT, for example 1234:abcd.\n' >&2
				return 1
			}
		done
		;;
	WAKE_ON_LAN_MACS)
		for item in ${value}; do
			[[ "${item}" =~ ^([0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}$ ]] || {
				printf 'Use the form 00:00:5e:00:53:01.\n' >&2
				return 1
			}
		done
		;;
	esac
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
