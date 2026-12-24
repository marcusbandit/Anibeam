# Sourced by native.sh and build.sh: re-enter the script inside a hard memory cap without
# swap, so a build that grows is killed before the desktop thrashes.
#   scope MEM_MB "$@"
scope() {
  local mem="$1"; shift
  [ -n "${ANIBEAM_BUILD_SCOPED:-}" ] && return 0
  command -v systemd-run >/dev/null 2>&1 && [ -n "${XDG_RUNTIME_DIR:-}" ] || return 0
  local avail
  avail=$(awk '/MemAvailable/ {print int($2/1024)}' /proc/meminfo)
  if (( avail < mem + 1000 )); then
    echo "$(basename "$0"): only ${avail} MB available (< $((mem + 1000)) MB). Close something first." >&2
    exit 1
  fi
  export ANIBEAM_BUILD_SCOPED=1
  exec systemd-run --user --scope -q -p MemoryMax="${ANIBEAM_BUILD_MEM:-$mem}M" -p MemorySwapMax=0 \
    -p CPUQuota=600% "$PWD/scripts/$(basename "$0")" "$@"
}
