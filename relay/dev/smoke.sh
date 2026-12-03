#!/usr/bin/env bash
# Runs the dev Worker locally under `wrangler dev` (local mode, no Cloudflare
# login) with a read token made for the run, and drives it twice: smoke.mjs
# checks the routes, then scripts/dev-endpoint reads, pulls, sums and prunes
# the usage sends, and lists, pulls, marks and deletes the poster submissions
# smoke.mjs left behind. R2 is wrangler's local stand-in. Nothing leaves the
# machine.
#
#   ./smoke.sh
#
# Needs node 22 or later, python 3, worker-build on PATH and the
# wasm32-unknown-unknown target. PORT picks the local port (default 8796).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
port="${PORT:-8796}"
base="http://127.0.0.1:${port}"
wrangler="${WRANGLER:-npx --yes wrangler@4.161.0}"
work="$(mktemp -d)"
pid=""
# The owner's token for this run only, handed to wrangler as a var.
export SMOKE_DEV_TOKEN="smoke-$RANDOM-$RANDOM"

stop() {
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    pid=""
}
trap 'stop; rm -rf "$work"' EXIT

(cd "$here" && exec $wrangler dev --local --ip 127.0.0.1 --port "$port" \
    --persist-to "$work/state" --show-interactive-dev-session=false \
    --var "DEV_READ_TOKEN:$SMOKE_DEV_TOKEN") \
    >>"$work/wrangler.log" 2>&1 &
pid=$!
up=""
for _ in $(seq 1 300); do
    # There is no public GET route; any answer at all means it is up.
    if [[ "$(curl -s -o /dev/null -w '%{http_code}' "$base/" || true)" == "404" ]]; then
        up=1
        break
    fi
    if ! kill -0 "$pid" 2>/dev/null; then
        break
    fi
    sleep 1
done
if [[ -z "$up" ]]; then
    echo "wrangler dev did not come up; its log:" >&2
    cat "$work/wrangler.log" >&2
    exit 1
fi

node "$here/smoke.mjs" "$base"

# The reading script, against the same local Worker, into a throwaway folder.
script="$repo/scripts/dev-endpoint"
export ANIBEAM_DEV_ENDPOINT="$base" ANIBEAM_DEV_TOKEN="$SMOKE_DEV_TOKEN" XDG_DATA_HOME="$work/data"
fail=0
check() {
    if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi
}
list="$("$script" usage list)"
echo "$list" | sed 's/^/     /'
check "usage list shows the one send smoke.mjs kept" '[[ "$(grep -c "0.0.0-smoke" <<<"$list")" == 1 ]]'
pulled="$("$script" usage pull)"
check "usage pull saves it ($pulled)" '[[ "$(ls "$work/data/anibeam/usage-sends/"*.json | wc -l)" == 1 ]]'
again="$("$script" usage pull)"
check "a second pull finds nothing new ($again)" '[[ "$again" == *"no new sends"* ]]'
summary="$("$script" usage summary)"
echo "$summary" | sed 's/^/     /'
check "usage summary sums its calls" 'grep -Eq "Scan +4" <<<"$summary"'
check "no token is a clear refusal" '! ANIBEAM_DEV_TOKEN= XDG_DATA_HOME= "$script" --no-keyring usage list 2>&1 | grep -q Traceback'
pruned="$("$script" usage prune --before 2999-01-01)"
check "usage prune drops it ($pruned)" '[[ "$pruned" == *"1 send"* ]]'
check "and then the list is empty" '[[ -z "$("$script" usage list)" ]]'

posters="$("$script" posters list)"
echo "$posters" | sed 's/^/     /'
check "posters list shows the three smoke.mjs kept" '[[ "$(wc -l <<<"$posters")" == 3 ]]'
pdir="$work/data/anibeam/poster-submissions"
pulled="$("$script" posters pull)"
check "posters pull saves three images ($pulled)" '[[ "$(ls "$pdir" | grep -cE "^[0-9a-f]{32}\.(png|webp|jpg)$")" == 3 ]]'
check "and their details" 'python3 -c "import json,sys; d=json.load(open(sys.argv[1])); sys.exit(len(d) != 3 or d[0][\"status\"] not in (\"new\", \"kept\"))" "$pdir/posters.json"'
check "the pulled PNG is the one sent" 'python3 -c "import sys; sys.exit(open(sys.argv[1], \"rb\").read(8) != bytes([0x89,0x50,0x4e,0x47,13,10,26,10]))" "$(ls "$pdir"/*.png | head -1)"'
again="$("$script" posters pull)"
check "a second pull saves no new image ($again)" '[[ "$again" == "0 new images"* ]]'
check "a pull into the repo is refused" '! "$script" posters pull "$repo/relay/dev/pulled" 2>/dev/null && [[ ! -e "$repo/relay/dev/pulled" ]]'
jo="$(grep "Jo Elsewhere" <<<"$posters" | grep -oE "[0-9a-f]{32}")"
alex="$(grep "Alex Example" <<<"$posters" | grep -oE "[0-9a-f]{32}")"
rin="$(grep "Rin Placeholder" <<<"$posters" | grep -oE "[0-9a-f]{32}")"
kept="$("$script" posters keep "${jo:0:8}")"
check "posters keep takes the start of an id ($kept)" '[[ "$kept" == "$jo is now kept" ]]'
rejected="$("$script" posters reject "$rin")"
check "posters reject marks one ($rejected)" '[[ "$rejected" == *"is now rejected" ]]'
check "list --status kept shows the two kept" '[[ "$("$script" posters list --status kept | wc -l)" == 2 ]]'
"$script" posters pull --status kept >/dev/null
check "pull --status merges into posters.json by id, newest first" 'python3 - "$pdir/posters.json" "$jo" "$rin" <<"PY"
import json, sys
d = json.load(open(sys.argv[1]))
by = {r["id"]: r for r in d}
assert len(d) == 3 and len(by) == 3, len(d)
assert by[sys.argv[2]]["status"] == "kept", by[sys.argv[2]]
assert by[sys.argv[3]]["status"] == "new", "a status not pulled stays as the last pull saw it"
assert all(d[i - 1]["at"] >= d[i]["at"] for i in range(1, len(d)))
PY'
check "a short or unknown id is a clear refusal" '! "$script" posters keep ab 2>&1 | grep -q Traceback && ! "$script" posters keep ffffffff 2>/dev/null'
check "posters add refuses a rejected one" '! "$script" posters add "$rin" 2>/dev/null'
deleted="$("$script" posters delete "$rin")"
check "posters delete removes one ($deleted)" '[[ "$("$script" posters list | wc -l)" == 2 ]]'

# posters add, into a copy of the site's credits, never the real site/
if command -v cwebp >/dev/null || command -v magick >/dev/null; then
    export ANIBEAM_SITE_DIR="$work/site"
    mkdir -p "$ANIBEAM_SITE_DIR/img/posters"
    cp "$repo/site/img/posters/credits.json" "$ANIBEAM_SITE_DIR/img/posters/credits.json"
    cp "$repo/site/img/posters/credits.json" "$work/credits.before.json"
    sposters="$ANIBEAM_SITE_DIR/img/posters"
    added="$("$script" posters add "${alex:0:8}")"
    check "posters add makes a poster from the title ($added)" '[[ -s "$sposters/lanterns-over-kesa.webp" ]]'
    check "a 640x960 WebP" 'python3 - "$sposters/lanterns-over-kesa.webp" <<"PY"
import sys
b = open(sys.argv[1], "rb").read()
assert b[:4] == b"RIFF" and b[8:12] == b"WEBP", "not a WebP"
c = b[12:16]
if c == b"VP8 ":
    w, h = int.from_bytes(b[26:28], "little") & 0x3FFF, int.from_bytes(b[28:30], "little") & 0x3FFF
elif c == b"VP8L":
    bits = int.from_bytes(b[21:25], "little")
    w, h = (bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1
else:
    w, h = int.from_bytes(b[24:27], "little") + 1, int.from_bytes(b[27:30], "little") + 1
assert (w, h) == (640, 960), (w, h)
PY'
    check "its credit is added last and the rest of the file is as it was" 'python3 - "$work/credits.before.json" "$sposters/credits.json" "$alex" <<"PY"
import json, sys
before_raw, after_raw = open(sys.argv[1]).read(), open(sys.argv[2]).read()
before, after = json.loads(before_raw), json.loads(after_raw)
keys = list(after["artists"])
assert keys[:-1] == list(before["artists"]) and keys[-1] == "lanterns-over-kesa", keys[-3:]
entry = after["artists"].pop("lanterns-over-kesa")
assert entry == {"by": "Alex Example", "work": "Lanterns Over Kesa", "license": "CC BY 4.0",
                 "url": "https://alex.example.com/art", "submitted": entry["submitted"]}, entry
assert len(entry["submitted"]) == 10 and entry["submitted"][4] == "-", entry
assert after == before
assert after_raw.endswith("}\n") and "\n  \"artists\": {\n    \"" in after_raw
PY'
    noname="$("$script" posters add "$jo")"
    check "without a title the slug is the name and a short id ($noname)" '[[ -s "$sposters/jo-elsewhere-${jo:0:6}.webp" ]] && python3 -c "import json,sys; e=json.load(open(sys.argv[1]))[\"artists\"][sys.argv[2]]; sys.exit(e[\"work\"] != sys.argv[3] or \"url\" in e)" "$sposters/credits.json" "jo-elsewhere-${jo:0:6}" "Jo Elsewhere ${jo:0:6}"'
    check "posters add never overwrites" '! "$script" posters add "$alex" 2>/dev/null'
    check "a bad --slug is refused" '! "$script" posters add "$alex" --slug "Not A Slug" 2>/dev/null'
    check "and marks it kept" '[[ "$added" == *"$alex is now kept" && "$noname" == *"$jo is now kept" ]]'
    check "the real site/ was not touched" 'cmp -s "$repo/site/img/posters/credits.json" "$work/credits.before.json" && [[ ! -e "$repo/site/img/posters/lanterns-over-kesa.webp" && ! -e "$repo/site/img/posters/jo-elsewhere-${jo:0:6}.webp" ]]'
else
    echo "skip posters add: neither cwebp nor magick is installed"
fi

if [[ "$fail" != 0 ]]; then
    echo "smoke: the script checks failed" >&2
    exit 1
fi
echo "smoke: all phases passed"
