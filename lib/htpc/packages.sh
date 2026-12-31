#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# The distribution and its packages. Code for one distribution lives here.
# lib/htpc.sh sources this file.

# Distribution

# Prints the ID of the distribution, then each ID of ID_LIKE, one per line.
# A component picks the first ID that has a package list.
distribution_ids() {
	local id="" id_like=""
	# shellcheck disable=SC1091 # os-release exists on every systemd distribution
	id="$(. /etc/os-release && printf '%s' "${ID:-}")"
	# shellcheck disable=SC1091
	id_like="$(. /etc/os-release && printf '%s' "${ID_LIKE:-}")"
	local -a like_ids
	read -ra like_ids <<<"${id_like}"
	printf '%s\n' "${id}" "${like_ids[@]}"
}

# Prints the first distribution ID that this library supports.
distribution_family() {
	local id
	while read -r id; do
		case "${id}" in
		fedora)
			printf '%s\n' "${id}"
			return 0
			;;
		esac
	done < <(distribution_ids)
	fail "This distribution is not supported. See docs/distributions.md."
}

# Prints the path of the package list of a component for this distribution.
package_list_of() {
	local component_dir="$1" id
	while read -r id; do
		if [[ -n "${id}" && -f "${component_dir}/packages/${id}.txt" ]]; then
			printf '%s\n' "${component_dir}/packages/${id}.txt"
			return 0
		fi
	done < <(distribution_ids)
	return 1
}

# Prints the package names of a list file, without comments and empty lines.
read_package_list() {
	sed -e 's/#.*//' -e 's/[[:space:]]*$//' -e '/^$/d' "$1"
}

install_packages() {
	local component_dir="$1" list
	list="$(package_list_of "${component_dir}")" ||
		fail "No package list for this distribution in ${component_dir}/packages/. See docs/distributions.md."

	local -a packages
	mapfile -t packages < <(read_package_list "${list}")
	[[ "${#packages[@]}" -gt 0 ]] || return 0

	case "$(basename "${list}" .txt)" in
	fedora) dnf install -y "${packages[@]}" ;;
	*) fail "install_packages does not know the package manager for ${list}." ;;
	esac
}

# Fedora

fedora_release() {
	rpm -E %fedora
}

# RPM Fusion has the codecs that Fedora leaves out because of patents.
fedora_enable_rpmfusion() {
	local release repo
	release="$(fedora_release)"
	for repo in free nonfree; do
		if ! rpm -q "rpmfusion-${repo}-release" >/dev/null 2>&1; then
			dnf install -y "https://mirrors.rpmfusion.org/${repo}/fedora/rpmfusion-${repo}-release-${release}.noarch.rpm"
		fi
	done
}

# Replaces an installed package with another one. Nothing happens if the
# replacement is already installed. Without the old package, the new one can
# still conflict with the free libraries that the desktop pulled in, for
# example libswscale-free, so the install also allows the removal.
fedora_swap_package() {
	local old="$1" new="$2"
	if rpm -q "${new}" >/dev/null 2>&1; then
		return 0
	fi
	if rpm -q "${old}" >/dev/null 2>&1; then
		dnf swap -y --allowerasing "${old}" "${new}"
	else
		dnf install -y --allowerasing "${new}"
	fi
}

package_installed() {
	case "$(distribution_family)" in
	fedora) rpm -q "$1" >/dev/null 2>&1 ;;
	*) fail "package_installed does not know this distribution." ;;
	esac
}
