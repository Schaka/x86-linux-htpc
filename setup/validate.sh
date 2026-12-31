#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# Which questions apply, and which answers are valid.
# setup.sh sources this file. It declares the variables of the answers, so
# the linter cannot see them here.
# shellcheck disable=SC2004,SC2154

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
