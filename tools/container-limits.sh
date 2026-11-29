# shellcheck shell=bash disable=SC2034
# SPDX-License-Identifier: AGPL-3.0-only
#
# Limits for the build containers, so the build machine stays usable while
# a build runs. Source this file, then use the array container_limits and
# the variable build_jobs.
#
# The build gets all CPUs except 4, and at most 2/3 of the memory that is
# free when it starts. It gets no swap, because a build that swaps makes
# the whole machine slow. If the build needs more memory, the kernel stops
# the build instead.

build_jobs=$(($(nproc) - 4))
((build_jobs >= 1)) || build_jobs=1

available_kib="$(sed -n 's/^MemAvailable: *\([0-9]*\) kB$/\1/p' /proc/meminfo)"
memory_limit="$((available_kib * 2 / 3))k"

# rpmbuild reads RPM_BUILD_NCPUS for its number of jobs. The other build
# scripts read HTPC_BUILD_JOBS.
container_limits=(
	--cpus="${build_jobs}"
	--memory="${memory_limit}"
	--memory-swap="${memory_limit}"
	--env RPM_BUILD_NCPUS="${build_jobs}"
	--env HTPC_BUILD_JOBS="${build_jobs}"
)
