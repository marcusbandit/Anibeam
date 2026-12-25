#!/usr/bin/env bash
# Boots an iPhone simulator, installs the app and follows .github/ios-shots.plan.
set -uo pipefail
app=build/ios/Build/Products/Debug-iphonesimulator/Anibeam.app
mkdir -p shots
xcrun simctl list devices available | tee shots/devices.txt
udid="$(xcrun simctl list devices available -j | python3 -c '
import json,sys
d=json.load(sys.stdin)["devices"]
devs=[x for k,v in d.items() if "iOS" in k for x in v]
pick=[x for x in devs if x["name"]=="iPhone 17 Pro"] or [x for x in devs if x["name"].startswith("iPhone")]
print(pick[0]["udid"])')"
echo "device $udid"
xcrun simctl boot "$udid"
xcrun simctl bootstatus "$udid" -b
xcrun simctl ui "$udid" appearance dark
xcrun simctl status_bar "$udid" override --time 9:41 --batteryState charged --batteryLevel 100 --cellularBars 4 --wifiBars 3
xcrun simctl install "$udid" "$app"

brew tap facebook/fb; brew trust facebook/fb || true; brew install idb-companion || brew install facebook/fb/idb-companion
python3 -m pip install --user --break-system-packages fb-idb || python3 -m pip install --break-system-packages fb-idb
export PATH="$(python3 -m site --user-base)/bin:$PATH"
command -v idb || echo "no idb"
idb connect "$udid" || true

xcrun simctl launch "$udid" com.marcusrosado.anibeam
n=0
while read -r -u 3 cmd a b c d; do
  case "$cmd" in
    ''|'#'*) continue ;;
    wait) sleep "$a" ;;
    shot) n=$((n+1)); xcrun simctl io "$udid" screenshot "shots/$(printf %02d $n)-$a.png" ;;
    tap) idb ui tap --udid "$udid" "$a" "$b" || echo "tap failed" ;;
    swipe) idb ui swipe --udid "$udid" "$a" "$b" "$c" "$d" || echo "swipe failed" ;;
    text) idb ui text --udid "$udid" "$a" || true ;;
    describe) idb ui describe-all --udid "$udid" > "shots/$a.json" 2>&1 || true ;;
    prefs) xcrun simctl terminate "$udid" com.marcusrosado.anibeam; c="$(xcrun simctl get_app_container "$udid" com.marcusrosado.anibeam data)/Library/Application Support/Anibeam"; mkdir -p "$c"; echo '{"onboarded":true}' > "$c/phone.json" ;;
    seed) c="$(xcrun simctl get_app_container "$udid" com.marcusrosado.anibeam data)/Library/Application Support/Anibeam/Anime"; while IFS= read -r f; do [ -n "$f" ] && mkdir -p "$c/$(dirname "$f")" && : > "$c/$f"; done < ../../.github/ios-shots.seed ;;
    launch) xcrun simctl launch "$udid" com.marcusrosado.anibeam ;;
    relaunch) xcrun simctl terminate "$udid" com.marcusrosado.anibeam; xcrun simctl launch "$udid" com.marcusrosado.anibeam ;;
  esac
done 3< ../../.github/ios-shots.plan
xcrun simctl spawn "$udid" log show --last 5m --predicate 'process == "Anibeam"' --style compact > shots/app.log 2>&1 || true
