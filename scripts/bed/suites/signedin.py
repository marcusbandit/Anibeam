"""A released version signed in to AniList and MyAnimeList (the stand-ins of kit/providers.py) as an
invented person, used for a while, closed, and opened by this build in the same app folders with
the tokens in the system keyring: still signed in, every list, mark, score, note, progress and stat
as it was, nothing sent to a tracker by the update itself, and the next watch written right. Then
the same first start once more with the trackers down."""

import copy
import gc
import hashlib
import itertools
import json
import os
import pathlib
import platform
import re
import shutil
import sqlite3
import stat
import subprocess
import threading
import time

from kit import Blocked, check, expect
from kit import fill, media, old
from kit.providers import HOSTS, StandIn, World, credentials_step
from suites.privacy import keyring_up, own_folders

RELEASES = {"v2.6.0": ("linux", "windows", "macos"), "v2.5.1": ("linux",), "v2.4.0": ("linux",), "v2.0.0": ("linux",)}
TRACKERS = ("Anilist", "Mal")
SHOWS = {"Lantern Harbor": 5, "Clockwork Meadow": 3, "Salt and Static": 3, "Paper Comet": 1,
         "Tidewater Letters": 3, "Iron Thicket": 2}
NOTE = "Alex Example: the ferry scene in episode three, watch it again with Sam."
PAUSED_NOTE = "Paused after the storm episode."
REWATCH_NOTE = "Second time through."
_turn = itertools.count(1)


# The account the person signs in to: a show in every status on both lists ------------------------

def account() -> World:
    w = World()
    w.put_anilist("Lantern Harbor", "CURRENT", progress=1, started={"year": 2026, "month": 12, "day": 1})
    w.put_anilist("Clockwork Meadow", "PLANNING")
    w.put_anilist("Salt and Static", "REPEATING", progress=1, score=85, repeat=1, notes=REWATCH_NOTE,
                  started={"year": 2024, "month": 1, "day": 4}, completed={"year": 2024, "month": 2, "day": 9})
    w.put_anilist("Paper Comet", "COMPLETED", progress=1, score=90, completed={"year": 2025, "month": 8, "day": 10})
    w.put_anilist("Tidewater Letters", "PAUSED", progress=2, score=70, notes=PAUSED_NOTE,
                  started={"year": 2025, "month": 3, "day": 2})
    w.put_anilist("Iron Thicket", "DROPPED", progress=1, score=40, started={"year": 2025, "month": 5, "day": 6})
    w.put_anilist("Quiet Orbit", "PLANNING")
    w.put_anilist("Velvet Signal", "CURRENT", progress=4, started={"year": 2026, "month": 10, "day": 5})
    w.put_mal("Lantern Harbor", "watching", watched=1)
    w.put_mal("Clockwork Meadow", "plan_to_watch")
    w.put_mal("Salt and Static", "completed", watched=1, score=8, comments=REWATCH_NOTE, rewatching=True, times=1)
    w.put_mal("Paper Comet", "completed", watched=1, score=9)
    w.put_mal("Tidewater Letters", "on_hold", watched=2, score=7, comments=PAUSED_NOTE)
    w.put_mal("Iron Thicket", "dropped", watched=1, score=4)
    w.put_mal("Quiet Orbit", "plan_to_watch")
    w.put_mal("Velvet Signal", "watching", watched=4)
    w.mal[w.show("Lantern Harbor").mal]["start_date"] = "2026-12-01"
    return w


def library(bed) -> pathlib.Path:
    """Two-minute clips, long enough for a watch to count."""
    folder = bed.work / "library"
    for show, count in SHOWS.items():
        for n in range(1, count + 1):
            media.clip(folder / show / f"{show} - {n:02d}.mkv", cache=bed.clips, seconds=120)
    return folder


# Steps that run the same on every version ------------------------------------------------------

def wait(tag: str, js: str, seconds: int) -> list:
    """Until the JS is true. 2.0.0's driver has no `until`, so there it is a chain of one second
    waits that jumps to its end once true (fill.jumps fills in where)."""
    if old.version(tag) >= (2, 2, 0):
        return [{"until": js, "timeout": seconds * 1000}]
    key = f"w{next(_turn)}"
    look = f"(function(){{ try {{ if ({js}) {{ driver.item.at = __JUMP_{key}__; return true }} }} catch (e) {{}} return false }})()"
    end = {"eval": f"(function(){{ try {{ return !!({js}) }} catch (e) {{ return false }} }})() || '{key} still busy'",
           "expect": True}
    return [x for _ in range(seconds) for x in ({"wait": 1000}, {"eval": look})] + [end]


def tagged(name: str, js: str) -> dict:
    """An eval whose value comes back as [name, value], so it is found again whatever ran before."""
    return {"eval": f"[{json.dumps(name)}, (function(){{ try {{ return {js} }} catch (e) {{ return {{error: String(e)}} }} }})()]"}


def picked(values, name):
    found = [v[1] for v in values if isinstance(v, list) and len(v) == 2 and v[0] == name]
    return found[-1] if found else None


def sid(show):
    return f"vars.ids[{json.dumps(show)}]"


IDS = ("(function(){ vars.ids = {}; ['All', 'Watched', 'Hidden'].forEach(function(tab){"
       " Door.call('ListSeries', {tab: tab, query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: true})"
       ".reply.series.forEach(function(s){ vars.ids[s.path.split(/[\\\\/]/).pop()] = s.id }) }); return vars.ids })()")

# What fill.READ reads, with every tab's shows: All leaves out the watched ones
READ = """(function(){
  var o = {};
  function c(n, a){ try { o[n] = Door.call(n, a || {}) } catch (e) { o[n] = {error: String(e)} } return o[n] }
  o.GetSeries = {};
  ['All', 'Watched', 'Hidden'].forEach(function(tab){
    var ls = o[tab === 'All' ? 'ListSeries' : 'ListSeries' + tab] = Door.call('ListSeries',
      {tab: tab, query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: true});
    ((ls.reply || {}).series || []).forEach(function(s){ o.GetSeries[s.id] = Door.call('GetSeries', {series: s.id}) });
  });
  c('ListSources'); c('GetPreferences'); c('GetSettings'); c('ListWatching'); c('GetTrackers');
  c('ListNotInterested'); c('ListPlanning'); c('ListRepoEndpoints');
  c('GetStats', {year: null, utc_offset: 0, month_starts: []});
  c('RecentEvents', {limit: 1000});
  return o;
})()"""


# Whether a visible item on screen, a text field too, holds the words
SHOWN = ("(function(needle){ var found = false; function walk(it){ if (!it || !it.visible || it.opacity === 0 || found) return;"
         " if (it.text !== undefined && String(it.text).indexOf(needle) >= 0) { found = true; return }"
         " var k = it.children; for (var i = 0; i < k.length; i++) walk(k[i]) } walk(window.contentItem); return found })(%s)")


def play(show: str, number: int) -> dict:
    """An episode played to its end as the player reports it: its length, then a tick every
    1.25 s of position (the session rules count only steps that small)."""
    name = f"play {show} {number}"
    return tagged(name, (
        "(function(){ var d = Door.call('GetSeries', {series: %s}).reply.detail;"
        " var ep = d.episodes.filter(function(e){ return e.number === %d })[0];"
        " if (!ep) return {error: 'no episode %d'};"
        " var s = Door.call('OpenPlayback', {file: ep.file}); if (s.error) return s;"
        " var id = s.reply.session.session, r = Door.call('ReportChapters', {session: id, chapters: [], duration: 120});"
        " if (r.error) return r;"
        " for (var p = 0; p <= 120; p += 1.25) { r = Door.call('Tick', {session: id, position: p, paused: false}); if (r.error) return r }"
        " return Door.call('ClosePlayback', {session: id, position: 120, reason: 'Ended'}) })()"
    ) % (sid(show), number, number))


def op(name: str, call: str, args_js: str) -> dict:
    return tagged(name, f"Door.call({json.dumps(call)}, {args_js})")


def sign_in(stand: StandIn, tag: str, tracker: str) -> list:
    """The tracker's Link button as Frame runs it, the provider's page approved in the browser
    and its redirect followed into the app's listener (StandIn.sign_in's browser part)."""
    key = tracker.lower()
    browser = next(s for s in stand.sign_in(tracker) if s.get("as") == "opened")
    return [
        credentials_step(tracker),
        {"eval": f"frame.item.connectTracker({json.dumps(tracker)})", "expect": True},
        *wait(tag, f"!!frame.item.signInUrls[{json.dumps(tracker)}]", 30),
        browser,
        *wait(tag, "vars.signin !== null", 90),
        tagged(f"tab {key}", "vars.signin"),
        *wait(tag, f"Door.call('GetTrackers', {{}}).reply.state.{key}.connected === true", 60),
    ]


def use(stand: StandIn, tag: str, lib: pathlib.Path) -> list:
    """What the person does in the old version: adds the library, signs in to both trackers,
    watches, rates and notes a few things, changes lists and the profile's settings."""
    v = old.version(tag)
    steps = [
        op("add", "AddSource", json.dumps({"path": str(lib)})),
        *fill.settle(tag),
        {"eval": IDS},
    ]
    for show in SHOWS:
        steps.append(op(f"match {show}", "ApplyMatch",
                        f"{{series: {sid(show)}, target: {{Anilist: {{id: {stand.world.show(show).id}, season: null}}}}}}"))
    steps += fill.settle(tag, 400)
    for tracker in TRACKERS:
        steps += sign_in(stand, tag, tracker)
        steps += fill.settle(tag, 300)
    steps += [
        op("refresh", "RefreshProgress", "{tracker: null}"),
        op("refresh watching", "RefreshWatching", "{force: true}"),
        *fill.settle(tag, 300),
        {"eval": IDS},
        op("mark Lantern 2", "MarkEpisode", f"{{series: {sid('Lantern Harbor')}, episode: 2}}"),
        *fill.settle(tag),
        play("Lantern Harbor", 3),
        *fill.settle(tag),
        op("score Lantern", "SetScore", f"{{series: {sid('Lantern Harbor')}, score: 8.5}}"),
        op("score Iron", "SetScore", f"{{series: {sid('Iron Thicket')}, score: 5}}"),
        *fill.settle(tag),
        play("Salt and Static", 2),
        *fill.settle(tag),
        op("preferences", "SetPreferences",
           "(function(){ var p = Door.call('GetPreferences', {}).reply.preferences; p.title_language = 'English';"
           " p.library_sort = 'MyScore'; p.library_direction = 'Desc'; p.library_show_watched = true; return {preferences: p} })()"),
    ]
    if v >= (2, 4, 0):
        steps += [
            op("notes Lantern", "SetSeriesNotes", f"{{series: {sid('Lantern Harbor')}, notes: {json.dumps(NOTE)}}}"),
            op("status Clockwork", "SetListStatus", f"{{series: {sid('Clockwork Meadow')}, status: 'Watching'}}"),
            op("plan Ferns", "PlanToWatch", "{anilist_id: 910010}"),
        ]
    else:
        steps.append(op("mark Clockwork 1", "MarkEpisode", f"{{series: {sid('Clockwork Meadow')}, episode: 1}}"))
    if v >= (2, 5, 0):
        steps.append(op("score Quiet Orbit", "SetShowScore", "{anilist_id: 910005, score: 7.5}"))
    return fill.jumps(steps + fill.settle(tag, 300))


def read(tag: str, prefix: str, texts=False) -> list:
    """Everything the person's data shows up in, and the pages as pictures. `tag` "" is this build."""
    first = fill.settle(tag, 300) if tag else quiet(120)
    steps = [*first, {"eval": IDS}, {"eval": READ}, {"page": "library", "shot": f"{prefix}-library"}]
    if tag and old.version(tag) < (2, 2, 0):
        return fill.jumps(steps)
    steps += [
        {"eval": f"frame.item.go('series', {{id: {sid('Lantern Harbor')}}}); true"},
        {"wait": 3000} if tag else {"until": "driver.item.pageReady('series')", "timeout": 30000},
        {"wait": 1200},
        {"shot": f"{prefix}-series"},
    ]
    if texts:
        steps += [{"texts": "series"},
                  # The notes open from the page's More menu, as "Your notes"
                  {"eval": "(function(){ var i = frame.item.pageItem.moreItems().filter(function(m){ return m.icon === 'pencil' })[0];"
                           " if (!i) return false; i.action(); return true })()", "expect": True},
                  {"wait": 1200}, {"shot": f"{prefix}-notes"}, tagged("notes shown", SHOWN % json.dumps(NOTE)),
                  {"key": "Escape"}, {"wait": 500},
                  {"page": "settings", "props": {"tab": "tracking"}, "shot": f"{prefix}-tracking", "timeout": 30000},
                  {"texts": "tracking"},
                  {"page": "watching", "shot": f"{prefix}-watching", "timeout": 30000}]
    return steps


def quiet(seconds: int) -> list:
    """Until the core has had no job for a second and a half, or `seconds` have gone by; then the
    jobs still running, as "jobs left", for the check to name."""
    k = f"vars.z{next(_turn)}"
    js = (f"(function(){{ if (!{k}t) {k}t = Date.now(); if (Date.now() - {k}t > {seconds * 1000}) return true;"
          f" var n = Door.call('ListJobs', {{}}).reply.jobs.length; if (n > 0) {{ {k} = 0; return false }}"
          f" if (!{k}) {{ {k} = Date.now(); return false }} return Date.now() - {k} > 1500 }})()")
    return [{"until": js, "timeout": (seconds + 30) * 1000},
            tagged("jobs left", "Door.call('ListJobs', {}).reply.jobs")]


def stuck(values) -> list:
    return [j for v in values if isinstance(v, list) and len(v) == 2 and v[0] == "jobs left" for j in (v[1] or [])]


def next_watch(episode: int) -> list:
    return [*quiet(120), {"eval": IDS}, play("Lantern Harbor", episode), *quiet(120),
            tagged("cards", "Door.call('GetSeries', {series: %s}).reply.detail.card" % sid("Lantern Harbor")),
            tagged("state", "Door.call('GetTrackers', {}).reply.state")]


# The keyring and the app's own folders ----------------------------------------------------------

def run(args, **more):
    env = dict(os.environ, MSYS_NO_PATHCONV="1")
    try:
        return subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=60, env=env, **more)
    except subprocess.TimeoutExpired:
        raise Blocked(f"{' '.join(map(str, args))[:120]} did not answer in a minute")


KEYS = ("anilist.access_token", "mal.access_token", "mal.refresh_token")


def keyring_entries(bed) -> dict:
    """Anibeam's keys in the system keyring, with their values where the platform tells them."""
    found = {}
    if bed.platform == "linux":
        for key in KEYS:
            for attribute in ("username", "user"):
                said = run(["secret-tool", "lookup", "service", "anibeam", attribute, key])
                if said.returncode == 0 and said.stdout.strip():
                    found[key] = said.stdout.strip()
                    break
    elif bed.platform == "macos":
        # Without -w: reading the secret itself asks the person to allow it, on a dialog nobody answers
        for key in KEYS:
            if run(["security", "find-generic-password", "-s", "anibeam", "-a", key]).returncode == 0:
                found[key] = None
    else:
        said = run(["cmdkey", "/list"])
        for line in said.stdout.splitlines():
            for key in KEYS:
                if key in line and "anibeam" in line:
                    found[key] = None
    return found


def keyring_clear(bed):
    if bed.platform == "linux":
        run(["secret-tool", "clear", "service", "anibeam"])
    elif bed.platform == "macos":
        for _ in range(20):
            if run(["security", "delete-generic-password", "-s", "anibeam"]).returncode:
                break
    else:
        for line in run(["cmdkey", "/list"]).stdout.splitlines():
            if "anibeam" in line and ":" in line:
                target = line.split(":", 1)[1].strip()
                run(["cmdkey", f"/delete:{target}"])
                run(["cmdkey", f"/delete:{target.split('target=')[-1]}"])


NAMES = ("anibeam", "qbittorrent")


def leftovers(bed) -> list:
    """Anibeam and the torrent client it started, still running when none should be, ended so
    their files can go."""
    if bed.platform == "windows":
        rows = [line.strip('"').split('","') for line in run(["tasklist", "/FO", "CSV", "/NH"]).stdout.splitlines()]
        found = [(r[1], r[0]) for r in rows if len(r) > 1 and any(n in r[0].lower() for n in NAMES)]
        for pid, _ in found:
            run(["taskkill", "/F", "/T", "/PID", pid])
    else:
        rows = [line.split(None, 1) for line in run(["ps", "-eo", "pid=,comm="]).stdout.splitlines()]
        found = [(r[0], r[1]) for r in rows if len(r) == 2 and any(n in r[1].lower() for n in NAMES)]
        for pid, _ in found:
            run(["kill", "-9", pid])
    return [name for _, name in found]


def sockets(folder, names):
    """What a copy of the app's folders leaves out: sockets and pipes, which cannot be copied."""
    return [n for n in names if not (os.path.islink(os.path.join(folder, n)) or os.path.isdir(os.path.join(folder, n))
                                     or stat.S_ISREG(os.stat(os.path.join(folder, n)).st_mode))]


def gone(folder: pathlib.Path):
    gc.collect()  # a sqlite connection left to the collector keeps its file open on Windows
    for _ in range(60):
        shutil.rmtree(folder, ignore_errors=True)
        if not folder.exists():
            return
        time.sleep(0.5)
    running = run(["tasklist"] if platform.system() == "Windows" else ["ps", "-eo", "pid,comm"]).stdout
    raise Blocked(f"{folder} could not be emptied: {sorted(p.name for p in folder.rglob('*'))[:20]}\n{running[-3000:]}")


DAY = 86400


def age(db: pathlib.Path) -> list:
    """Moves the tracker caches' clocks a day back, as when the update is opened the day after the
    old version last read the lists: a cache younger than five minutes is not read again at all.
    Returns where each account's token went, as the file says."""
    conn = sqlite3.connect(db)
    try:
        for (at,) in conn.execute("SELECT progress_fetched_at FROM tracker_accounts WHERE progress_fetched_at IS NOT NULL").fetchall():
            back = DAY * (1000 if at > 10 ** 12 else 1)
            conn.execute("UPDATE tracker_accounts SET progress_fetched_at = ? WHERE progress_fetched_at = ?", (at - back, at))
        for (table,) in conn.execute("SELECT name FROM sqlite_master WHERE type = 'table'").fetchall():
            cols = [r[1] for r in conn.execute(f'PRAGMA table_info("{table}")')]
            if "key" in cols and "value" in cols:
                for value, in conn.execute(f'SELECT value FROM "{table}" WHERE key = ?', ("watching_fetched_at",)).fetchall():
                    if str(value).strip().isdigit():
                        at = int(value)
                        conn.execute(f'UPDATE "{table}" SET value = ? WHERE key = ?',
                                     (str(at - DAY * (1000 if at > 10 ** 12 else 1)), "watching_fetched_at"))
        conn.commit()
        conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        return conn.execute("SELECT tracker, secret_store FROM tracker_accounts").fetchall()
    finally:
        conn.close()


def data_dir(folders) -> pathlib.Path:
    for f in folders:
        found = sorted(pathlib.Path(f).rglob("anibeam.db"))
        if found:
            return found[0].parent
    raise Blocked(f"no anibeam.db in {', '.join(map(str, folders))}")


def docker_args(bed, env: dict) -> str:
    """What 2.0.0's container needs to be this machine: the folders, the session bus with the
    keyring on it, the stand-ins' names and the CA that signs them."""
    bundle = bed.work / "ca-bundle.crt"
    shutil.copyfile("/etc/ssl/certs/ca-certificates.crt", bundle)
    args = [f"-e {k}={v}" for k, v in env.items()]
    if os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
        args.append(f"-e DBUS_SESSION_BUS_ADDRESS={os.environ['DBUS_SESSION_BUS_ADDRESS']}")
    args += [f"--add-host {h}:127.0.0.1" for h in HOSTS]
    args += [f"-e SSL_CERT_FILE={bundle}", f"-v {bundle}:/etc/ca-certificates/extracted/tls-ca-bundle.pem:ro"]
    return " ".join(args)


# Comparing --------------------------------------------------------------------------------------

def writes(stand: StandIn, since: int) -> list:
    """Every write that reached a tracker, or tried to: AniList mutations and MyAnimeList's
    list changes, answered or not."""
    out = []
    for r in stand.log[since:]:
        if r["service"] == "anilist" and r["host"] == "graphql.anilist.co":
            body = json.dumps(r.get("body"))
            if r.get("kind") == "mutation" or "mutation" in body or "SaveMediaListEntry" in body:
                out.append(f"AniList {r.get('ops') or body[:200]} {json.dumps(r.get('variables') or {})[:300]} -> {r.get('status') or r.get('fault')}")
        elif r["service"] == "mal" and r["method"] not in ("GET", "HEAD") and not r["path"].endswith("/oauth2/token"):
            out.append(f"MyAnimeList {r['method']} {r['path']} {json.dumps(r.get('form') or {})[:300]} -> {r.get('status') or r.get('fault')}")
    return out


def sign_ins(stand: StandIn, since: int) -> list:
    """A sign-in page opened or a code exchanged. A refresh of a token is not a sign-in."""
    return [f"{r['service']} {r['method']} {r['host']}{r['path']}" for r in stand.log[since:]
            if "/authorize" in r["path"] or (r.get("form") or {}).get("grant_type") == "authorization_code"]


def refreshes(stand: StandIn, since: int) -> int:
    return sum((r.get("form") or {}).get("grant_type") == "refresh_token" for r in stand.log[since:])


def accounts(state) -> dict:
    keep = ("connected", "username", "user_id", "expires_at")
    return {t: {k: (state or {}).get(t, {}).get(k) for k in keep} for t in ("anilist", "mal")}


# The clocks of a tracker read, which a read of the lists at the first start moves on. They may
# only move forward; every other column stays as it was.
READ_AGAIN = {("tracker_accounts", "progress_fetched_at"), ("tracker_entries", "fetched_at"),
              ("tracker_lists", "fetched_at")}
READ_AGAIN_KEYS = ("last_sync", "fetched_at", "progress_fetched_at")
# The tracker's own clock on an entry of Watching or Planning, read again
LISTED_AGAIN = re.compile(r"^List(Watching|Planning)\.reply\.list\.entries\[\d+\]\.updated_at$")


REFIT = {"tracker_entries", "rec_ranked", "rec_state"}


def by_id(read: dict) -> dict:
    """Watching and Planning in the order of their shows, not of their last change on the tracker."""
    read = copy.deepcopy(read)
    for key in ("ListWatching", "ListPlanning"):
        listed = (read.get(key) or {}).get("reply", {}).get("list") or {}
        if isinstance(listed.get("entries"), list):
            listed["entries"].sort(key=lambda e: e.get("anilist_id") or 0)
    return read


def settings_changes(snap: pathlib.Path, data: pathlib.Path, down: bool) -> list:
    """The settings rows, key by key: the matcher's version may move on (fill.provided), and
    with the trackers up the Watching clock may move forward. Nothing else changes."""
    conn = sqlite3.connect(f"file:{snap.as_posix()}?mode=ro", uri=True)
    old_ = dict(conn.execute("SELECT key, value FROM settings"))
    conn.close()
    conn = fill.open_three(data)
    try:
        where = next(s for s in ("main", "stats", "settings") if "settings" in fill.tables(conn, s))
        new = dict(conn.execute(f"SELECT key, value FROM {where}.settings"))
    finally:
        conn.close()
    out = []
    for k, v in old_.items():
        if k not in new:
            out.append(f"settings: {k} is gone, it was {fill.short(v)}")
        elif new[k] != v and k != "auto_match_version" and not forward_clock(k, v, new[k], down):
            out.append(f"settings: {k} changed: {fill.short(v, 300)} -> {fill.short(new[k], 300)}")
    return out


def forward_clock(key, was, now, down) -> bool:
    if key != "watching_fetched_at" or down:
        return False
    try:
        return float(json.loads(now)) >= float(json.loads(was))
    except ValueError:
        return False


def content(db: pathlib.Path) -> str:
    """What a database holds, row by row, whatever its WAL and page layout."""
    folder = db.parent.parent / f".{db.stem}-look"
    shutil.rmtree(folder, ignore_errors=True)
    conn = sqlite3.connect(fill.snapshot(db.parent, folder, db.name))
    try:
        return hashlib.sha256("\n".join(conn.iterdump()).encode()).hexdigest()
    finally:
        conn.close()
        shutil.rmtree(folder, ignore_errors=True)


def read_again(line: str) -> bool:
    path, _, rest = line.partition(": ")
    if (path.rsplit(".", 1)[-1] not in READ_AGAIN_KEYS and not LISTED_AGAIN.match(path)) or " became " not in rest:
        return False
    was, _, now = rest.partition(" became ")
    try:
        return float(now) >= float(was)
    except ValueError:
        return False


def page_words(texts: dict, name: str) -> str:
    return json.dumps(texts.get(name), ensure_ascii=False)


# The check --------------------------------------------------------------------------------------

def releases(bed):
    return bed.work.parent / "releases"


class Halt(Exception):
    """The rest of the check cannot run: a problem already says why."""


class Update:
    """One release's data, made signed in, and this build's first starts on it."""

    def __init__(self, bed, tag, stand):
        self.bed, self.tag, self.s = bed, tag, stand
        self.v = old.version(tag)
        self.env, self.folders = own_folders(bed)
        self.problems = []
        self.halted = False

    def problem(self, text):
        self.problems.append(text)

    def clean(self):
        leftovers(self.bed)
        keyring_clear(self.bed)
        for f in self.folders:
            gone(pathlib.Path(f))

    def old_app(self):
        app = old.app(self.tag, self.bed.platform, releases(self.bed))
        env = dict(self.env)
        if self.tag == "v2.0.0":
            env = {"ANIBEAM_DOCKER_ARGS": docker_args(self.bed, {k: str(v) for k, v in self.env.items()})}
            for f in self.env.values():
                pathlib.Path(f).mkdir(parents=True, exist_ok=True)
        return app, env

    def made(self):
        """The old version used, closed, and opened again to read it all back."""
        bed, s = self.bed, self.s
        app, env = self.old_app()
        lib = library(bed)
        ran = app.drive(use(s, self.tag, lib), out=bed.out, name="old-use", env=env, timeout=1500)
        refused = [f"{v[0]}: {json.dumps(v[1].get('error'))[:300]}" for v in ran.values
                   if isinstance(v, list) and len(v) == 2 and isinstance(v[1], dict) and v[1].get("error")]
        expect(not refused, f"{self.tag} refused what the person did, so the check is wrong for it:\n" + "\n".join(refused))
        for t in ("anilist", "mal"):
            tab = picked(ran.values, f"tab {t}") or {}
            expect(tab.get("stage") == "done" and tab.get("status") == 200,
                   f"{self.tag}'s {t} sign-in did not finish in the browser: {json.dumps(tab)[:500]}")
        if "keyring unavailable" in ran.log:
            if self.bed.platform != "linux" or self.tag != "v2.0.0":
                raise Blocked(f"{self.tag} found no keyring on this runner, so its tokens went to a file")
            bed.note("2.0.0 in its container found no keyring, so its tokens are in secrets.json")
        self.old_writes = writes(s, 0)
        bed.note(f"{self.tag} sent {len(self.old_writes)} writes while used: " + "; ".join(self.old_writes)[:1500])
        mark = s.mark()
        back = app.drive(read(self.tag, "old"), out=bed.out, name="old-read", env=env, timeout=900)
        self.before = fill.the_read(back.values)
        (bed.out / "old-read.json").write_text(json.dumps(self.before, indent=1, ensure_ascii=False), encoding="utf-8")
        again = writes(s, mark)
        if again:
            bed.note(f"{self.tag} itself sent {len(again)} writes when started again: {again[:5]}")
        state = self.before["GetTrackers"]["reply"]["state"]
        for t in ("anilist", "mal"):
            expect(state[t]["connected"], f"{self.tag} is not signed in to {t} when started again: {state[t]}")
        left = leftovers(bed)
        if left:
            bed.note(f"still running after {self.tag} closed: {left}")
        self.data = data_dir(self.folders)
        expect((self.data / "anibeam.db").exists() and not (self.data / "library.db").exists(),
               f"{self.tag} left {sorted(p.name for p in self.data.iterdir())}")
        stores = age(self.data / "anibeam.db")
        for key in ("ListWatching", "ListPlanning"):
            listed = (self.before.get(key) or {}).get("reply", {}).get("list") or {}
            if isinstance(listed.get("fetched_at"), (int, float)):
                listed["fetched_at"] -= DAY
        bed.note(f"the tracker caches made a day old; the tokens are kept in {stores}")
        self.snap = fill.snapshot(self.data, bed.work / "snap")
        self.print_before = content(self.data / "anibeam.db")
        self.keyring = keyring_entries(bed)
        bed.note(f"in the keyring after {self.tag}: {sorted(self.keyring)}")
        self.tokens = {t: set(s.tokens[t]) for t in ("anilist", "mal")}
        self.world = (copy.deepcopy(s.world.anilist), copy.deepcopy(s.world.mal))
        self.kept = bed.work / "kept"
        for i, f in enumerate(self.folders):
            if pathlib.Path(f).exists():
                shutil.copytree(f, self.kept / str(i), symlinks=True, ignore=sockets)
        lantern = next(c for c in self.before["ListSeries"]["reply"]["series"]
                       + self.before["ListSeriesWatched"]["reply"]["series"] if c["path"].endswith("Lantern Harbor"))
        self.watched = lantern.get("watched") or 0
        listed = s.world.anilist[s.world.show("Lantern Harbor").id]["progress"]
        bed.note(f"Lantern Harbor before the update: {self.watched} watched here, {listed} on AniList")

    def restore(self):
        left = leftovers(self.bed)
        if left:
            self.bed.note(f"still running after the app closed, ended before the folders were put back: {left}")
        for i, f in enumerate(self.folders):
            gone(pathlib.Path(f))
            if (self.kept / str(i)).exists():
                shutil.copytree(self.kept / str(i), f, symlinks=True)
        self.s.world.anilist, self.s.world.mal = copy.deepcopy(self.world[0]), copy.deepcopy(self.world[1])

    def first_start(self, name, down=False):
        """This build's first start on the old data. Fails nothing itself; collects problems."""
        bed, s = self.bed, self.s
        mark = s.mark()
        # A system dialog is drawn on the runner's screen, not in the app's window
        screen = None
        if bed.platform == "macos":
            screen = threading.Timer(60, lambda: run(["screencapture", "-x", bed.out / f"{name}-screen.png"]))
            screen.start()
        try:
            ran = bed.drive(read("", name, texts=True), name=f"{name}-read", env=self.env, timeout=900)
        finally:
            if screen:
                screen.cancel()
        after = fill.the_read(ran.values)
        (bed.out / f"{name}-read.json").write_text(json.dumps(after, indent=1, ensure_ascii=False), encoding="utf-8")
        label = "with the trackers down" if down else "with the trackers up"
        left = stuck(ran.values)
        if left:
            self.problem(f"{label}: jobs still running after the first start's first 120 s: {json.dumps(left)[:800]}")
            asked = not [r for r in s.log[mark:] if r["service"] in ("anilist", "mal")]
            if not down and asked:
                # Every later start waits on the same thing, so the rest would only time out
                self.halted = True
                self.problem(f"{label}: this build never reached either tracker"
                             + (f"; the system asks for the login keychain's password ({name}-screen.png)"
                                if bed.platform == "macos" else "")
                             + ". Every later start would wait the same, so the rest of the check did not run")
        if ran.warnings:
            self.problem(f"{label}: errors in the log:\n" + "\n".join(ran.warnings[:10]))
        was, now = accounts(self.before["GetTrackers"]["reply"]["state"]), accounts(after["GetTrackers"]["reply"]["state"])
        if was != now:
            self.problem(f"{label}: the accounts read {now} after the update, {was} before")
        again = sign_ins(s, mark)
        if again:
            self.problem(f"{label}: the first start signed in again: {again}")
        if refreshes(s, mark):
            bed.note(f"{label}: the first start refreshed a token {refreshes(s, mark)} times")
        sent = writes(s, mark)
        if sent:
            self.problem(f"{label}: the update itself sent {len(sent)} writes to a tracker:\n" + "\n".join(sent[:10]))
        if not down:
            used = {r["token"] for r in s.log[mark:] if r.get("token")}
            if not used:
                self.problem(f"{label}: the first start read nothing from either tracker")
        if not (self.data / "library.db").exists():
            self.problem(f"{label}: the new build made no library.db in {self.data}")
            return
        if content(self.data / "anibeam.db") != self.print_before:
            self.problem(f"{label}: the new build changed anibeam.db, which it must only read")
        self.same(label, name, after, down)
        self.pages(label, ran)
        self.secrets(label)

    def same(self, label, name, after, down):
        found, unread = fill.compare_reads(by_id(self.before), by_id(after))
        moved = [d for d in found if read_again(d)]
        found = [d for d in found if not read_again(d)]
        saved = set(fill.FRESH)
        fill.FRESH |= READ_AGAIN
        try:
            rows, counts = fill.compare_rows(self.snap, self.data)
        finally:
            fill.FRESH.clear()
            fill.FRESH |= saved
        rows = [d for d in rows if not d.startswith("settings.value:")] + settings_changes(self.snap, self.data, down)
        if not down:
            # What the first start's read of the lists may change: the tracker's own entries as
            # this build reads them, and Recommended fitted again from them. The library's cards
            # (status, score, watched) and every other row are held to what they were.
            again = [d for d in rows if d.split(".")[0].split(":")[0] in REFIT]
            rows = [d for d in rows if d not in again]
            moved += again
        if moved:
            self.bed.note(f"{label}: changed by reading the lists again: {'; '.join(moved)[:1500]}")
        kept = sum(k for _, k in counts.values())
        total = sum(n for n, _ in counts.values())
        self.bed.note(f"{label}: {kept} of {total} rows in {len(counts)} tables found as they were")
        folder = self.bed.out / name
        folder.mkdir(exist_ok=True)
        ours, theirs = fill.verdict(folder, found, rows)
        if theirs:
            self.bed.note(f"{label}: {len(theirs)} differences in what providers gave, in {name}/provided.txt")
        if ours:
            self.problem(f"{label}: {len(ours)} differences in the person's data:\n" + "\n".join(ours[:30]))

    def pages(self, label, ran):
        tracking = page_words(ran.texts, "tracking")
        for who in ("Alex Example", "alex_example"):
            if who not in tracking:
                self.problem(f"{label}: Settings, Tracking does not show the account {who}")
        if self.v >= (2, 4, 0) and picked(ran.values, "notes shown") is not True:
            self.problem(f"{label}: Lantern Harbor's notes do not show the note made in {self.tag}")

    def secrets(self, label):
        now = keyring_entries(self.bed)
        if self.keyring and now != self.keyring:
            self.problem(f"{label}: the keyring held {sorted(self.keyring)} before and {sorted(now)} after"
                         + (" (values changed)" if sorted(now) == sorted(self.keyring) else ""))
        file = self.data / "secrets.json"
        if self.keyring and file.exists() and "access_token" in file.read_text("utf-8", "replace"):
            self.problem(f"{label}: a token is in secrets.json as well as the keyring")

    def watch_next(self, name):
        """The next episode, watched in this build, reaches both lists as it should and nothing else does."""
        s = self.s
        mark = s.mark()
        n = self.watched + 1
        lantern = s.world.show("Lantern Harbor")
        before = (copy.deepcopy(s.world.anilist[lantern.id]), copy.deepcopy(s.world.mal[lantern.mal]))
        ran = self.bed.drive(next_watch(n), name=name, env=self.env, timeout=600)
        if stuck(ran.values):
            self.problem(f"{name}: jobs that did not end: {json.dumps(stuck(ran.values))[:600]}")
        said = picked(ran.values, f"play Lantern Harbor {n}") or {}
        if said.get("error"):
            self.problem(f"{name}: playing episode {n} answered {json.dumps(said)[:300]}")
        card = picked(ran.values, "cards") or {}
        if card.get("watched") != n:
            self.problem(f"{name}: after watching episode {n} the library shows Lantern Harbor at {card.get('watched')}")
        al = [r["variables"] for r in s.requests("anilist", mark) if "SaveMediaListEntry" in r.get("ops", ())]
        ml = [dict(r.get("form", {}), _path=r["path"]) for r in s.requests("mal", mark)
              if r["method"] not in ("GET", "HEAD") and not r["path"].endswith("/oauth2/token")]
        want_al = {"mediaId": lantern.id, "progress": n, "status": "CURRENT"}
        good_al = (len(al) == 1 and all(al[0].get(k) == v for k, v in want_al.items())
                   and not {"startedAt", "completedAt", "repeat", "scoreRaw", "notes"} & set(al[0]))
        if not good_al:
            self.problem(f"{name}: episode {n} reached AniList as {al}, wanted one save of {want_al} and nothing else")
        want_ml = {"num_watched_episodes": str(n), "status": "watching"}
        good_ml = (len(ml) == 1 and ml[0]["_path"].endswith(f"/{lantern.mal}/my_list_status")
                   and all(ml[0].get(k) == v for k, v in want_ml.items())
                   and not {"start_date", "finish_date", "score", "comments", "is_rewatching"} & set(ml[0]))
        if not good_ml:
            self.problem(f"{name}: episode {n} reached MyAnimeList as {ml}, wanted one change of {want_ml} and nothing else")
        tokens = {r["token"] for r in s.log[mark:] if r.get("token") and r["service"] in ("anilist", "mal")}
        fresh = [t[:8] for t in tokens if t not in self.tokens["anilist"] | self.tokens["mal"]]
        if fresh:
            self.problem(f"{name}: the writes used tokens the old version never had: {fresh}")
        e = s.world.anilist[lantern.id]
        for k in ("score", "notes", "repeat", "startedAt"):
            if e.get(k) != before[0].get(k):
                self.problem(f"{name}: Lantern Harbor's {k} on AniList went from {before[0].get(k)} to {e.get(k)}")
        state = picked(ran.values, "state") or {}
        if not (state.get("anilist", {}).get("connected") and state.get("mal", {}).get("connected")):
            self.problem(f"{name}: after the watch the accounts read {accounts(state)}")


def update_check(tag):
    def check_it(bed):
        if bed.platform == "linux":
            keyring_up(bed)
        with StandIn(bed, account()) as s:
            u = Update(bed, tag, s)
            u.clean()
            try:
                u.made()
                u.first_start("new")
                if u.halted:
                    raise Halt()
                u.watch_next("new-next")
                # Once more from the same old data, with both trackers down for the first start
                u.restore()
                s.fault("anilist", "down")
                s.fault("mal", "down")
                u.first_start("down", down=True)
                s.fault("anilist", "ok")
                s.fault("mal", "ok")
                mark = s.mark()
                up = bed.drive([*quiet(120), tagged("state", "Door.call('GetTrackers', {}).reply.state")],
                               name="down-back", env=u.env, timeout=600)
                sent = writes(s, mark)
                if sent:
                    u.problem(f"once the trackers were back, the next start sent {len(sent)} writes nobody made:\n"
                              + "\n".join(sent[:10]))
                state = picked(up.values, "state") or {}
                if accounts(state) != accounts(u.before["GetTrackers"]["reply"]["state"]):
                    u.problem(f"once the trackers were back the accounts read {accounts(state)}")
                u.watch_next("down-next")
            except Halt:
                pass
            finally:
                u.clean()
            expect(not u.problems, f"{len(u.problems)} problems:\n" + "\n\n".join(u.problems))

    check_it.__doc__ = (f"Signed in to AniList and MyAnimeList in {tag}, this build opens with the same accounts and "
                        f"tokens, every list, mark, score and note as it was, sends no write of its own, writes the "
                        f"next watch right, and keeps it all with the trackers down at its first start")
    check(f"signedin.{tag.lstrip('v')}", on=RELEASES[tag], parts=["update.data"], timeout=3000)(check_it)


for _tag in RELEASES:
    update_check(_tag)
