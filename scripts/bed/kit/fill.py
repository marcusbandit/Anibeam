"""A library filled through a released version's own calls, read back through them, and the
same read made of this build, for the update checks. Every name and note is invented."""

import collections
import hashlib
import itertools
import json
import pathlib
import re
import shutil
import sqlite3

from . import media
from .checks import Failed
from .old import version

# The folders of the library. Three are matched by hand on AniList, one is matched or not as the
# version decides, and one is a show nobody has heard of.
SHOWS = {"Sousou no Frieren": 3, "Cowboy Bebop": 3, "Dungeon Meshi": 2, "Lantern Harbor": 2}
LONG = "Mushishi"  # two clips long enough to stop half way and to count as watched
MATCH = {"Sousou no Frieren": 154587, "Mushishi": 457, "Cowboy Bebop": 1}
NOTE = "Alex Example: rewatch the lighthouse arc before season two."

_turn = itertools.count(1)


def library(folder: pathlib.Path, cache: pathlib.Path) -> pathlib.Path:
    media.library(folder, cache=cache, shows=SHOWS)
    for n in (1, 2):
        media.clip(folder / LONG / f"{LONG} - {n:02d}.mkv", cache=cache, seconds=120)
    return folder


def settle(tag: str, seconds: int = 240) -> list:
    """Steps that wait until the core has had no job for a second and a half. 2.0.0's driver
    has no `until`: there it is a chain of one second waits, and the look that finds it quiet
    moves the driver past the rest of the chain (`jumps` fills in where to)."""
    key = f"vars.q{next(_turn)}"
    done = "true" if version(tag) >= (2, 2, 0) else f"(driver.item.at = __JUMP_{key[5:]}__, true)"
    js = ("(function(){ var n = Door.call('ListJobs', {}).reply.jobs.length;"
          " if (n > 0) { %(k)s = 0; return false } if (!%(k)s) { %(k)s = Date.now(); return false }"
          " if (Date.now() - %(k)s > 1500) return %(done)s; return false })()") % {"k": key, "done": done}
    if version(tag) >= (2, 2, 0):
        return [{"until": js, "timeout": seconds * 1000}]
    end = {"eval": f"(function(){{ var n = Door.call('ListJobs', {{}}).reply.jobs.length; return n === 0 }})() || '{key[5:]} still busy'", "expect": True}
    return [x for _ in range(seconds) for x in ({"wait": 1000}, {"eval": js})] + [end]


def jumps(steps: list) -> list:
    """Points each 2.0.0 chain at the step after it."""
    text = json.dumps(steps)
    for i, step in enumerate(steps):
        e = step.get("eval", "")
        if step.get("expect") is True and "still busy'" in e:
            key = e.rsplit("'", 2)[-2].split()[0]
            text = text.replace(f"__JUMP_{key}__", str(i))
    return json.loads(text)


SETUP = """(function(){
  var ls = Door.call('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: true}).reply.series;
  vars.ids = {}; vars.files = {};
  ls.forEach(function(s){
    var name = s.path.split(/[\\\\/]/).pop();
    vars.ids[name] = s.id;
    var d = Door.call('GetSeries', {series: s.id}).reply.detail;
    var eps = (d.episodes.length ? d.episodes : d.unmatched_files).slice().sort(function(a, b){ return a.number - b.number });
    vars.files[name] = eps.map(function(e){ return e.file });
  });
  return {ids: vars.ids, files: vars.files};
})()"""


def op(name: str, call: str, args_js: str) -> dict:
    """One write, its answer kept as [name, answer] so a refusal is named in the check."""
    return {"eval": f"(function(){{ var a = {args_js}; return [{json.dumps(name)}, Door.call({json.dumps(call)}, a)] }})()"}


def ids(folder):
    return f"vars.ids[{json.dumps(folder)}]"


def files(folder, n):
    return f"vars.files[{json.dumps(folder)}][{n}]"


def play(folder: str, n: int, to: float, reason: str) -> dict:
    """An episode opened, played to `to` seconds by the player's ticks, and closed."""
    js = (
        "(function(){ var s = Door.call('OpenPlayback', {file: %(f)s});"
        " if (s.error) return [%(name)s, s];"
        " var id = s.reply.session.session, r = null;"
        " for (var p = 0; p <= %(to)s; p += 5) { r = Door.call('Tick', {session: id, position: p, paused: false}); if (r.error) return [%(name)s, r] }"
        " return [%(name)s, Door.call('ClosePlayback', {session: id, position: %(to)s, reason: %(reason)s})] })()"
    ) % {"f": files(folder, n), "to": to, "reason": json.dumps(reason), "name": json.dumps(f"play {folder} {n + 1}")}
    return {"eval": js}


def fill(tag: str, lib: pathlib.Path) -> list:
    """Everything a person does in the version `tag` supports, through its own door."""
    v = version(tag)
    season = ", season: null" if v >= (2, 4, 0) else ""
    steps = [
        {"eval": f"Door.call('AddSource', {{path: {json.dumps(str(lib))}}})", "as": "added"},
        {"eval": "!vars.added.error", "expect": True},
        *settle(tag),
        {"eval": SETUP},
    ]
    for folder, anilist in MATCH.items():
        steps.append(op(f"match {folder}", "ApplyMatch", f"{{series: {ids(folder)}, target: {{Anilist: {{id: {anilist}, season: null}}}}}}"))
    steps += settle(tag, 400)
    steps.append({"eval": SETUP})
    track = "{kind: 'Embedded', language: 'eng', title: null}"
    steps += [
        op("watched Bebop 1", "MarkEpisode", f"{{series: {ids('Cowboy Bebop')}, episode: 1}}"),
        op("watched Bebop 2", "MarkEpisode", f"{{series: {ids('Cowboy Bebop')}, episode: 2}}"),
        op("progress Frieren", "SetProgress", f"{{series: {ids('Sousou no Frieren')}, progress: 2{season}}}"),
        op("score Bebop", "SetScore", f"{{series: {ids('Cowboy Bebop')}, score: 9}}"),
        op("score Frieren", "SetScore", f"{{series: {ids('Sousou no Frieren')}, score: 8.5}}"),
        op("hide Lantern", "SetHidden", f"{{series: {ids('Lantern Harbor')}, hidden: true}}"),
        op("tracks Mushishi", "SetTrackChoice", f"{{series: {ids(LONG)}, audio: {track}, subtitle: 'Off'}}"),
        op("preferences", "SetPreferences",
           "(function(){ var p = Door.call('GetPreferences', {}).reply.preferences; p.title_language = 'English';"
           " p.library_sort = 'MyScore'; p.library_direction = 'Desc'; p.library_show_watched = true; return {preferences: p} })()"),
        op("subtitle defaults", "SetSubtitleDefaults",
           "(function(){ var d = Door.call('GetSettings', {}).reply.settings.subtitle_defaults;"
           " d.subtitle_languages = ['dan', 'eng']; d.audio_languages = ['jpn']; d.scale = 1.25; return {defaults: d} })()"),
        op("auto skip", "SetAutoSkip", "{intro: true, outro: true}"),
        play(LONG, 0, 60, "Stopped"),
        play(LONG, 1, 120, "Ended"),
        play("Cowboy Bebop", 0, 15, "Ended"),
    ]
    if v >= (2, 2, 0):
        steps += [
            op("fix Bebop 3", "FixFiles",
               f"{{series: {ids('Cowboy Bebop')}, fixes: [{{file: {files('Cowboy Bebop', 2)}, reading: {{Episode: {{number: 5, season: null}}}}}}]}}"),
            op("endpoint", "AddCustomEndpoint", "{name: 'Example feed', url: 'https://feeds.example.com/search?q={query}', credentials: []}"),
        ]
    if v >= (2, 3, 1):
        steps += [
            op("not interested", "SetNotInterested", "{anilist_id: 5114, not_interested: true}"),
            op("plan", "PlanToWatch", "{anilist_id: 9253}"),
            op("episode count", "SetEpisodeCount", f"{{series: {ids('Lantern Harbor')}, count: 12}}"),
        ]
    if v >= (2, 4, 0):
        steps += [
            op("notes", "SetSeriesNotes", f"{{series: {ids('Sousou no Frieren')}, notes: {json.dumps(NOTE)}}}"),
            op("list status", "SetListStatus", f"{{series: {ids('Dungeon Meshi')}, status: 'Paused'}}"),
            op("schedule notes", "SetScheduleNotes",
               f"{{series: {ids('Sousou no Frieren')}, season: null, notes: [{{first: 4, last: 6, at: null, year: 2027, month: 3}}]}}"),
        ]
    if v >= (2, 5, 0):
        steps += [
            op("show status", "SetShowListStatus", "{anilist_id: 21, status: 'Planning'}"),
            op("show score", "SetShowScore", "{anilist_id: 9253, score: 7.5}"),
        ]
    return jumps(steps + settle(tag))


def refused(values) -> tuple:
    """The writes of a fill that answered with an error: (refused, needing a tracker account).
    The second kind is what the version keeps only on a tracker, and nobody is signed in."""
    no, account = [], []
    for v in values:
        if isinstance(v, list) and len(v) == 2 and isinstance(v[1], dict) and v[1].get("error"):
            e = v[1]["error"]
            if isinstance(e, dict) and e.get("kind") == "NotConnected":
                account.append(v[0])
            else:
                no.append(f"{v[0]}: {json.dumps(e)[:300]}")
    return no, account


READ = """(function(){
  var o = {};
  function c(n, a){ try { o[n] = Door.call(n, a || {}) } catch (e) { o[n] = {error: String(e)} } return o[n] }
  var ls = c('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: true});
  o.GetSeries = {};
  ((ls.reply || {}).series || []).forEach(function(s){ o.GetSeries[s.id] = Door.call('GetSeries', {series: s.id}) });
  c('ListSources'); c('GetPreferences'); c('GetSettings'); c('ListWatching'); c('GetTrackers');
  c('ListNotInterested'); c('ListPlanning'); c('ListRepoEndpoints');
  c('GetStats', {year: null, utc_offset: 0, month_starts: []});
  c('RecentEvents', {limit: 1000});
  return o;
})()"""


def read(tag: str, prefix: str) -> list:
    """Every read a person's data shows up in, then the library and a series page as pictures.
    `tag` is the version that reads, or "" for this build."""
    old = tag != ""
    steps = [*settle(tag or "v9", 120), {"eval": READ}, {"page": "library", "shot": f"{prefix}-library"}]
    if old and version(tag) < (2, 2, 0):
        return jumps(steps)
    steps += [
        {"eval": "(function(){ try { var id = Door.call('ListSeries', {tab: 'All', query: 'frieren', sort: 'Alpha',"
                 " direction: 'Asc', reveal_hidden: true}).reply.series[0].id; frame.item.go('series', {id: id}); return true }"
                 " catch (e) { return String(e) } })()"},
        {"wait": 3000} if old else {"until": "driver.item.pageReady('series')", "timeout": 30000},
        {"wait": 1000},
        {"shot": f"{prefix}-series"},
    ]
    return steps


def the_read(values) -> dict:
    for v in values:
        if isinstance(v, dict) and "ListSeries" in v:
            return v
    raise Failed("the read of everything gave nothing back")


# What a newer build may say differently of the same data, each with its reason.
LOOSE = {
    # Counted again at every read from what is there now
    "latest_activity_at", "refreshing",
}


def differences(old, new, path="", out=None, limit=200):
    """Every value of `old` that `new` does not have as it was. What `new` adds is fine."""
    out = [] if out is None else out
    if len(out) >= limit:
        return out
    if isinstance(old, dict):
        if not isinstance(new, dict):
            out.append(f"{path}: {short(old)} became {short(new)}")
            return out
        for k, v in old.items():
            if k in LOOSE:
                continue
            if k not in new:
                if v not in (None, [], {}, False, 0, ""):
                    out.append(f"{path}.{k}: {short(v)} is gone")
                continue
            differences(v, new[k], f"{path}.{k}", out, limit)
    elif isinstance(old, list):
        if not isinstance(new, list):
            out.append(f"{path}: {short(old)} became {short(new)}")
        elif len(old) != len(new):
            out.append(f"{path}: {len(old)} items became {len(new)}: {short(old)} -> {short(new)}")
        else:
            for i, (a, b) in enumerate(zip(old, new)):
                differences(a, b, f"{path}[{i}]", out, limit)
    elif isinstance(old, float) or isinstance(new, float):
        if not all(isinstance(x, (int, float)) for x in (old, new)) or abs(float(old) - float(new)) > 1e-6:
            out.append(f"{path}: {short(old)} became {short(new)}")
    elif old != new:
        out.append(f"{path}: {short(old)} became {short(new)}")
    return out


def short(v, n=160):
    s = json.dumps(v, ensure_ascii=False, default=str)
    return s if len(s) <= n else s[:n] + "..."


# Differences that are no person's data: facts a provider gave (fetched again, or filled in
# where the old version had none), the app's own bundled client ids, and a watched state the
# old version could not tell. Reported apart, never failed on.
PROVIDED = (
    re.compile(r"\.(episodes|absent)\[\d+\]\.(air_date|title)$"),
    re.compile(r"\.detail\.synopsis$"),
    re.compile(r"^GetTrackers\.reply\.state\.\w+\.(client_id|bundled_credentials)$"),
    # The downloads engine's state when an old event was logged: the row is kept as it was,
    # and this build's reading of it has no fields for the sidecar it no longer has
    re.compile(r"^RecentEvents\[seq \d+\]\.body\.DownloadsStatusChanged\.status\."),
    # A newer matcher tries the unmatched shows again and says so
    re.compile(r"^series\.(attempted_at|attempt_version)$"),
    re.compile(r"^settings\.value$"),
)
CACHES = {"anilist_media"}


def provided(line: str) -> bool:
    path, _, rest = line.partition(": ")
    if path == "settings.value" and not (rest.startswith("changed in 1 of") and "{'key': 'auto_match_version'}" in rest):
        return False
    if path.endswith(".watched_state") and rest.startswith('"Unknown" became'):
        return True
    if path.partition(".")[0] in CACHES or path.partition(":")[0] in CACHES:
        return True
    return any(p.search(path) for p in PROVIDED)


def verdict(out: pathlib.Path, found: list, rows: list) -> tuple:
    """Splits differences into the person's data and what providers gave, writes both down
    in `out`, and returns (person's, providers')."""
    theirs = [d for d in found + rows if provided(d)]
    ours = [d for d in rows + found if not provided(d)]
    (out / "provided.txt").write_text("\n".join(theirs) + "\n", encoding="utf-8")
    (out / "differences.txt").write_text("\n".join(ours) + "\n", encoding="utf-8")
    return ours, theirs


def compare_reads(old: dict, new: dict) -> tuple:
    """(differences, reads the old version did not have)."""
    found, missing = [], []
    for call, said in old.items():
        if call == "RecentEvents" and not (isinstance(said, dict) and said.get("error")):
            # The new build adds its own; every old one must still be there as it was
            theirs = {e.get("seq"): e for e in (new.get(call) or {}).get("reply", {}).get("events", [])}
            for e in said["reply"]["events"]:
                if e.get("seq") not in theirs:
                    found.append(f"RecentEvents: event {e.get('seq')} is gone: {short(e)}")
                else:
                    differences(e, theirs[e["seq"]], f"RecentEvents[seq {e['seq']}]", found)
            continue
        if call == "GetSeries":
            for sid, detail in said.items():
                if detail.get("error"):
                    found.append(f"GetSeries {sid}: the old version could not read it")
                elif sid not in new.get("GetSeries", {}):
                    found.append(f"series {sid} ({detail['reply']['detail']['card']['title']}) is gone")
                else:
                    differences(detail, new["GetSeries"][sid], f"GetSeries[{sid}]", found)
            continue
        if isinstance(said, dict) and said.get("error"):
            missing.append(call)
            continue
        differences(said, new.get(call), call, found)
    return found, missing


# ---- the database itself


def files_of(data: pathlib.Path, name: str) -> list:
    return [data / (name + end) for end in ("", "-wal", "-shm") if (data / (name + end)).exists()]


def digest(data: pathlib.Path, name="anibeam.db") -> str:
    h = hashlib.sha256()
    for f in files_of(data, name):
        if f.name.endswith("-shm"):
            continue  # the index of a WAL, which any reader may write
        h.update(f.name.encode())
        h.update(f.read_bytes())
    return h.hexdigest()


def snapshot(data: pathlib.Path, into: pathlib.Path, name="anibeam.db") -> pathlib.Path:
    """A copy of the database with its WAL folded in, read as SQLite reads it."""
    into.mkdir(parents=True, exist_ok=True)
    for f in files_of(data, name):
        shutil.copyfile(f, into / f.name)
    conn = sqlite3.connect(into / name)
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.execute("PRAGMA journal_mode=DELETE")
    conn.close()
    return into / name


def tables(conn, schema="main") -> list:
    return [r[0] for r in conn.execute(
        f"SELECT name FROM {schema}.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'"
        " AND sql NOT LIKE 'CREATE VIRTUAL%'")]


def columns(conn, schema, table) -> list:
    return [r[1] for r in conn.execute(f"PRAGMA {schema}.table_info({quote(table)})")]


def quote(name):
    return '"' + name.replace('"', '""') + '"'


def open_three(data: pathlib.Path):
    conn = sqlite3.connect(f"file:{(data / 'library.db').as_posix()}?mode=ro", uri=True)
    for name in ("stats", "settings"):
        conn.execute(f"ATTACH DATABASE ? AS {name}", (f"file:{(data / (name + '.db')).as_posix()}?mode=ro",))
    return conn


# What the new build's launch scan writes again by itself, and may only move forward
FRESH = {("sources", "scanned_at"), ("files", "seen_at")}


def forward(table, column, was, now) -> bool:
    """A change that keeps what was there: a scan time moved on, or JSON written again with
    its keys in another order."""
    if (table, column) in FRESH and all(isinstance(v, (int, float)) for v in (was, now)):
        return now >= was
    if isinstance(was, str) and isinstance(now, str) and was[:1] in "{[" and now[:1] in "{[":
        try:
            return json.loads(was) == json.loads(now)
        except ValueError:
            return False
    return False


def key_of(conn, schema, table) -> list:
    pk = sorted((r[5], r[1]) for r in conn.execute(f"PRAGMA {schema}.table_info({quote(table)})") if r[5])
    return [c for _, c in pk]


def compare_rows(old_db: pathlib.Path, data: pathlib.Path) -> tuple:
    """Every row of the old file, column by column, against the three new ones, matched by
    primary key (or rowid). Returns (problems, counts) where counts is {table: (old rows,
    rows found as they were)}."""
    old = sqlite3.connect(f"file:{old_db.as_posix()}?mode=ro", uri=True)
    new = open_three(data)
    where = {}
    for schema in ("main", "stats", "settings"):
        for t in tables(new, schema):
            where.setdefault(t, schema)
    problems, counts = [], {}
    for t in tables(old):
        cols = columns(old, "main", t)
        if t not in where:
            n = old.execute(f"SELECT count(*) FROM {quote(t)}").fetchone()[0]
            if n:
                problems.append(f"{t}: the table is gone with its {n} rows")
            continue
        theirs = set(columns(new, where[t], t))
        common = [c for c in cols if c in theirs]
        dropped = [c for c in cols if c not in theirs]
        if dropped:
            nonempty = [c for c in dropped
                        if old.execute(f"SELECT count(*) FROM {quote(t)} WHERE {quote(c)} IS NOT NULL").fetchone()[0]]
            if nonempty:
                problems.append(f"{t}: columns {nonempty} are gone")
        key = [c for c in key_of(old, "main", t) if c in theirs]
        if not key:
            # No key to match by: whole rows, as many of each as there were
            sel = ", ".join(quote(c) for c in common)
            have = collections.Counter(new.execute(f"SELECT {sel} FROM {where[t]}.{quote(t)}"))
            a = old.execute(f"SELECT {sel} FROM {quote(t)}").fetchall()
            lost = []
            for r in a:
                if have[r]:
                    have[r] -= 1
                else:
                    lost.append(r)
            counts[t] = (len(a), len(a) - len(lost))
            if lost:
                problems.append(f"{t}: {len(lost)} of {len(a)} rows are not there as they were, such as "
                                f"{short(dict(zip(common, map(str, lost[0]))), 400)}")
            continue
        sel = ", ".join(quote(c) for c in key + common)
        b = {r[:len(key)]: r[len(key):] for r in new.execute(f"SELECT {sel} FROM {where[t]}.{quote(t)}")}
        a = old.execute(f"SELECT {sel} FROM {quote(t)}").fetchall()
        gone, changed, same = [], {}, 0
        for r in a:
            k, vals = r[:len(key)], r[len(key):]
            if k not in b:
                gone.append(dict(zip(key + common, map(str, r))))
                continue
            moved = [(c, x, y) for c, x, y in zip(common, vals, b[k]) if x != y and not forward(t, c, x, y)]
            if not moved:
                same += 1
            for c, x, y in moved:
                changed.setdefault(c, []).append((dict(zip(key, k)), x, y))
        counts[t] = (len(a), same)
        if gone:
            problems.append(f"{t}: {len(gone)} of {len(a)} rows are gone, such as {short(gone[0], 400)}")
        for c, seen in changed.items():
            k, x, y = seen[0]
            problems.append(f"{t}.{c}: changed in {len(seen)} of {len(a)} rows, such as {k}: "
                            f"{short(x, 160)} -> {short(y, 160)}")
    return problems, counts
