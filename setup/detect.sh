#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# setup.sh sources this file.

# Detection. Each function prints a default for this machine. The functions
# read sysfs, which every Linux distribution has, and need no package.

detect_user() {
	if [[ -n "${SUDO_USER:-}" && "${SUDO_USER}" != root ]]; then
		printf '%s\n' "${SUDO_USER}"
	else
		getent passwd | awk -F: '$3 >= 1000 && $3 < 60000 {print $1; exit}'
	fi
}

detect_hdmi_output() {
	local status name first=""
	for status in /sys/class/drm/card*-HDMI-A-*/status; do
		[[ -f "${status}" ]] || continue
		name="$(basename "$(dirname "${status}")")"
		name="${name#card*-}"
		[[ -n "${first}" ]] || first="${name}"
		if [[ "$(cat "${status}")" == connected ]]; then
			printf '%s\n' "${name}"
			return 0
		fi
	done
	printf '%s\n' "${first:-HDMI-A-1}"
}

# sysfs lists the modes of the EDID with the preferred mode first, but
# without the refresh rate. 60 Hz fits each TV.
detect_display_mode() {
	local modes size=""
	modes="$(compgen -G "/sys/class/drm/card*-${answer[HDMI_OUTPUT]:-HDMI-A-1}/modes" | head -n 1 || true)"
	[[ -n "${modes}" ]] && size="$(head -n 1 "${modes}" 2>/dev/null || true)"
	printf '%s@60\n' "${size:-3840x2160}"
}

# The audio device of the PCI bus has the SOF driver in front. Other
# machines load the SOF modules too, but use snd_hda_intel.
detect_audio_driver() {
	local driver
	for driver in /sys/bus/pci/devices/*/driver; do
		if [[ "$(basename "$(readlink -f "${driver}")")" == sof-audio-pci* ]]; then
			printf 'hda\n'
			return 0
		fi
	done
	printf 'default\n'
}

# An air mouse receiver is one USB device with a keyboard and a mouse
# interface (HID boot protocols 1 and 2). Many wireless keyboards look the
# same, so the user confirms the list.
detect_air_mouse() {
	local device ids=""
	for device in /sys/bus/usb/devices/*; do
		[[ -f "${device}/idVendor" ]] || continue
		if grep -qx 01 "${device}"/*/bInterfaceProtocol 2>/dev/null &&
			grep -qx 02 "${device}"/*/bInterfaceProtocol 2>/dev/null; then
			ids+="$(cat "${device}/idVendor"):$(cat "${device}/idProduct") "
		fi
	done
	printf '%s\n' "${ids% }"
}

describe_usb_devices() {
	local device
	for device in /sys/bus/usb/devices/*; do
		[[ -f "${device}/idVendor" && -f "${device}/product" ]] || continue
		printf '  %s:%s  %s\n' "$(cat "${device}/idVendor")" "$(cat "${device}/idProduct")" "$(cat "${device}/product")"
	done
}
