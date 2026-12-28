#!/usr/bin/env bash
# Makes the testbed's foldable emulator on a runner, as apps/android/scripts/create-avd.sh does
# on a desk: a Pixel Fold profile with its hinge sensor on, on a Google APIs image without the
# Play Store, so adb can be root and read what the app keeps.
set -euo pipefail
sdk="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
image="system-images;android-36;google_apis;x86_64"
name="${ANIBEAM_AVD:-bed_fold}"
tools="$sdk/cmdline-tools/latest/bin"
yes | "$tools/sdkmanager" --licenses > /dev/null || true
"$tools/sdkmanager" --install emulator platform-tools "$image" > /dev/null
device=""
for want in pixel_10_pro_fold pixel_9_pro_fold pixel_fold; do
  if "$tools/avdmanager" list device -c | grep -qx "$want"; then device="$want"; break; fi
done
[ -n "$device" ] || { echo "phone-avd.sh: no foldable device profile in this SDK" >&2; "$tools/avdmanager" list device -c >&2; exit 1; }
echo no | "$tools/avdmanager" create avd -f -n "$name" -k "$image" -d "$device" > /dev/null
config="$HOME/.android/avd/$name.avd/config.ini"
set_prop() {
  if grep -q "^$1=" "$config"; then sed -i "s|^$1=.*|$1=$2|" "$config"; else echo "$1=$2" >> "$config"; fi
}
set_prop hw.keyboard yes
set_prop hw.ramSize 3072
set_prop hw.cpu.ncore 4
set_prop hw.sensor.hinge yes
set_prop disk.dataPartition.size 8G
echo "phone-avd.sh: $name on $device"
grep -E '^(hw\.lcd|hw\.sensor|hw\.displayRegion|hw\.device\.name)' "$config" || true
