#!/usr/bin/env bash
# Launch the app's foldable emulator, headless, inside a hard memory/CPU cap.
# Usage: scripts/emulator.sh [--window] [--box HOST]   (AVD from $ANIBEAM_AVD, default anibeam_fold)
#
# One emulator per box. When this box already runs one, or --box names a box, the start goes
# to the emubox helper instead: it picks a free trusted box, creates the AVD there from
# create-avd.sh when it is missing, starts it headless and capped, tunnels its adb port back
# and records the serial, which run.sh, shot.sh and fold.sh then use. That start returns once
# the emulator is launched; run.sh waits for the boot. Stop it with: emubox stop
set -euo pipefail
SDK="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
export ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.config/.android/avd}"
export ANDROID_SDK_HOME="${ANDROID_SDK_HOME:-$HOME/.config/.android}"
AVD="${ANIBEAM_AVD:-anibeam_fold}"

box=""
window=0
while [ $# -gt 0 ]; do
  case "$1" in
    --box) box="${2:?emulator.sh: --box needs a host}"; shift 2 ;;
    --box=*) box="${1#--box=}"; shift ;;
    --window) window=1; shift ;;
    *) break ;;
  esac
done

if pgrep -f "qemu-system-x86_64(-headless)? -avd ${AVD}( |$)" >/dev/null; then
  echo "emulator.sh: AVD ${AVD} is already running." >&2
  exit 1
fi

# Guest RAM is 1.5 GB. Software GPU on the 2076x2152 inner display needs 4.3 GB at boot and
# climbs past 5.8 GB over a session of folds and installs, so the cap is 8 GB. Swap is
# forbidden, so the guest dies before the desktop does.
mem="${ANIBEAM_EMU_MEM:-8000}"

project="$(cd "$(dirname "$0")/.." && pwd)"
if command -v emubox >/dev/null 2>&1 && serial="$(emubox serial "$project" 2>/dev/null)"; then
  echo "emulator.sh: this project's emulator already runs at $serial. Stop it with: emubox stop" >&2
  echo "$serial"
  exit 0
fi

if [ -n "$box" ] || pgrep -f "qemu-system-x86_64(-headless)? .*-avd " >/dev/null; then
  if command -v emubox >/dev/null 2>&1; then
    if [ $# -gt 0 ]; then
      echo "emulator.sh: emubox starts it with fixed options; not passing on: $*" >&2
      exit 1
    fi
    [ "$window" = 1 ] && echo "emulator.sh: an emubox start is always headless; --window is ignored." >&2
    exec emubox start "$AVD" ${box:+--box "$box"} --recipe "$(dirname "$0")/create-avd.sh" \
      --project "$project" \
      --mem "$mem" --ram 1536 --gpu "${ANIBEAM_EMU_GPU:-swiftshader_indirect}"
  fi
  if [ -n "$box" ]; then
    echo "emulator.sh: --box needs the emubox helper on PATH." >&2
    exit 1
  fi
fi

if [ ! -d "$ANDROID_AVD_HOME/$AVD.avd" ]; then
  echo "emulator.sh: no AVD named $AVD. Create it with: scripts/create-avd.sh" >&2
  exit 1
fi

MIN_FREE_MB=8500
avail=$(awk '/MemAvailable/ {print int($2/1024)}' /proc/meminfo)
if (( avail < MIN_FREE_MB )); then
  echo "emulator.sh: only ${avail} MB available (< ${MIN_FREE_MB} MB). Not starting; close something first." >&2
  exit 1
fi
# Headless by default so no window lands on a workspace someone is using.
extra=(-no-window)
gpu="swiftshader_indirect"
if [ "$window" = 1 ]; then
  extra=()
  gpu="host"
fi
gpu="${ANIBEAM_EMU_GPU:-$gpu}"

exec systemd-run --user --scope -q \
  -p "MemoryMax=${mem}M" -p MemorySwapMax=0 -p CPUQuota=600% \
  "$SDK/emulator/emulator" -avd "$AVD" -memory 1536 -no-audio -no-boot-anim -no-snapshot \
    -gpu "$gpu" "${extra[@]}" "$@"
