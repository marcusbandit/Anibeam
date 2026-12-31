#!/usr/bin/env bash
# Runs the dev Worker locally under `wrangler dev` (local mode, no Cloudflare
# login) with a read token made for the run, and drives it twice: smoke.mjs
# checks the routes, then scripts/dev-endpoint reads, pulls, sums and prunes
# the usage sends, and lists, pulls, marks and deletes the poster submissions
# smoke.mjs left behind. Then it restarts the Worker over the same storage for
# the limits that last longer than a minute. R2 is wrangler's local stand-in.
# Nothing leaves the machine.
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

start() {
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
}

# Runs python on the local storage of one object, as `db`, while the Worker is
# stopped: `storage sends` is the usage log's, `storage posters` the posters'.
storage() {
    python3 - "$work/state" "$1" "$2" <<'PY'
import pathlib, sqlite3, sys, time
state, table, code = sys.argv[1:]
now = int(time.time() * 1000)
for path in pathlib.Path(state).rglob("*.sqlite"):
    db = sqlite3.connect(path)
    if db.execute("SELECT 1 FROM sqlite_master WHERE name = ?", (table,)).fetchone():
        exec(code)
        db.commit()
        db.close()
        break
else:
    sys.exit(f"no local storage has a table {table}")
PY
}

start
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

# Every row the usage object keeps, as one hash. The secret behind the senders is
# random, so making it again shows as well.
rows() {
    python3 - "$work/state" <<'PY'
import hashlib, pathlib, sqlite3, sys
for path in pathlib.Path(sys.argv[1]).rglob("*.sqlite"):
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    if db.execute("SELECT 1 FROM sqlite_master WHERE name = 'sends'").fetchone():
        kept = [db.execute(f"SELECT rowid, * FROM {t} ORDER BY rowid").fetchall()
                for t in ("sends", "senders", "sender_secret")]
        print(hashlib.sha256(repr(kept).encode()).hexdigest())
PY
}

# The longer limits. Nine more sends for the address that sent one, nineteen
# copies of the largest log, and nineteen more waiting posters, an hour old, for
# the address that sent one.
node "$here/smoke.mjs" "$base" seed || fail=1
stop
storage sends '
key = db.execute("SELECT key FROM senders ORDER BY at, rowid LIMIT 1 OFFSET ?",
                 (db.execute("SELECT COUNT(*) FROM senders").fetchone()[0] - 2,)).fetchone()[0]
db.executemany("INSERT INTO senders (key, item, at) VALUES (?, ?, ?)", [(key, "", now)] * 9)
db.executemany("INSERT INTO sends (at, send_id, body) "
               "SELECT at, ?, body FROM sends ORDER BY length(body) DESC LIMIT 1",
               [(f"{i + 1000000:032x}",) for i in range(19)])
'
storage posters '
key, item = db.execute("SELECT key, item FROM senders JOIN posters ON id = item WHERE name = ?",
                       ("Held Example",)).fetchone()
db.execute("UPDATE senders SET at = ? WHERE key = ?", (now - 3600000, key))
for i in range(19):
    copy = f"{i:032x}"
    db.execute("INSERT INTO posters (id, at, name, link, title, note, type, width, height, bytes, status) "
               "SELECT ?, at, name, link, title, note, type, width, height, bytes, status "
               "FROM posters WHERE id = ?", (copy, item))
    db.execute("INSERT INTO senders (key, item, at) VALUES (?, ?, ?)", (key, copy, now - 3600000))
'
check "no address is in the storage" '! grep -rqaE "2001:db8|203\.0\.113|198\.51\.100" "$work/state/v3/do"'
start
node "$here/smoke.mjs" "$base" counted || fail=1
two="$("$script" posters reject 00000000000000000000000000000001 00000000000000000000000000000002)"
check "posters reject takes several ids" '[[ "$(grep -c "is now rejected" <<<"$two")" == 2 ]]'
check "posters reject wants ids or --all, not both" '! "$script" posters reject 2>/dev/null && ! "$script" posters reject --all 00000000000000000000000000000001 2>/dev/null'
"$script" posters reject --all >/dev/null
check "posters reject --all leaves none new" '[[ -z "$("$script" posters list --status new)" ]]'
check "usage list has nothing to say about a store with room" '[[ -z "$("$script" usage list 2>&1 >/dev/null)" ]]'
stop
storage sends '
left = 300 - db.execute("SELECT COUNT(*) FROM senders").fetchone()[0]
db.executemany("INSERT INTO senders (key, item, at) VALUES (?, ?, ?)",
               [(f"{i:032x}", "", now) for i in range(left)])
'
storage posters '
left = 60 - db.execute("SELECT COUNT(*) FROM posters WHERE at > ?", (now - 86400000,)).fetchone()[0]
db.executemany("INSERT INTO posters (id, at, name, link, title, note, type, width, height, bytes, status) "
               "SELECT ?, ?, name, link, title, note, type, width, height, bytes, ? FROM posters LIMIT 1",
               [(f"{i + 1000:032x}", now, "rejected") for i in range(left)])
'
start
node "$here/smoke.mjs" "$base" everybody || fail=1
stop
storage sends '
db.execute("DELETE FROM senders")
stored = db.execute("SELECT COUNT(*) FROM sends").fetchone()[0]
db.executemany("INSERT INTO sends (at, send_id, body) VALUES (?, ?, ?)",
               [(now, f"{i:032x}", "{}") for i in range(2000 - stored)])
'
start
"$script" usage list >/dev/null 2>&1
before="$(rows)"
node "$here/smoke.mjs" "$base" full || fail=1
check "a send the full store refuses writes no row" '[[ -n "$before" && "$(rows)" == "$before" ]]'
check "usage list says the store is full" '[[ "$("$script" usage list 2>&1 >/dev/null)" == *"is full"* ]]'
"$script" usage prune --before 2999-01-01 >/dev/null
check "and a prune does" '[[ "$(rows)" != "$before" ]]'
check "a prune makes room" '[[ -z "$("$script" usage list 2>&1)" ]]'

if [[ "$fail" != 0 ]]; then
    echo "smoke: the script checks failed" >&2
    exit 1
fi
echo "smoke: all phases passed"
