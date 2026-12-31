#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# What setup.sh does with the answers: the components, the configuration
# file, the builds and the next steps.
# setup.sh sources this file. It declares the variables of the answers, so
# the linter cannot see them here.
# shellcheck disable=SC2004,SC2154

# The browser on the home screen, if the system has one
browser_entry() {
	local entry
	for entry in org.mozilla.firefox.desktop firefox.desktop; do
		if [[ -f "/usr/share/applications/${entry}" || -f "/var/lib/flatpak/exports/share/applications/${entry}" ]]; then
			printf '%s\n' "${entry}"
			return 0
		fi
	done
}

# The components and the home screen follow from the answers.
plan_install() {
	local -a list=(codecs bigscreen audio-driver audio-passthrough)
	local -a apps=()
	local app
	if [[ "${answer[SETUP_DOLBY_VISION]}" == yes ]]; then
		list+=(kernel-dv cb1)
	elif [[ "${answer[SETUP_KODI]}" == yes ]]; then
		list+=(cb1)
	fi
	if [[ "${answer[SETUP_JELLYFIN]}" == yes ]]; then
		list+=(jellyfin-mpv-shim)
		apps+=(com.github.iwalton3.jellyfin-mpv-shim.desktop)
	fi
	[[ "${answer[SETUP_YOUTUBE]}" == yes ]] && { list+=(youtube-tv); apps+=(htpc-youtube-tv.desktop); }
	if [[ -n "${answer[ANDROID_APPS]}" ]]; then
		list+=(waydroid android-apps)
		for app in ${answer[ANDROID_APPS]}; do
			apps+=("htpc-android-${app}.desktop")
		done
	fi
	[[ "${answer[SETUP_KODI]}" == yes ]] && { list+=(kodi-dv); apps+=(htpc-kodi.desktop); }
	[[ "${answer[SETUP_REMOTE]}" == air-mouse && -n "${answer[AIR_MOUSE_USB_IDS]}" ]] && list+=(remote-keys)
	[[ -n "${answer[WAKE_ON_LAN_MACS]}" ]] && list+=(network-wake)
	[[ "${answer[SETUP_POWER_KEY]}" == yes ]] && list+=(power-key)
	[[ "${answer[SETUP_CONTROL]}" == yes ]] && list+=(control-api)
	[[ "${answer[SETUP_AIRPLAY]}" == yes ]] && list+=(airplay)
	app="$(browser_entry || true)"
	[[ -n "${app}" ]] && apps+=("${app}")
	list+=(home-screen)
	components="${list[*]}"
	home_apps="${apps[*]}"
}

# A minimal Fedora image has no Python, and the script that writes the
# configuration file needs it.
ensure_python() {
	command -v python3 >/dev/null 2>&1 && return 0
	install_packages "${HTPC_REPO_ROOT}/setup/base"
}

write_config() {
	local formats="ac3 eac3 truehd dts dts-hd" mpv=system
	[[ "${answer[SETUP_AV_RECEIVER]}" == no ]] && formats="ac3 eac3"
	[[ "${answer[SETUP_DOLBY_VISION]}" == yes ]] && mpv=cb1
	local -a pairs=(
		"COMPONENTS=${components}"
		"HOME_SCREEN_APPS=${home_apps}"
		"AUDIO_PASSTHROUGH_FORMATS=${formats}"
		"JELLYFIN_MPV=${mpv}"
	)
	local key
	ensure_python
	while IFS='|' read -r key _; do
		[[ "${key}" == SETUP_* ]] && continue
		# A skipped question keeps the value of the example file.
		applies "${key}" || continue
		pairs+=("${key}=${answer[${key}]}")
	done < <(questions)
	python3 -I "${HTPC_REPO_ROOT}/lib/set-config.py" "${HTPC_CONFIG}" "${example}" "${pairs[@]}" "${extra[@]}"
	info "Wrote ${HTPC_CONFIG}"
}

# The CB1 build, Kodi and the kernel are large builds. The scripts run in
# containers of the Fedora release of this machine.
build_missing() {
	local release cb1_dir kernel_dir need_cb1=no need_kodi=no nvr
	[[ "$(distribution_family)" == fedora ]] ||
		fail "The builds of CB1, Kodi and the kernel exist only for Fedora. See docs/distributions.md."
	release="$(fedora_release)"
	cb1_dir="${answer[CB1_BUILD_DIR]}"
	kernel_dir="${answer[KERNEL_PACKAGES_DIR]}"
	[[ " ${components} " == *" cb1 "* && ! -f "${cb1_dir}/x86-linux-htpc-cb1-fc${release}.tar.gz" ]] && need_cb1=yes
	[[ " ${components} " == *" kodi-dv "* && ! -f "${cb1_dir}/x86-linux-htpc-kodi-fc${release}.tar.gz" ]] && need_kodi=yes
	if [[ "${need_cb1}" == yes || "${need_kodi}" == yes ]]; then
		install_packages "${HTPC_REPO_ROOT}/setup/builds"
		if [[ "${need_kodi}" == yes ]]; then
			"${HTPC_REPO_ROOT}/cb1/build-in-container.sh" "${release}" "${cb1_dir}"
		else
			"${HTPC_REPO_ROOT}/cb1/build-in-container.sh" --no-kodi "${release}" "${cb1_dir}"
		fi
	fi
	if [[ " ${components} " == *" kernel-dv "* ]] && ! compgen -G "${kernel_dir}/kernel-core-*.htpc.*.rpm" >/dev/null; then
		install_packages "${HTPC_REPO_ROOT}/setup/builds"
		nvr="$("${HTPC_REPO_ROOT}/kernel/newest-fedora-kernel.sh" "${release}")"
		"${HTPC_REPO_ROOT}/kernel/build-in-container.sh" "${nvr}" "${kernel_dir}"
	fi
}

next_steps() {
	printf '\n== Next steps\n'
	if [[ "${answer[SETUP_JELLYFIN]}" == yes ]]; then
		printf '1. Log the HTPC in to Jellyfin: sudo components/jellyfin-mpv-shim/login.sh\n'
		printf '   It shows a code. Approve it in another Jellyfin client: user menu, Quick Connect.\n'
	fi
	printf '2. Restart the computer. The TV then shows Plasma Bigscreen.\n'
	printf '   Then run sudo ./install.sh home-screen. It needs the running session to hide the rows and to bind the Home key.\n'
	[[ " ${components} " == *" kernel-dv "* ]] &&
		printf '3. The patched kernel starts once. If the system works, run sudo ./install.sh kernel-dv to keep it.\n'
	[[ "${answer[SETUP_HOME_ASSISTANT]}" == yes ]] &&
		printf -- '- Home Assistant: read docs/home-assistant.md.\n'
	[[ "${answer[SETUP_POWER_KEY]}" == yes ]] &&
		printf -- '- Power key: read docs/power-key.md. With a webhook, add the automation of Home Assistant that it shows.\n'
	[[ "${answer[SETUP_CONTROL]}" == yes ]] &&
		printf -- '- Control API: read docs/control-api.md. Home Assistant finds the DLNA renderer by itself.\n'
	[[ "${answer[SETUP_AIRPLAY]}" == yes ]] &&
		printf -- '- AirPlay: read docs/airplay.md. The receiver shows in the AirPlay list of iPhones and Macs on the same network.\n'
	[[ "${answer[SETUP_CEC]}" == yes ]] &&
		printf -- '- CEC: the project has no CEC component yet. Read docs/cec.md.\n'
	[[ -n "${answer[ANDROID_APPS]}" ]] &&
		printf -- '- Sign in to the Android apps and to YouTube on the TV.\n'
	return 0
}
