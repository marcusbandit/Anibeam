# Sourced by run.sh, shot.sh and fold.sh: point adb at this project's emulator.
#
# The first of these wins and is exported as ANDROID_SERIAL:
#   1. ANDROID_SERIAL, when it is already set
#   2. the session the emubox helper recorded for this checkout, an emulator on another box
#      reached through a tunnel (see emulator.sh)
#   3. the emulator on this box that runs this app's AVD
# With none of them adb picks its default device, the same as before.

APP_AVD="${ANIBEAM_AVD:-anibeam_fold}"
PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

pick_serial() {
  [ -n "${ANDROID_SERIAL:-}" ] && return 0
  local serial="" dev
  if command -v emubox >/dev/null 2>&1; then
    serial="$(emubox serial "$PROJECT_DIR" 2>/dev/null || true)"
  fi
  if [ -z "$serial" ]; then
    for dev in $("${ADB:-adb}" devices | awk 'NR > 1 && $1 ~ /^emulator-/ && $2 == "device" {print $1}'); do
      if [ "$("${ADB:-adb}" -s "$dev" emu avd name 2>/dev/null | head -1 | tr -d '\r')" = "$APP_AVD" ]; then
        serial="$dev"
        break
      fi
    done
  fi
  if [ -n "$serial" ]; then export ANDROID_SERIAL="$serial"; fi
  return 0
}

# True when the target device is attached and past adb's handshake.
device_ready() {
  if [ -n "${ANDROID_SERIAL:-}" ]; then
    [ "$("${ADB:-adb}" get-state 2>/dev/null)" = device ]
  else
    "${ADB:-adb}" devices | sed -n '2,$p' | grep -q '[[:space:]]device$'
  fi
}

# A device emubox started on another box reads offline until its adbd is up, and the start
# returns before that. Wait for its boot instead of reporting it missing.
wait_for_device() {
  device_ready && return 0
  if [ -n "${ANDROID_SERIAL:-}" ] && [[ "$ANDROID_SERIAL" != emulator-* ]] && command -v emubox >/dev/null 2>&1; then
    emubox wait "$ANDROID_SERIAL" --timeout "${EMU_WAIT_TIMEOUT:-600}" && return 0
  fi
  return 1
}

# An emulator on another box has no console here, so `adb emu` cannot reach it; emubox runs
# the console command, or reads the AVD's config, on the box that hosts it.
on_other_box() {
  [ -n "${ANDROID_SERIAL:-}" ] && [[ "$ANDROID_SERIAL" != emulator-* ]] && command -v emubox >/dev/null 2>&1
}
emu() {
  if on_other_box; then emubox emu "$ANDROID_SERIAL" "$@"; else "${ADB:-adb}" emu "$@"; fi
}
avd_config() {
  if on_other_box; then emubox config "$ANDROID_SERIAL"; else cat "${ANDROID_AVD_HOME:-$HOME/.config/.android/avd}/$1.avd/config.ini"; fi
}

pick_serial
