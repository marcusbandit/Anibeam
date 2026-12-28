"""Backups: written with and without private data, restored on a clean machine and on another
system, with nothing lost."""

import json
import pathlib
import re
import threading

from kit import Blocked, Failed, call, check, expect, jobs_done, until
from kit import live
from kit.lib import anilist, build, drive, norm, prelude
from kit.live import keep
from suites.library import add, clean_log, open_series

FIXTURE = pathlib.Path(__file__).resolve().parent.parent / "fixtures" / "backup-linux.json"
# Where the fixture's library was, as the Linux machine that wrote it saw it
FIXTURE_HOME = "/media/alex/Anime"
SHOWS = ["Mushishi/Mushishi - 01.mkv", "Mushishi/Mushishi - 02.mkv", "Mushishi/Mushishi - 03.mkv",
         "Backup Show/Backup Show - 01.mkv", "Backup Show/Backup Show - 02.mkv", "Backup Show/Backup Show - 07.mkv",
         "Hidden Show/Hidden Show - 01.mkv", "Movies/Koe no Katachi (2016).mkv"]
# Invented secrets that must never be in a backup
SECRETS = {"fanart": "tbfanart0123456789abcdef", "client secret": "tbclientsecret9876543210"}

# What a person keeps of each show, read back field by field
STATE = (
    # Every series, those whose folder is not there too: Library health lists them, the tabs do not
    "vars.c('ListMetadata', {filter: 'All', query: '', reveal_hidden: true}).rows.map(function(r) { return r.series }).map(function(s) { var d = vars.detail(s.id); return {"
    " folder: s.path.split(/[\\\\/]/).pop(), kind: s.kind, film: !!s.film, hidden: s.hidden,"
    " anilist: s.match_info ? s.match_info.anilist_id : null, provider: s.match_info ? s.match_info.provider : null, confirmed: s.match_info ? s.match_info.confirmed : null,"
    " list: s.list_status, score: s.my_score, notes: d.notes || null, set: s.episodes_set === undefined ? null : s.episodes_set,"
    " watched: d.episodes.filter(function(e) { return e.watched }).map(function(e) { return e.number }).sort(),"
    " resume: d.episodes.filter(function(e) { return e.resume }).map(function(e) { return [e.number, Math.round(e.resume.position || e.resume.seconds || 0)] }),"
    " fixed: d.episodes.filter(function(e) { return e.fixed }).map(function(e) { return e.path.split(/[\\\\/]/).pop() + '=' + e.number }).concat("
    "  d.extras.filter(function(e) { return e.fixed }).map(function(e) { return e.path.split(/[\\\\/]/).pop() + '=' + e.kind })).sort()"
    "} }).sort(function(a, b) { return a.folder < b.folder ? -1 : 1 })"
)

_made = {}
_lock = threading.Lock()


def library_with_everything(bed):
    """A library with something of every kind a backup carries: a match, watched episodes, a
    list entry with a score and a note, a hidden show, a set episode count, a quick fix. Made
    once a job. Returns (folder, root, state)."""
    with _lock:
        if "error" in _made:
            kind, why = _made["error"]
            raise kind(why)
        if "root" in _made:
            return _made["lib"], _made["root"], _made["state"]
        try:
            return _make(bed)
        except Blocked as e:
            _made["error"] = (Blocked, str(e))
            raise
        except Failed as e:
            _made["error"] = (Failed, f"the library to back up could not be made: {e}"[:3000])
            raise


def _make(bed):
    if True:
        anilist(bed)
        home = bed.work.parent / "backup-made"
        lib = build(home / "Anime", SHOWS, bed.clip)
        root = home / "root"
        seven = json.dumps(str(lib / "Backup Show" / "Backup Show - 07.mkv"))
        ran = bed.app.drive([
            prelude(), *add(lib),
            {"eval": "vars.c('ApplyMatch', {series: vars.id('mushishi'), target: {Anilist: {id: 457, season: null}}}); true"},
            jobs_done(300),
            until("vars.find('mushishi').match_info && vars.find('mushishi').match_info.anilist_id === 457", 60),
            {"eval": "var m = vars.id('mushishi'); vars.watch(m, 1); vars.watch(m, 2);"
                     " vars.c('SetListStatus', {series: m, status: 'Watching'}); vars.c('SetScore', {series: m, score: 8.5});"
                     " var b = vars.id('backup show'); vars.c('SetEpisodeCount', {series: b, count: 12});"
                     " vars.watch(b, 1); vars.c('SetListStatus', {series: b, status: 'Paused'});"
                     " vars.c('SetHidden', {series: vars.id('hidden show'), hidden: true});"
                     " vars.watch(vars.id('koe no katachi'), 1); true"},
            jobs_done(),
            {"eval": f"vars.c('FixFiles', {{series: vars.id('backup show'), fixes: [{{file: vars.files()[{seven}].file, reading: {{Episode: {{number: 3, season: null}}}}}}]}}); true"},
            jobs_done(),
            until(f"vars.files()[{seven}].number === 3", 30),
            # Secrets of the kinds a person gives Anibeam, invented
            {"eval": f"vars.c('SetFanartKey', {{key: {json.dumps(SECRETS['fanart'])}}}); vars.c('SetTrackerCredentials', {{tracker: 'Anilist', client_id: 'tb-client-id', client_secret: {json.dumps(SECRETS['client secret'])}}}); true"},
            keep("state", STATE),
        ], out=bed.out / "made", root=root, name="made", timeout=900)
        state = live.Ran(ran.code, ran.log, ran.seconds, bed.out).kept["state"]
        _made.update(lib=lib, root=root, state=state)
        return lib, root, state


def written(bed, root, private: bool, name: str) -> dict:
    """Exports the library in `root` through Settings, Storage, and reads the file back."""
    path = bed.work / f"{name}.json"
    flag = "driver.item.findItem('data-private')"
    ran = drive(bed, [
        prelude(),
        {"page": "settings", "props": {"tab": "storage"}},
        until(f"{flag} !== null && driver.item.findItem('data-export') !== null", 20), {"wait": 500},
        {"eval": f"{flag}.checked"},
        *_flip_if(private),
        {"shot": f"{name}-settings"},
        {"click": "data-export"}, {"wait": 800}, {"shot": f"{name}-dialog"}, {"key": "Escape"}, {"wait": 400},
        # What the Save dialog's accept does, with the switch as the click left it
        {"eval": f"var t = driver.item.findItem('data-export'); while (t && t.includePrivate === undefined) t = t.parent;"
                 f" Door.call('Export', {{path: {json.dumps(str(path))}, private: t.includePrivate}}).error || t.includePrivate", "as": "said"},
        keep("private", "vars.said"),
        jobs_done(),
    ], root=root, name=name, timeout=300, check=False)
    # A drive that ran to its end and then lost the app on the way out is a crash to report,
    # after the rest of the check has been seen
    crash = None
    if ran.code != 0:
        if "DRIVE DONE" not in ran.log or ran.failure:
            raise Failed(f"{name}: {ran.failure or f'exit code {ran.code}'}\n{ran.log[-2000:]}")
        crash = f"{name}: Anibeam crashed on quit (exit code {ran.code}) after the Save dialog was opened and closed"
    clean_log(bed, ran)
    expect(ran.kept["private"] is private, f"{name}: the private switch said {ran.kept['private']} after its click, {private} wanted")
    expect(path.exists(), f"{name}: no file was written at {path}")
    return {"text": path.read_text("utf-8"), "doc": json.loads(path.read_text("utf-8")), "path": path, "crash": crash}


def _flip_if(private: bool) -> list:
    """Sets the private switch by a click: the setting behind it is put the other way first."""
    tab = "(function() { var t = driver.item.findItem('data-export'); while (t && t.includePrivate === undefined) t = t.parent; return t })()"
    return [
        {"eval": f"{tab}.includePrivate = {json.dumps(not private)}; true"},
        {"wait": 300},
        {"click": "data-private"},
        until(f"{tab}.includePrivate === {json.dumps(private)}", 5),
    ]


@check("backup.export", parts=["backup.export"], timeout=1200)
def backup_export(bed):
    """A backup is written with and without private data, and no secret is ever in it"""
    lib, root, state = library_with_everything(bed)
    work = bed.work / "root"
    from kit.lib import copy_root
    copy_root(root, work)
    plain = written(bed, work, False, "plain")
    full = written(bed, work, True, "private")
    (bed.out / "plain.json").write_text(plain["text"], encoding="utf-8")
    (bed.out / "private.json").write_text(full["text"], encoding="utf-8")
    problems = [w["crash"] for w in (plain, full) if w["crash"]]
    for which, got in (("without private data", plain), ("with private data", full)):
        for what, secret in SECRETS.items():
            if secret in got["text"]:
                problems.append(f"the backup {which} holds the {what}")
    p, f = plain["doc"], full["doc"]
    if p.get("private") is not False or p.get("history") or p.get("accounts"):
        problems.append(f"the backup without private data holds private=... {p.get('private')}, history {bool(p.get('history'))}, accounts {p.get('accounts')}")
    if f.get("private") is not True or not (f.get("history") or {}).get("views") and not (f.get("history") or {}).get("completed"):
        problems.append(f"the backup with private data has no history: {json.dumps(f.get('history'))[:400]}")
    folders = sorted(pathlib.PurePath(s["path"]).name for s in p.get("series", []))
    want = sorted({pathlib.PurePath(x).parts[0] if not x.startswith("Movies/") else pathlib.PurePath(x).name for x in SHOWS})
    if folders != want:
        problems.append(f"the backup lists {folders}, the library holds {want}")
    bed.note(f"plain {len(plain['text'])} bytes, private {len(full['text'])} bytes, {len(p.get('series', []))} series")
    # The Linux run leaves its private backup as the fixture other systems restore, its paths
    # moved to an invented home
    if bed.platform == "linux":
        fixture = full["text"].replace(json.dumps(str(lib))[1:-1], FIXTURE_HOME)
        (bed.out / "fixture.json").write_text(fixture, encoding="utf-8")
    expect(not problems, "\n".join(problems))


def _imported(bed, file: pathlib.Path, name: str, root=None, before=(), after=()):
    root = root or bed.root(f"root-{name}")
    ran = drive(bed, [
        prelude(), *before,
        {"eval": f"vars.imp = Door.call('Import', {{path: {json.dumps(str(file))}}}); vars.imp.error || true", "as": "said"},
        keep("said", "vars.said"),
        jobs_done(300),
        {"wait": 1500}, jobs_done(),
        *after,
        keep("state", STATE),
        keep("sources", "vars.sources()"),
        {"page": "library", "shot": f"{name}-library", "timeout": 30000},
        {"page": "settings", "props": {"tab": "storage"}, "shot": f"{name}-settings", "timeout": 30000},
    ], root=root, name=name, timeout=600)
    clean_log(bed, ran)
    expect(ran.kept["said"] is True, f"{name}: Import answered {ran.kept['said']}")
    return root, ran.kept


def _diff(a: list, b: list, skip=()) -> list:
    out = []
    bm = {s["folder"]: s for s in b}
    for s in a:
        t = bm.get(s["folder"])
        if t is None:
            out.append(f"{s['folder']} is gone")
            continue
        for k, v in s.items():
            if k in skip:
                continue
            if t.get(k) != v:
                out.append(f"{s['folder']}.{k}: {v!r} became {t.get(k)!r}")
    for f in bm:
        if f not in {s["folder"] for s in a}:
            out.append(f"{f} came from nowhere")
    return out


def _docs_differ(a: dict, b: dict) -> list:
    """Field by field, what a second export says differently from the first."""
    out = []

    def walk(x, y, at):
        if isinstance(x, dict) and isinstance(y, dict):
            for k in sorted(set(x) | set(y)):
                if at == "" and k in ("exportedAt", "exportedBy"):
                    continue
                if k == "id" and at.startswith("series["):
                    continue
                walk(x.get(k), y.get(k), f"{at}.{k}" if at else k)
        elif isinstance(x, list) and isinstance(y, list):
            key = lambda v: json.dumps(v, sort_keys=True)
            xs, ys = sorted(x, key=key), sorted(y, key=key)
            if len(xs) != len(ys):
                out.append(f"{at}: {len(xs)} entries became {len(ys)}")
            for i, (p, q) in enumerate(zip(xs, ys)):
                walk(p, q, f"{at}[{i}]")
        elif x != y:
            out.append(f"{at}: {json.dumps(x)[:120]} became {json.dumps(y)[:120]}")
    walk(a, b, "")
    return out


@check("backup.import", parts=["backup.import"], timeout=1500)
def backup_import(bed):
    """A backup restores on a clean machine with every match, mark, list entry, note, fix and setting it holds"""
    lib, root, state = library_with_everything(bed)
    from kit.lib import copy_root
    first = written(bed, copy_root(root, bed.work / "root-a"), True, "first")
    (bed.out / "first.json").write_text(first["text"], encoding="utf-8")
    clean, kept = _imported(bed, first["path"], "clean")
    problems = [w["crash"] for w in (first,) if w["crash"]]
    # An import marks the matches it brings as confirmed, by design (automatch.rs)
    problems += [f"right after the restore: {d}" for d in _diff(state, kept["state"], skip=("confirmed",))]
    # Opened again: the launch scan attaches the restored folders' files
    reopened = drive(bed, [prelude(), {"wait": 1500}, jobs_done(300), keep("state", STATE),
                           {"page": "library", "shot": "clean-reopened", "timeout": 30000}],
                     root=clean, name="reopened", timeout=600).kept["state"]
    problems += [f"after a restart: {d}" for d in _diff(state, reopened, skip=("confirmed",))]
    again = written(bed, clean, True, "again")
    if again["crash"]:
        problems.append(again["crash"])
    (bed.out / "again.json").write_text(again["text"], encoding="utf-8")
    problems += [f"export after import: {d}" for d in _docs_differ(first["doc"], again["doc"])]
    # The same file twice changes nothing
    _, twice = _imported(bed, first["path"], "twice", root=clean)
    problems += [f"a second import of the same file: {d}" for d in _diff(reopened, twice["state"])]
    bed.note(f"{len(state)} shows restored")
    (bed.out / "states.json").write_text(json.dumps({"made": state, "restored": kept["state"], "reopened": reopened}, indent=1, ensure_ascii=False), encoding="utf-8")
    expect(not problems, f"{len(problems)} things differ after a restore:\n" + "\n".join(problems[:40]))


@check("backup.import.other", parts=["backup.import"], timeout=1200)
def backup_other(bed):
    """A backup written on Linux restores on this system with nothing lost, and its shows come back when the library is found at its new place"""
    if not FIXTURE.exists():
        raise Blocked(f"no fixture at {FIXTURE}; the Linux run of backup.export writes one")
    doc = json.loads(FIXTURE.read_text("utf-8"))
    _, kept = _imported(bed, FIXTURE, "other")
    restored = {s["folder"]: s for s in kept["state"]}
    problems = []
    for s in doc["series"]:
        name = pathlib.PurePosixPath(s["path"]).name
        r = restored.get(name)
        if r is None:
            problems.append(f"{name} is not in the library after the restore")
            continue
        m = (s.get("match") or {})
        if m.get("anilistId") and r["anilist"] != m.get("anilistId"):
            problems.append(f"{name}: matched to {r['anilist']} after the restore, the file says {m.get('anilistId')}")
        if s.get("hidden") != r["hidden"]:
            problems.append(f"{name}: hidden {r['hidden']}, the file says {s.get('hidden')}")
    # Field by field: what this system writes back is what it read
    back = written(bed, bed.root("root-other"), True, "other-again")
    if back["crash"]:
        problems.append(back["crash"])
    (bed.out / "other-again.json").write_text(back["text"], encoding="utf-8")
    problems += [f"export after import: {d}" for d in _docs_differ(doc, back["doc"])]
    expect(not problems, "\n".join(problems[:40]))

    # The library found at its new place on this system: the restored shows take it
    lib = build(bed.work / "Anime", SHOWS, bed.clip)
    found = drive(bed, [prelude(), *add(lib), jobs_done(300), keep("state", STATE),
                       {"page": "library", "shot": "other-found", "timeout": 30000}],
                      root=bed.root("root-other"), name="other-found", timeout=600)
    now = found.kept["state"]
    (bed.out / "found.json").write_text(json.dumps(now, indent=1, ensure_ascii=False), encoding="utf-8")
    twice = sorted({s["folder"] for s in now if [t["folder"] for t in now].count(s["folder"]) > 1})
    mush = [s for s in now if s["folder"] == "Mushishi" and s["watched"]]

    # What the core offers for it, which the desktop has no control for: the restored source
    # moved to where the files are now
    _, moved = _imported(bed, FIXTURE, "moved", after=[
        {"eval": f"vars.c('MoveSource', {{source: vars.sources()[0].id, path: {json.dumps(str(lib))}}}); true"},
        jobs_done(300), {"wait": 1500}, jobs_done(),
    ])
    (bed.out / "moved.json").write_text(json.dumps(moved["state"], indent=1, ensure_ascii=False), encoding="utf-8")
    moved_mush = [s for s in moved["state"] if s["folder"] == "Mushishi" and s["watched"]]
    bed.note(f"after MoveSource: Mushishi watched {[s['watched'] for s in moved['state'] if s['folder'] == 'Mushishi']}")
    expect(not twice and mush, f"with the library added at its new place (the desktop's only way), shows twice: {twice};"
                               f" Mushishi with its watched episodes: {mush}. Moved by the core's MoveSource instead:"
                               f" Mushishi with its watched episodes: {moved_mush}")
