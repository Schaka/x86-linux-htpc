#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# Sets up the HTPC on a fresh install: asks the questions, writes the
# configuration file, builds what is missing and installs the components.
#
#   sudo ./setup.sh                         ask each question on the terminal
#   sudo ./setup.sh --answers FILE          take the answers from FILE
#   sudo ./setup.sh --answers FILE --no-install
#                                           only write the configuration
#   ./setup.sh --questions                  list the questions and their keys
#   ./setup.sh --defaults                   print the default answers for this
#                                           machine, with the detected values
#
# An answers file has KEY=value lines with the keys of --questions. A key
# that the file does not have gets its default. The skill setup-htpc in
# .agents/skills/ describes how an AI agent asks the user and writes the
# file. docs/install.md describes the steps for a person.
set -euo pipefail

# shellcheck source=lib/htpc.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/htpc.sh"
# shellcheck source=setup/questions.sh
source "${HTPC_REPO_ROOT}/setup/questions.sh"
# shellcheck source=setup/detect.sh
source "${HTPC_REPO_ROOT}/setup/detect.sh"
# shellcheck source=setup/validate.sh
source "${HTPC_REPO_ROOT}/setup/validate.sh"
# shellcheck source=setup/answers.sh
source "${HTPC_REPO_ROOT}/setup/answers.sh"
# shellcheck source=setup/apply.sh
source "${HTPC_REPO_ROOT}/setup/apply.sh"

# The files in setup/ read and write these variables.
# shellcheck disable=SC2034
{
	example="${HTPC_REPO_ROOT}/htpc.conf.example"
	answers_file=""
	interactive=yes
	declare -A answer=()
	declare -A given=()
	declare -a extra=()
	components=""
	home_apps=""
}
do_install=yes

usage() {
	sed -n '4,18p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

main() {
	while [[ $# -gt 0 ]]; do
		case "$1" in
		--answers)
			[[ $# -ge 2 ]] || fail "--answers needs a file."
			answers_file="$2"
			interactive=no
			shift
			;;
		--no-install) do_install=no ;;
		--questions)
			questions | awk -F'|' '{
				dflt = ($3 ~ /^@/) ? "detected on this machine" : ($3 == "" ? "empty" : $3)
				printf "%s\n    %s\n    Default: %s. Values: %s.\n", $1, $2, dflt, ($4 == "" ? "any text" : $4)
			}'
			return 0
			;;
		--defaults)
			print_defaults
			return 0
			;;
		-h | --help)
			usage
			return 0
			;;
		*) fail "Unknown argument: $1. See ./setup.sh --help." ;;
		esac
		shift
	done
	require_root
	# The check stops on a distribution without support, before a question.
	info "Distribution: $(distribution_family)"
	[[ -n "${answers_file}" ]] && read_answers

	ask_all
	plan_install
	info "Components: ${components}"
	info "Home screen: ${home_apps}"
	write_config
	[[ "${do_install}" == yes ]] || return 0

	if [[ "${answer[SETUP_DOLBY_VISION]}" == yes || "${answer[SETUP_KODI]}" == yes ]] &&
		[[ "${answer[SETUP_BUILD]}" == yes ]]; then
		build_missing
	fi
	# On a fresh machine some checks fail until the Jellyfin login and the
	# first Plasma session exist. The next steps tell the user what to do, so
	# they print even then.
	local status=0
	"${HTPC_REPO_ROOT}/install.sh" || status=$?
	next_steps
	return "${status}"
}

main "$@"
