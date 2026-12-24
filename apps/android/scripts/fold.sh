#!/usr/bin/env bash
# Drive the hinge on the foldable AVD.
#
#   scripts/fold.sh fold      close it: the narrow outer screen
#   scripts/fold.sh unfold    open it: the wide inner screen
#   scripts/fold.sh state     report the current posture and geometry
#
# The device is anibeam_fold, a Pixel 10 Pro Fold profile. Folded is the narrow outer screen,
# unfolded is the near-square inner one, and the app has to survive the switch at runtime
# because a real user does it mid-session. Layout checked in one posture is half checked.
set -euo pipefail
SDK="${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}"
ADB="$SDK/platform-tools/adb"
[ -x "$ADB" ] || ADB=adb
source "$(dirname "$0")/device.sh"

cmd="${1:-state}"
case "$cmd" in fold|unfold|state) ;; *)
  echo "fold.sh: expected fold, unfold or state; got '$cmd'." >&2; exit 1 ;;
esac

if ! device_ready; then
  echo "fold.sh: no device attached${ANDROID_SERIAL:+ at $ANDROID_SERIAL}. Start one with:  scripts/emulator.sh" >&2
  exit 1
fi

geometry() { "$ADB" shell wm size 2>/dev/null | tr -d '\r' || true; }

posture() {
  "$ADB" shell cmd device_state state 2>/dev/null \
    | tr -d '\r' | sed -n "s/.*name='\([A-Z_]*\)'.*/\1/p" | head -1
}

if [ "$cmd" = state ]; then
  echo "posture:  $(posture)"
  echo "$(geometry)"
  "$ADB" shell wm density | tr -d '\r'
  exit 0
fi

avd="$(emu avd name 2>/dev/null | head -1 | tr -d '\r' || true)"
if [ -z "$avd" ]; then
  echo "fold.sh: the attached device is not an emulator, so it has no hinge to drive." >&2
  exit 1
fi
cfg="$(avd_config "$avd" 2>/dev/null || true)"
if [ -z "$cfg" ]; then
  echo "fold.sh: no config.ini found for AVD '$avd'." >&2
  exit 1
fi
if ! grep -qE '^hw\.sensor\.hinge[[:space:]]*=[[:space:]]*yes' <<<"$cfg"; then
  echo "fold.sh: AVD '$avd' has no hinge (hw.sensor.hinge is not yes in its config.ini)." >&2
  echo "fold.sh: use a foldable profile, for example anibeam_fold (scripts/create-avd.sh)." >&2
  exit 1
fi

before="$(geometry)"
if ! out="$(emu "$cmd" 2>&1)" || grep -q 'KO' <<<"$out"; then
  echo "fold.sh: the emulator console refused '$cmd': ${out:-no answer}" >&2
  exit 1
fi

for _ in $(seq 1 20); do
  now="$(geometry)"
  if [ -n "$now" ] && [ "$now" != "$before" ]; then break; fi
  sleep 0.5
done

echo "posture:  $(posture)"
echo "$(geometry)"
if [ "$(geometry)" = "$before" ]; then
  echo "fold.sh: geometry did not change; the device may already have been ${cmd}ed." >&2
fi
