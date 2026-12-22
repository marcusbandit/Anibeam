#!/usr/bin/env bash
# usage: room.sh <host root> <guest root> <guest root> <outdir> <file id>      (capture.py runs this)
# One host and two guests in a room, over the native relay on a loopback nobody else can reach.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
if [ -z "${PROMO_IN_NS:-}" ]; then PROMO_IN_NS=1 exec unshare -rn --pid --fork --kill-child --mount-proc "$0" "$@"; fi
ip link set lo up
work="$here/build/room"; mkdir -p "$work"
"$here/../target/tester/anibeam-relay" --listen 127.0.0.1:8795 2> "$work/relay.log" &
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT

player() { echo "{\"until\":\"driver.item.pageReady('player') && frame.item.pageItem.loaded === true && frame.item.pageItem.duration > 100\",\"timeout\":40000}"; }
prefs() { echo "{\"eval\":\"frame.item.setPrefs({room_relay:'http://127.0.0.1:8795',room_name:'$1'}); true\"},{\"wait\":500}"; }
# The panel shows the link everyone gets, not this machine's loopback relay
public="{\"eval\":\"frame.item.room.info = Object.assign({}, frame.item.room.info, {link: 'https://rooms.anibeam.app/' + frame.item.room.info.code}); true\"}"
members() { echo "{\"until\":\"frame.item.room.info && frame.item.room.info.members.length === $1 && frame.item.room.info.members.every(function(m){return m.ready==='Ready'})\",\"timeout\":60000},{\"wait\":900},$public,{\"wait\":90},{\"shot\":\"room-$1\"}"; }

cat > "$work/host.json" <<J
[$(prefs Alex),{"eval":"frame.item.go('player',{file:$5}); true"},$(player),
{"eval":"frame.item.pageItem.showChrome(); true"},{"click":"player-room"},{"until":"frame.item.pageItem.openMenus > 0"},{"wait":300},
{"click":"room-panel-start"},{"until":"frame.item.room.inRoom === true","timeout":25000},
{"eval":"'ROOM CODE ' + frame.item.room.info.code"},$(members 1),$(members 2),$(members 3),
{"eval":"(function(){var i=driver.item.findItem('room-panel-box');var p=i.mapToItem(null,0,0);return 'WHERE '+JSON.stringify({'room-panel-box':[p.x,p.y,i.width,i.height]})})()"},
{"wait":1000}]
J
guest() { cat > "$work/$1.json" <<J
[$(prefs "$1"),{"eval":"frame.item.openRoom(); true"},{"until":"frame.item.roomSheetPanel.open === true"},{"wait":400},
{"eval":"driver.item.findItem('room-panel-code').text = '$2'; true"},{"click":"room-panel-join"},$(player),
{"until":"frame.item.pageItem.roomed === true","timeout":20000},{"wait":15000}]
J
}
"$here/app.sh" "$1" "$work/host.json" "$4" > "$work/host.out" 2>&1 & host=$!
# Only a log this run has written: an older one holds the code of a room long gone
for _ in $(seq 150); do [ "$4/host.log" -nt "$work/host.json" ] && code="$(grep -oE 'ROOM CODE [A-Z0-9]{6}' "$4/host.log" 2>/dev/null | head -1 | cut -c11- || true)"; [ -n "${code:-}" ] && break; sleep .2; done
[ -n "${code:-}" ] || { echo "no room code"; cat "$work/host.out"; exit 1; }
sleep 3; guest Sam "$code"; "$here/app.sh" "$2" "$work/Sam.json" "$work" > "$work/Sam.out" 2>&1 &
sleep 5; guest Kai "$code"; "$here/app.sh" "$3" "$work/Kai.json" "$work" > "$work/Kai.out" 2>&1 &
wait $host || { cat "$work"/*.out; exit 1; }
