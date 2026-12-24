#!/usr/bin/env bash
# Build, install and launch the app on a running emulator.
# Usage: scripts/run.sh [--no-build | build.sh's own flags]
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/device.sh

if ! wait_for_device; then
  echo "run.sh: no device attached${ANDROID_SERIAL:+ at $ANDROID_SERIAL}. Start one with: scripts/emulator.sh" >&2
  exit 1
fi
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; do
  sleep 2
done

# Pixels lock the screen on fold by default, which hides the app mid-test.
adb shell settings put secure fold_lock_behavior_setting stay_awake_on_fold_key >/dev/null 2>&1 || true

apk=build/Anibeam-debug.apk
[[ " $* " == *" --release "* ]] && apk=build/Anibeam.apk
[[ "${1:-}" == "--no-build" ]] || scripts/build.sh "$@"
adb install -r "$apk"
adb shell am start -W -n com.marcusrosado.anibeam/.MainActivity
