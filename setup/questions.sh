#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# The questions of setup.sh, as one table.
# setup.sh sources this file.

# The questions, one per line: KEY|question|default|allowed values. An empty
# list of allowed values takes any text. The default can name a detect_
# function, which the script runs on this machine.
questions() {
	cat <<'LIST'
HTPC_USER|The user that logs in to the TV session automatically. The user must exist.|@detect_user|
HDMI_OUTPUT|The HDMI output of the TV.|@detect_hdmi_output|
DISPLAY_MODE|The output mode of the desktop as WIDTHxHEIGHT@RATE.|@detect_display_mode|
AUDIO_DRIVER|The HDMI audio driver: hda for machines with SOF audio (many laptops and Chromebooks), else default.|@detect_audio_driver|hda default
SETUP_AV_RECEIVER|Is an AV receiver between the HTPC and the TV? yes sends all audio formats unchanged. no sends only Dolby Digital and Dolby Digital Plus, which most TVs accept.|yes|yes no
SETUP_JELLYFIN|Play from a Jellyfin server with jellyfin-mpv-shim?|yes|yes no
JELLYFIN_SERVER_URL|The address of the Jellyfin server, for example http://192.0.2.10:8096.||
JELLYFIN_PLAYER_NAME|The name of the HTPC in the device list of Jellyfin. Empty: the host name.||
SETUP_DOLBY_VISION|Play Dolby Vision with the TV in its Dolby Vision mode? This needs the patched kernel and the CB1 build, an Intel GPU and a TV with Dolby Vision.|no|yes no
SETUP_KODI|Install Kodi with the CB1 engine as a second player? This needs the CB1 build.|no|yes no
SETUP_YOUTUBE|Install YouTube with the TV interface (VacuumTube)?|yes|yes no
ANDROID_APPS|The Android TV apps in Waydroid, separated by spaces: smarttube, s0undtv (Twitch), tizentube. Empty: no Waydroid.|smarttube s0undtv|
TWITCH_PROXY_URL|The proxy server of S0undTV that removes the Twitch ads. Empty: no proxy.|https://eu.luminous.dev/live/${channel}?allow_source=true&allow_audio_only=true&fast_bread=true|
SETUP_REMOTE|The remote: air-mouse for a 2.4 GHz air mouse that sends OK and Back as mouse buttons, keyboard for a remote, keyboard or mouse with normal keys.|keyboard|air-mouse keyboard
AIR_MOUSE_USB_IDS|The USB IDs of the air mouse receivers as VENDOR:PRODUCT, separated by spaces.|@detect_air_mouse|
SCREEN_EDGES|Actions in the screen corners of KWin: off stops the overview that a pointer in a corner opens.|off|on off
WAKE_ON_LAN_MACS|The MAC addresses of the TV for Wake-on-LAN, separated by spaces. Empty: no network wake.||
SETUP_POWER_KEY|Turn the TV and the AV receiver on and off with the power key of the remote? The HTPC itself stays on. The power key of an air mouse sends the sleep key.|no|yes no
POWER_WEBHOOK_URL|The address of a Home Assistant webhook that gets the power key, for example http://192.0.2.10:8123/api/webhook/ID. Empty: the HTPC turns the devices on and off itself.||
POWER_OFF_COMMAND|The shell command that turns the TV and the AV receiver off, for example a curl call to the network API of the receiver. Empty: no way to turn off. Wake-on-LAN turns the devices on.||
SETUP_BUILD|Build the missing CB1, Kodi and kernel packages on this machine now? This takes hours. no: put them into CB1_BUILD_DIR and KERNEL_PACKAGES_DIR yourself.|yes|yes no
CB1_BUILD_DIR|The folder for the archives of the CB1 build and of Kodi.|/var/tmp/htpc-cb1|
KERNEL_PACKAGES_DIR|The folder for the packages of the patched kernel.|/var/tmp/htpc-kernel|
SETUP_HOME_ASSISTANT|Does a Home Assistant server control the TV? The setup then shows the guide docs/home-assistant.md.|no|yes no
SETUP_CONTROL|Run the control API and the DLNA renderer? Home Assistant and the DLNA apps of the network can then start media on the HTPC and control it.|yes|yes no
SETUP_AIRPLAY|Run an AirPlay receiver? iPhones and Macs can then play audio and mirror the screen on the TV.|no|yes no
SETUP_CEC|Is a USB-CEC adapter connected? The setup then shows the guide docs/cec.md.|no|yes no
LIST
}
