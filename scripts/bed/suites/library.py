"""The library: folders scanned into shows, names read right, a watcher that notices, drives that
come and go, links, and deleting that takes exactly what was picked."""

import json
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import threading
import time
import unicodedata

from kit import Blocked, Failed, call, check, expect, jobs_done, until
from kit import files as fs
from kit import live
from kit.lib import Drive, build, drive, norm, prelude, tagged
from kit.live import hook, keep

ALPHA = {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc", "reveal_hidden": True}


def add(folder, timeout=300):
    """Adds the folder as a source and waits until the scan is done."""
    return [
        call("AddSource", {"path": str(folder)}, "added"),
        {"eval": "vars.added.error === undefined || vars.added.error === null", "expect": True},
        jobs_done(timeout),
        *summary_closed(),
    ]


def summary_closed():
    """The Folder added summary opens a few seconds after a first scan settles, over whatever
    is on screen; a person reads it and closes it before going on."""
    up = "(frame.scanSummaryPanel && frame.scanSummaryPanel.visible)"
    return [
        {"eval": "vars.t0 = Date.now(); true"},
        until(f"{up} || Date.now() - vars.t0 > 12000", 20),
        {"eval": f"if ({up}) frame.scanSummaryPanel.close(); true"},
        until(f"!{up}", 5),
    ]


def open_series(words):
    return [
        {"eval": f"frame.item.go('series', {{id: vars.id({json.dumps(words)})}}); true"},
        until("driver.item.pageReady('series') && driver.item.findItem('series-page') !== null", 30),
        {"wait": 800},
    ]


def by_path(found: dict) -> dict:
    return {norm(k): v for k, v in found.items()}


def clean_log(bed, ran):
    for line in ran.small:
        bed.note(line)
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


# ---- names ------------------------------------------------------------------------------------

def ep(number, season=None):
    return ("ep", season, number)


FILM = ("film",)
SPECIAL = ("special",)

# What a person would call each file. Season None is a show with no seasons, or its first.
NAMES = {
    "Mushishi/[Group] Mushishi - 01 [1080p][ABCD1234].mkv": ep(1),
    "Mushishi/Mushishi - 02v2 (BD 1080p HEVC x265).mkv": ep(2),
    "Mushishi/Mushishi - 03 - The Green Seat.mkv": ep(3),
    "Mushishi/Mushishi.E04.1080p.WEB.h264-GRP264.mkv": ep(4),
    "Mushishi/Mushishi - 05.5.mkv": ep(5.5),
    "Mushishi/Mushishi - OVA 1.mkv": ("extra", "Sp"),
    "Mushishi/Mushishi NCOP1.mkv": ("extra", "Op"),
    "Mushishi/Mushishi NCED1.mkv": ("extra", "Ed"),
    "One Piece/One Piece - 1071 [1080p].mkv": ep(1071),
    "One Piece/One Piece - 1072 [1080p].mkv": ep(1072),
    "Kimetsu no Yaiba/Season 1/Kimetsu no Yaiba - S01E01.mkv": ep(1, 1),
    "Kimetsu no Yaiba/Season 1/Kimetsu no Yaiba - S01E02.mkv": ep(2, 1),
    "Kimetsu no Yaiba/Season 2/Kimetsu no Yaiba - S02E01.mkv": ep(1, 2),
    "Kimetsu no Yaiba/Specials/Kimetsu no Yaiba - S00E01.mkv": SPECIAL,
    "Cowboy Bebop/Cowboy.Bebop.S01E05.1080p.BluRay.x264-GRP.mkv": ep(5, 1),
    "Cowboy Bebop/Cowboy Bebop - 1x06 - Sympathy.mkv": ep(6, 1),
    "Movies/Kimi no Na wa. (2016) [BD 1080p].mkv": FILM,
    "Koe no Katachi (2016).mkv": FILM,
    "葬送のフリーレン/葬送のフリーレン 第01話.mkv": ep(1),
    "葬送のフリーレン/葬送のフリーレン 第02話.mkv": ep(2),
    unicodedata.normalize("NFD", "Café Ünïcode ✨/Café Ünïcode ✨ - 01.mkv"): ep(1),
    "3x3 Eyes/3x3 Eyes - 01.mkv": ep(1),
    "86 Eighty-Six/86 Eighty-Six - 02.mkv": ep(2),
    "Dungeon Meshi/Dungeon Meshi - 01 [1080p].mkv": ep(1),
}
SIDECARS = {
    "Dungeon Meshi/Dungeon Meshi - 01 [1080p].en.srt": "Dungeon Meshi/Dungeon Meshi - 01 [1080p].mkv",
    "Dungeon Meshi/Dungeon Meshi - 01 [1080p].ass": "Dungeon Meshi/Dungeon Meshi - 01 [1080p].mkv",
}
# Top folders that each hold a show of their own
SHOWS = ["Mushishi", "One Piece", "Kimetsu no Yaiba", "Cowboy Bebop", "葬送のフリーレン", "Café Ünïcode ✨", "3x3 Eyes",
         "86 Eighty-Six", "Dungeon Meshi"]


def reads_as(found: dict, want) -> tuple[bool, str]:
    if found is None:
        return False, "not in the library"
    if found.get("unread"):
        return False, f"unread, under {found['series']}"
    if want == FILM:
        return bool(found.get("film")) or found.get("kind") == "Movie", f"{found.get('kind')} film={found.get('film')}"
    if want == SPECIAL:
        ok = found.get("extra") == "Sp" or (found.get("extra") is None and found.get("season") == 0)
        return ok, f"extra={found.get('extra')} season={found.get('season')} number={found.get('number')}"
    if want[0] == "extra":
        return found.get("extra") == want[1], f"extra={found.get('extra')} number={found.get('number')}"
    _, season, number = want
    seen = (found.get("season"), found.get("number"))
    ok = found.get("extra") is None and found.get("number") == number and (
        found.get("season") == season or (season in (None, 1) and found.get("season") in (None, 1)))
    return ok, f"season {seen[0]} number {seen[1]} extra={found.get('extra')}"


@check("library.names", parts=["library.scan", "library.names"], timeout=900)
def names(bed):
    """File names of every common shape are read as the episode, special or film they are"""
    lib = build(bed.work / "names", [*NAMES, *SIDECARS], bed.clip)
    ran = drive(bed, [
        prelude(), *add(lib),
        keep("files", "vars.files()"),
        keep("cards", "vars.all().map(function(s) { return {title: s.title, path: s.path, kind: s.kind, film: s.film, on_disk: s.episodes_on_disk, extras: s.extras_on_disk} })"),
        {"page": "library", "shot": "names-library", "timeout": 30000},
        *open_series("mushishi"), {"shot": "names-mushishi"},
        *open_series("kimetsu"), {"shot": "names-kimetsu"},
    ], root=bed.root(), name="names", timeout=600)
    found, cards = by_path(ran.kept["files"]), ran.kept["cards"]
    (bed.out / "files.json").write_text(json.dumps(ran.kept, indent=1, ensure_ascii=False), encoding="utf-8")
    wrong = []
    for rel, want in NAMES.items():
        ok, seen = reads_as(found.get(norm(lib / rel)), want)
        if not ok:
            wrong.append(f"{rel}: wanted {want}, reads {seen}")
    for rel, video in SIDECARS.items():
        got = found.get(norm(lib / video)) or {}
        if norm(lib / rel) not in {norm(p) for p in got.get("sidecars", [])}:
            wrong.append(f"{rel} is not a subtitle of {video}: {got.get('sidecars')}")
    # Every folder a show of its own. By folder, not title: a match may retitle it
    for folder in SHOWS:
        top = norm(lib / folder)
        holding = [c for c in cards if norm(c["path"]) == top or norm(c["path"]).startswith(top + os.sep)]
        if not holding:
            wrong.append(f"no show holds the folder {folder!r}: {[c['path'] for c in cards]}")
    films = [c for c in cards if c["film"] or c["kind"] == "Movie"]
    bed.note(f"{len(cards)} shows and films from {len(NAMES)} videos; {len(films)} films")
    expect(len(films) == 2, f"2 films in the folder, the library holds {len(films)}: {[c['title'] for c in films]}")
    clean_log(bed, ran)
    expect(not wrong, f"{len(wrong)} of {len(NAMES)} files read wrong:\n" + "\n".join(wrong))


# ---- links, odd names and long paths ----------------------------------------------------------

def _link(target: pathlib.Path, at: pathlib.Path):
    at.parent.mkdir(parents=True, exist_ok=True)
    if platform.system() == "Windows":
        import subprocess
        done = subprocess.run(["cmd", "/c", "mklink", "/J", str(at), str(target)], capture_output=True, text=True)
        if done.returncode:
            raise Blocked(f"mklink /J failed: {done.stdout}{done.stderr}")
    else:
        os.symlink(target, at, target_is_directory=True)


# Folders with odd names, and words their show's title must hold
ODD = {"Kaguya-sama 'Love' & War #1 %20 (2019)": "kaguya-sama", "Re：Zero − Starting Life": "starting life",
       "Ｆｕｌｌｗｉｄｔｈ Ｓｈｏｗ": "fullwidth", "Shōjo Kageki Revue☆Starlight": "revue",
       "Bracket Test [Group] {Braces} ~Tilde~": "bracket test"}


@check("library.links", parts=["library.links"], timeout=900)
def links(bed):
    """Folders reached through links, a link loop, odd names and very long paths are taken in"""
    outside = bed.work / "elsewhere"
    lib = bed.work / "links-library"
    real_source = bed.work / "real-source"
    build(outside, ["Linked Show/Linked Show - 01.mkv", "Linked Show/Linked Show - 02.mkv"], bed.clip)
    _link(outside / "Linked Show", lib / "Linked Show")
    # A link back up the tree, as media shares often have: walked once, never forever
    _link(lib, lib / "Loop Show" / "back up")
    build(lib, ["Loop Show/Loop Show - 01.mkv"], bed.clip)
    for name in ODD:
        build(lib, [f"{name}/{name} - 01.mkv", f"{name}/{name} - 02.mkv"], bed.clip)
    # A path past Windows' old 260-character limit
    deep = "Long Show/" + "/".join(["A Very Long Folder Name For Testing"] * 5)
    long_file = f"{deep}/Long Show - 01 - {'An Episode Title That Goes On ' * 4}.mkv"
    # Windows makes a path that long only with its \\?\ prefix, as other programs do
    made = pathlib.Path("\\\\?\\" + str(lib.resolve())) if platform.system() == "Windows" else lib
    build(made, [long_file], bed.clip)
    bed.note(f"the long path is {len(str(lib / long_file))} characters")
    # The source itself reached through a link
    build(real_source, ["Through Source/Through Source - 01.mkv"], bed.clip)
    linked_source = bed.work / "linked-source"
    _link(real_source, linked_source)

    ran = drive(bed, [
        prelude(), *add(lib), *add(linked_source),
        keep("files", "vars.files()"),
        keep("cards", "vars.all().map(function(s) { return {title: s.title, path: s.path, on_disk: s.episodes_on_disk} })"),
        {"page": "library", "shot": "links-library", "timeout": 30000},
    ], root=bed.root(), name="links", timeout=600)
    cards = ran.kept["cards"]
    found = by_path(ran.kept["files"])
    (bed.out / "files.json").write_text(json.dumps(ran.kept, indent=1, ensure_ascii=False), encoding="utf-8")
    wrong = []

    # By folder: a made-up folder name may be matched to some real show and take its title
    def held(words, count):
        hits = [c for c in cards if words.lower() in unicodedata.normalize("NFKC", pathlib.PurePath(c["path"]).name).lower()]
        if len(hits) != 1:
            wrong.append(f"{len(hits)} shows titled like {words!r} (one wanted): {[c['title'] for c in hits]}")
        elif hits[0]["on_disk"] != count:
            wrong.append(f"{hits[0]['title']} has {hits[0]['on_disk']} episodes on disk, {count} wanted")

    held("Linked Show", 2)
    held("Loop Show", 1)
    held("Long Show", 1)
    held("Through Source", 1)
    for words in ODD.values():
        held(words, 2)
    for rel in (long_file,):
        if norm(lib / rel) not in found:
            wrong.append(f"the long path is not in the library: {rel}")
    total = sum(c["on_disk"] for c in cards)
    bed.note(f"{len(cards)} shows, {total} episodes")
    expect(total == 2 + 1 + 1 + 1 + 2 * len(ODD), f"{total} episodes on disk, {5 + 2 * len(ODD)} wanted: the loop or a link was walked twice or not at all")
    clean_log(bed, ran)
    expect(not wrong, "\n".join(wrong))


# ---- the watcher ------------------------------------------------------------------------------

@check("library.watch", parts=["library.watch"], timeout=1200)
def watch(bed):
    """Files added, renamed, moved, removed, half copied and subtitles put beside are noticed without a scan"""
    lib = build(bed.work / "watch", ["Watch Show/Watch Show - 01.mkv", "Watch Show/Watch Show - 02.mkv",
                                     "Other Show/Other Show - 01.mkv"], bed.clip)
    show, other = lib / "Watch Show", lib / "Other Show"
    big = bed.clip(bed.work / "big.mkv", seconds=60, size="1280x720")
    whole = big.stat().st_size
    writer = {}

    def slow_copy(to: pathlib.Path, seconds=6.0):
        """Writes the file in pieces over some seconds, as a copy from a slow drive does."""
        data = big.read_bytes()
        step = max(1, len(data) // 12)
        with open(to, "wb") as f:
            for i in range(0, len(data), step):
                f.write(data[i:i + step])
                f.flush()
                time.sleep(seconds / 12)

    def half_copy():
        t = threading.Thread(target=slow_copy, args=(show / "Watch Show - 04.mkv",), daemon=True)
        t.start()
        writer["t"] = t

    sizes = ("(function(){ var d = vars.detail(vars.id('watch show')); var e = d.episodes.filter(function(x) { return x.number === 4 })[0];"
             " if (e) { vars.sizes = vars.sizes || []; vars.sizes.push(e.size) } return e ? e.size : 0 })()")
    on = "vars.detail(vars.id('watch show')).episodes"
    steps = [
        prelude(), *add(lib),
        until("vars.find('watch show') && vars.find('watch show').episodes_on_disk === 2", 30),
        {"eval": "vars.watch(vars.id('watch show'), 1); true"},
        until(f"{on}.filter(function(e) {{ return e.number === 1 && e.watched }}).length === 1", 30),
        {"page": "library", "shot": "watch-0-start", "timeout": 30000},

        *hook("add"),
        until(f"{on}.some(function(e) {{ return e.number === 3 }})", 60),
        keep("added", "Date.now()"),

        *hook("rename"),
        until(f"{on}.some(function(e) {{ return e.path.indexOf('[Group]') >= 0 && e.number === 1 }}) && !{on}.some(function(e) {{ return e.path.indexOf('[Group]') < 0 && e.number === 1 }})", 60),
        keep("renamed watched", f"{on}.filter(function(e) {{ return e.number === 1 }})[0].watched"),

        *hook("move"),
        until(f"vars.find('other show').episodes_on_disk === 2 && !{on}.some(function(e) {{ return e.number === 2 }})", 60),

        *hook("remove"),
        until(f"!{on}.some(function(e) {{ return e.number === 3 }})", 60),

        *hook("subtitle"),
        until(f"{on}.filter(function(e) {{ return e.number === 1 }})[0].sidecars.length === 1", 60),

        *hook("folder"),
        until("vars.find('new show') !== null && vars.find('new show').episodes_on_disk === 2", 60),

        *hook("partial"),
        until(f"{sizes} === {whole}", 90),
        {"wait": 3000},
        keep("sizes", "vars.sizes"),
        keep("final 4", f"{on}.filter(function(e) {{ return e.number === 4 }}).map(function(e) {{ return e.size }})"),

        *hook("download"),
        until(f"{on}.some(function(e) {{ return e.number === 5 }})", 60),
        {"wait": 2000},
        keep("fives", f"{on}.filter(function(e) {{ return e.number === 5 }}).map(function(e) {{ return e.path }})"),
        keep("state", "vars.state()"),
        keep("files", "vars.files()"),
        *open_series("watch show"), {"shot": "watch-1-end"},
    ]
    hooks = {
        "add": lambda: bed.clip(show / "Watch Show - 03.mkv"),
        "rename": lambda: (show / "Watch Show - 01.mkv").rename(show / "[Group] Watch Show - 01 [1080p].mkv"),
        "move": lambda: shutil.move(str(show / "Watch Show - 02.mkv"), str(other / "Other Show - 02.mkv")),
        "remove": lambda: (show / "Watch Show - 03.mkv").unlink(),
        "subtitle": lambda: (show / "[Group] Watch Show - 01 [1080p].en.srt").write_text("1\n00:00:01,000 --> 00:00:02,000\nhi\n", encoding="utf-8"),
        "folder": lambda: shutil.copytree(build(bed.work / "staging", ["New Show/New Show - 01.mkv", "New Show/New Show - 02.mkv"], bed.clip) / "New Show", lib / "New Show"),
        "partial": half_copy,
        "download": lambda: (bed.clip(show / "Watch Show - 05.mkv.part"), time.sleep(1.5),
                             (show / "Watch Show - 05.mkv.part").rename(show / "Watch Show - 05.mkv")),
    }
    ran = live.drive(bed, steps, root=bed.root(), name="watch", hooks=hooks, timeout=900)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    sizes_seen = sorted(set(k.get("sizes") or []))
    bed.note(f"sizes the library listed for the half copied file: {sizes_seen}, whole {whole}")
    expect(k["renamed watched"] is True, "episode 1 lost its watched mark when its file was renamed")
    expect(k["final 4"] == [whole], f"the half copied episode is listed as {k['final 4']}, the whole file is {whole} bytes")
    expect(len(k["fives"]) == 1 and k["fives"][0].endswith("Watch Show - 05.mkv"),
           f"the downloaded episode is listed as {k['fives']}, one file ending in .mkv wanted")
    expect(not any(p.endswith(".part") for p in k["files"]), "a .part file is in the library")
    clean_log(bed, ran)

    # And all of it is still so after a restart
    again = drive(bed, [prelude(), {"wait": 2000}, jobs_done(), keep("state", "vars.state()")], root=bed.root(), name="restart")
    expect(again.kept["state"] == k["state"], f"a restart changed the library:\nbefore {k['state']}\nafter  {again.kept['state']}")


# ---- a drive that goes away -------------------------------------------------------------------

def _away_shows(where: pathlib.Path, clip):
    build(where, ["Mushishi/Mushishi - 01.mkv", "Mushishi/Mushishi - 02.mkv",
                  "Away Show/Away Show - 01.mkv", "Away Show/Away Show - 02.mkv", "Away Show/Away Show - 03.mkv"], clip)


@check("library.away", parts=["library.away"], timeout=1500)
def away(bed):
    """A drive pulled and plugged back in, live and while Anibeam is closed, keeps its shows, matches and history"""
    from kit.lib import anilist
    anilist(bed)
    drive = Drive(bed.work)
    try:
        _away(bed, drive)
    finally:
        drive.close()


def noticed(name: str, cond: str) -> list:
    """Waits up to 90 s for the library to notice by itself, keeps whether it did, and if not
    asks for a Rescan, which must see it, so the rest of the check still runs."""
    return [
        {"eval": "vars.t0 = Date.now(); true"},
        until(f"({cond}) || Date.now() - vars.t0 > 90000", 100),
        keep(f"noticed {name}", f"({cond}) === true"),
        {"eval": f"if (!({cond})) vars.c('Scan', {{source: null}}); true"},
        until(cond, 90),
    ]


def _away(bed, drive):
    src = drive.where
    _away_shows(src, bed.clip)
    root = bed.root()
    available = "vars.sources()[0].available"
    snap = "vars.state()"
    renamed = src.with_name("Anime moved")
    steps = [
        prelude(), *add(src),
        {"eval": "vars.matched = vars.c('ApplyMatch', {series: vars.id('mushishi'), target: {Anilist: {id: 457, season: null}}}); true"},
        jobs_done(300),
        until("vars.find('mushishi').match_info && vars.find('mushishi').match_info.anilist_id === 457 && !!vars.find('mushishi').poster", 120),
        {"eval": "vars.watch(vars.id('mushishi'), 1); vars.watch(vars.id('away show'), 2); true"},
        until("vars.detail(vars.id('away show')).episodes.filter(function(e) { return e.watched }).length > 0", 30),
        keep("before", snap),
        {"page": "library", "shot": "away-0-plugged", "timeout": 30000},

        *hook("pull"),
        *noticed("pull", f"{available} === false"),
        jobs_done(),
        keep("pulled", snap),
        {"page": "library", "shot": "away-1-pulled", "timeout": 30000},
        *open_series("mushishi"), {"shot": "away-2-pulled-series"},

        *hook("plug"),
        *noticed("plug", f"{available} === true && vars.find('away show').episodes_on_disk === 3 && vars.find('mushishi').episodes_on_disk === 2"),
        jobs_done(),
        keep("plugged", snap),
        {"page": "library", "shot": "away-3-back", "timeout": 30000},

        *hook("rename"),
        *noticed("rename", f"{available} === false"),
        jobs_done(),
        keep("renamed", snap),
        *hook("unrename"),
        *noticed("unrename", f"{available} === true && vars.find('away show').episodes_on_disk === 3"),
        jobs_done(),
        keep("unrenamed", snap),
    ]
    hooks = {"pull": drive.pull, "plug": drive.plug, "rename": lambda: src.rename(renamed),
             "unrename": lambda: renamed.rename(src)}
    ran = live.drive(bed, steps, root=root, name="away-live", hooks=hooks, timeout=900)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    before = k["before"]
    expect(len(before) == 2 and any(s["anilist"] == 457 for s in before), f"the start is wrong: {before}")

    def same_but_disk(a, b):
        keys = ("title", "path", "anilist", "confirmed", "watched", "hidden", "list", "score")
        return [{x: s[x] for x in keys} for s in a] == [{x: s[x] for x in keys} for s in b]

    problems = [f"the {n} was not noticed in 90 s; a Rescan saw it" for n in ("pull", "plug", "rename", "unrename")
                if not k[f"noticed {n}"]]
    for name in ("pulled", "renamed"):
        if not same_but_disk(before, k[name]):
            problems.append(f"with the drive {name}, the library changed:\nbefore {before}\nthen   {k[name]}")
    for name in ("plugged", "unrenamed"):
        if k[name] != before:
            problems.append(f"after it came back ({name}) the library is not as before:\nbefore {before}\nafter  {k[name]}")
    bed.note("pulled: " + "; ".join(f"{s['title']} missing={s['missing']} on disk {s['on_disk']}" for s in k["pulled"]))

    # Closed while the drive is away, opened, the drive comes back
    drive.pull()
    steps = [
        prelude(), {"wait": 1500}, jobs_done(),
        until(f"{available} === false", 60),
        keep("cold", snap),
        {"page": "library", "shot": "away-4-opened-without", "timeout": 30000},
        *hook("plug"),
        *noticed("cold plug", f"{available} === true && vars.find('away show').episodes_on_disk === 3"),
        jobs_done(),
        keep("cold back", snap),
    ]
    cold = live.drive(bed, steps, root=root, name="away-cold", hooks={"plug": drive.plug}, timeout=600)
    clean_log(bed, cold)
    if not cold.kept["noticed cold plug"]:
        problems.append("plugged in after an opening without it, the drive was not noticed in 90 s; a Rescan saw it")
    if not same_but_disk(before, cold.kept["cold"]):
        problems.append(f"opened with the drive away, the library changed:\nbefore {before}\nthen   {cold.kept['cold']}")
    if cold.kept["cold back"] != before:
        problems.append(f"plugged in after an opening without it, the library is not as before:\nbefore {before}\nafter  {cold.kept['cold back']}")
    expect(not problems, "\n\n".join(problems))


# ---- deleting ---------------------------------------------------------------------------------

DELETE_LIBRARY = [
    "Alpha Show/Alpha Show - 01.mkv", "Alpha Show/Alpha Show - 01.en.srt", "Alpha Show/Alpha Show - 01.ass",
    "Alpha Show/Alpha Show - 01 [Alt].mkv", "Alpha Show/Alpha Show - 02.mkv", "Alpha Show/Alpha Show - 02.srt",
    "Alpha Show/Alpha Show - 10.mkv", "Alpha Show/Alpha Show - 010.en.srt", "Alpha Show/notes.txt", "Alpha Show/cover.jpg",
    "Twin One/Episode 01.mkv", "Twin One/Episode 01.srt", "Twin Two/Episode 01.mkv", "Twin Two/Episode 01.srt",
    "Beta Show/Beta Show - 01.mkv", "Beta Show/Beta Show - 01.en.srt", "Beta Show/Beta Show - 02.mkv",
    "Beta Show/Beta Show - 03.mkv", "Beta Show/folder.jpg",
    "Gamma Show/Gamma Show - 01.mkv", "Gamma Show/Gamma Show - 02.mkv",
]


SP = "driver.item.findItem('series-page')"
# Move to the trash took: the call is running, done, or refused with a reason on the page
CONFIRMED = f"({SP}.deleteToken >= 0 || !{SP}.deleting || {SP}.deleteError !== '')"


@check("library.delete", parts=["library.delete"], timeout=1500)
def delete(bed):
    """Deleting puts exactly the picked files and their subtitles in the trash, and nothing else"""
    # Resolved, as the library keeps it: /private/tmp on macOS, long names on Windows
    (bed.work / "del").mkdir(parents=True, exist_ok=True)
    top = (bed.work / "del").resolve()
    lib = top / "library"
    outside = top / "outside"
    build(lib, DELETE_LIBRARY, bed.clip)
    # Each video a clip of its own, so two files never share a hash and the trash can be read
    for i, rel in enumerate(r for r in DELETE_LIBRARY if r.endswith(".mkv")):
        bed.clip(lib / rel, tone=300 + 10 * i)
    build(outside, ["Linked Show/Linked Show - 01.mkv", "Linked Show/Linked Show - 02.mkv", "single.mkv"], bed.clip)
    bed.clip(outside / "Linked Show/Linked Show - 01.mkv", tone=900)
    bed.clip(outside / "single.mkv", tone=910)
    links_made = []
    try:
        _link(outside / "Linked Show", lib / "Linked Show")
        links_made.append("folder")
        os.symlink(outside / "single.mkv", lib / "Alpha Show" / "Alpha Show - 03.mkv")
        links_made.append("file")
    except (OSError, Blocked) as e:
        bed.note(f"links made: {links_made}; then {e}")
    bed.note(f"links in the library: {links_made}")
    trash = fs.Trash(drives=[top])
    state = {"tree": fs.tree(top), "trash": trash.look()}
    if not trash.readable:
        bed.note(f"the trash cannot be read here ({trash.why}); only the library side is checked")
    report = []

    def took(name, *rels):
        """A hook: exactly these files left the folders, and the trash got exactly them."""
        def run():
            # The rescan answers before the trash call has settled on some systems
            deadline = time.monotonic() + 20
            want = sorted(f"library/{r}" for r in rels)
            while True:
                now = fs.tree(top)
                ch = fs.changes(state["tree"], now)
                gone = [g for g in ch["gone"] if state["tree"][g][0] != "dir"]
                if sorted(gone) == want or time.monotonic() > deadline:
                    break
                time.sleep(0.5)
            new_trash = fs.came(state["trash"], trash.look()) if trash.readable else {}
            expect_hashes = sorted(json.dumps(state["tree"][w]) for w in want if w in state["tree"])
            got_hashes = sorted(json.dumps(v) for v in new_trash.values())
            line = {"step": name, "wanted": want, "gone": gone, "came": ch["came"], "changed": ch["changed"],
                    "trash": sorted(new_trash)}
            report.append(line)
            state["tree"], state["trash"] = now, (trash.look() if trash.readable else {})
            if sorted(gone) != want:
                raise Failed(f"{name}: wanted gone {want}\nwent {gone}")
            if ch["came"] or ch["changed"]:
                raise Failed(f"{name}: files came or changed beside the delete: came {ch['came']}, changed {ch['changed']}")
            if trash.readable and got_hashes != expect_hashes:
                raise Failed(f"{name}: the trash got {sorted(new_trash)}\nwith contents {got_hashes}\nwanted {expect_hashes}")
        return run

    p = lambda rel: json.dumps(str(lib / rel))
    pick_all = sure_click("delete-all", f"{SP}.deletePicked.length > 0")
    steps = [
        prelude(), *add(lib),
        until(" && ".join(f"vars.has({p(r)})" for r in DELETE_LIBRARY if r.endswith(".mkv")) + (f" && vars.has({p('Alpha Show/Alpha Show - 03.mkv')})" if "file" in links_made else ""), 30),
        keep("files before", "vars.files()"),
        # One file of episode 1, its subtitles with it, the other release of it kept
        *open_series("alpha show"),
        *sure_click("delete-files-episodes", "driver.item.findItem('delete-bar-episodes') !== null"),
        until("driver.item.findItem('delete-bar-episodes') !== null"),
        *picked(p('Alpha Show/Alpha Show - 01.mkv'), "tb-pick-1"),
        {"shot": "delete-0-picked"},
        *sure_click("delete-confirm", CONFIRMED),
        *gone_or_error(p('Alpha Show/Alpha Show - 01.mkv'), "Alpha Show/Alpha Show - 01.mkv"),
        jobs_done(),
        *hook("one"),
        {"shot": "delete-1-done"},
        # The same name in another show's folder stays
        *open_series("twin one"),
        *sure_click("delete-files-episodes", "driver.item.findItem('delete-bar-episodes') !== null"),
        *pick_all, *sure_click("delete-confirm", CONFIRMED),
        *gone_or_error(p('Twin One/Episode 01.mkv'), "Twin One/Episode 01.mkv"),
        jobs_done(),
        *hook("twin"),
        # Delete all on a show: every video and subtitle, not its pictures
        *open_series("beta show"),
        *sure_click("delete-files-episodes", "driver.item.findItem('delete-bar-episodes') !== null"),
        *pick_all,
        until("driver.item.findItem('series-page').deletePicked.length === 3"),
        {"shot": "delete-2-all-picked"},
        *sure_click("delete-confirm", CONFIRMED),
        *gone_or_error(p('Beta Show/Beta Show - 01.mkv'), "Beta Show/Beta Show - 01.mkv", "delete-2-all-after", hook_name="held"),
        until("vars.find('beta show') === null || vars.find('beta show').episodes_on_disk === 0", 60),
        jobs_done(),
        *hook("all"),
        # A file of one show offered as another's is refused, and nothing moves
        keep("refused", f"Door.call('DeleteEpisodes', {{series: vars.id('alpha show'), files: [vars.files()[{p('Gamma Show/Gamma Show - 01.mkv')}].file]}})"),
        {"wait": 1500},
        *hook("refused"),
    ]
    hooks = {
        "one": took("one", "Alpha Show/Alpha Show - 01.mkv", "Alpha Show/Alpha Show - 01.en.srt", "Alpha Show/Alpha Show - 01.ass"),
        "twin": took("twin", "Twin One/Episode 01.mkv", "Twin One/Episode 01.srt"),
        "all": took("all", "Beta Show/Beta Show - 01.mkv", "Beta Show/Beta Show - 01.en.srt", "Beta Show/Beta Show - 02.mkv", "Beta Show/Beta Show - 03.mkv"),
        "refused": took("refused"),
        "held": lambda: _held(lib, ["Beta Show/Beta Show - 01.mkv", "Beta Show/Beta Show - 01.en.srt", "Beta Show/Beta Show - 02.mkv",
                                    "Beta Show/Beta Show - 03.mkv"], report),
    }
    if "folder" in links_made:
        steps += [
            *open_series("linked show"),
            *sure_click("delete-files-episodes", "driver.item.findItem('delete-bar-episodes') !== null"),
            *picked(p('Linked Show/Linked Show - 02.mkv'), "tb-pick-2"),
            {"shot": "delete-4-link-picked"},
            *sure_click("delete-confirm", CONFIRMED),
            *gone_or_error(p('Linked Show/Linked Show - 02.mkv'), "Linked Show/Linked Show - 02.mkv"),
            jobs_done(),
            *hook("through-link"),
        ]
        hooks["through-link"] = lambda: _through_link(state, top, trash, report)
    if "file" in links_made:
        steps += [
            *open_series("alpha show"),
            *sure_click("delete-files-episodes", "driver.item.findItem('delete-bar-episodes') !== null"),
            *picked(p('Alpha Show/Alpha Show - 03.mkv'), "tb-pick-3"),
            {"shot": "delete-5-file-link-picked"},
            *sure_click("delete-confirm", CONFIRMED),
            # A trash call still busy after 25 s: the whole screen and the programs it waits on
            {"eval": "vars.t0 = Date.now()"},
            until(f"!vars.has({p('Alpha Show/Alpha Show - 03.mkv')}) || Date.now() - vars.t0 > 25000", 30),
            *hook("busy"),
            *gone_or_error(p('Alpha Show/Alpha Show - 03.mkv'), "Alpha Show/Alpha Show - 03.mkv", "delete-5-file-link-after"),
            jobs_done(),
            *hook("file-link"),
        ]
        hooks["file-link"] = took("file-link", "Alpha Show/Alpha Show - 03.mkv")
        hooks["busy"] = lambda: _busy(bed, lib / "Alpha Show" / "Alpha Show - 03.mkv", report)
    steps += [keep("files after", "vars.files()"), keep("lost clicks", "vars.lost || []"),
              {"page": "library", "shot": "delete-3-library", "timeout": 30000}]
    try:
        ran = live.drive(bed, steps, root=bed.root(), name="delete", hooks=hooks, timeout=900)
    finally:
        # What the folders and the trash went through since the last step looked, also when a
        # step timed out
        ch = fs.changes(state["tree"], fs.tree(top))
        report.append({"step": "at the end", **ch, "trash": sorted(fs.came(state["trash"], trash.look())) if trash.readable else []})
        (bed.out / "steps.json").write_text(json.dumps(report, indent=1, ensure_ascii=False), encoding="utf-8")
    refused = ran.kept["refused"]
    expect(isinstance(refused, dict) and refused.get("error"), f"a file of another show was not refused: {refused}")
    clean_log(bed, ran)
    if ran.kept.get("lost clicks"):
        bed.note(f"clicks the page lost and that were made again: {ran.kept['lost clicks']}")
    bed.note(f"{len(report)} deletes, each took exactly what was picked")


def sure_click(name: str, effect: str) -> list:
    """A click, then up to 4 s for its effect. A click the page lost is made once more, the way
    a person clicks again, and kept in vars.lost so the check can say so."""
    n = json.dumps(name)
    return [
        {"eval": "vars.clickAt = Date.now(); vars.lost = vars.lost || []; true"},
        {"click": name},
        until(f"({effect}) || Date.now() - vars.clickAt > 4000", 10),
        {"eval": f"if (!({effect})) {{ vars.lost.push({n}); var it = driver.item.findItem({n}), c = it.mapToItem(null, it.width / 2, it.height / 2);"
                 f" Shell.driveMouse(window, 0, c.x, c.y, 0, 0); Shell.driveMouse(window, 1, c.x, c.y, 1, 0); Shell.driveMouse(window, 3, c.x, c.y, 1, 0) }} true"},
        until(effect, 10),
    ]


def picked(path_js: str, name: str) -> list:
    """Picks one file's row by its circle, once the list has settled, and checks it was that file."""
    sp = "driver.item.findItem('series-page')"
    return [
        {"wait": 1000},
        until(f"vars.tag(vars.pickOf({path_js}), {json.dumps(name)})", 20),
        # Stills come in one by one and each makes its row taller: the click waits until the
        # circle has stayed put a moment, as a pointer on a moving list would
        {"eval": "vars.lastY = null; true"},
        until(f"(function() {{ var it = driver.item.findItem({json.dumps(name)}); if (!it) return false; var y = Math.round(it.mapToItem(null, 0, 0).y);"
              f" if (vars.lastY !== y) {{ vars.lastY = y; vars.steadyAt = Date.now(); return false }} return Date.now() - vars.steadyAt > 1500 }})()", 60),
        # Whose circle it is, how often its row says pick, and every change to the picks, in
        # case the click picks nothing
        keep(f"under {name}", f"(function() {{ var it = driver.item.findItem({json.dumps(name)}), p = it.parent;"
                              f" while (p && p.episode === undefined) p = p.parent; vars.pickSaid = 0; vars.pickSeen = [];"
                              f" if (p) p.pick.connect(function() {{ vars.pickSaid++ }});"
                              f" {sp}.deletePickedChanged.connect(function() {{ vars.pickSeen.push({sp}.deletePicked.slice()) }});"
                              f" var c = it.mapToItem(null, it.width / 2, it.height / 2);"
                              f" return {{x: c.x, y: c.y, w: window.width, h: window.height, row: p ? {{file: p.episode.file, path: p.episode.path, playable: p.playable, picking: p.picking, y: p.mapToItem(null, 0, 0).y, h: p.height}} : null}} }})()"),
        *sure_click(name, f"{sp}.deletePicked.indexOf(vars.fileOf({path_js})) >= 0"),
        {"wait": 800}, {"shot": f"{name}-picked"},
        keep(f"picked {name}", f"{{picked: {sp}.deletePicked.slice(), want: vars.fileOf({path_js}), said: vars.pickSaid, seen: vars.pickSeen}}"),
        until(f"{sp}.deletePicked.length === 1 && {sp}.deletePicked[0] == vars.fileOf({path_js})", 10),
    ]


def gone_or_error(path_js: str, what: str, shot: str = "", hook_name: str = "") -> list:
    """After Move to the trash: the file leaves the library, or the page says why not. With
    `hook_name`, a hook then looks at what is still on disk."""
    sp = "driver.item.findItem('series-page')"
    look = [{"wait": 3000}, {"shot": shot}] if shot else []
    return [
        *look,
        until(f"!vars.has({path_js}) || ({sp} && {sp}.deleteError !== '')", 60),
        *(hook(hook_name) if hook_name else []),
        {"wait": 300},
        {"eval": f"{sp} ? {sp}.deleteError : ''", "expect": ""},
    ]


def _busy(bed, link, report):
    """While the file is still there: a picture of the whole screen and the programs running, to
    see what the trash call waits on."""
    if not link.is_symlink() and not link.exists():
        return
    procs = []
    if sys.platform == "darwin":
        subprocess.run(["screencapture", "-x", str(bed.out / "delete-5-busy-screen.png")], timeout=30, check=False)
        out = subprocess.run(["ps", "-axo", "pid,ppid,etime,command"], capture_output=True, text=True, timeout=30).stdout
        procs = [ln.strip() for ln in out.splitlines() if any(w in ln for w in ("osascript", "Finder", "anibeam", "UserNotification", "tccd"))]
    report.append({"step": "busy after 25 s", "programs": procs})


def _held(lib, rels, report):
    """Which of these files are still there, and which a program holds open: Windows refuses to
    rename a file another program has open."""
    left, held = [], []
    for rel in rels:
        f = lib / rel
        if not f.exists():
            continue
        left.append(rel)
        try:
            f.rename(f.with_name(f.name + ".tbx"))
            f.with_name(f.name + ".tbx").rename(f)
        except PermissionError:
            held.append(rel)
    report.append({"step": "held", "left": left, "held open": held})


def _through_link(state, top, trash, report):
    """Episode 2 of a show whose folder is a link elsewhere: the file goes, the link stays."""
    want = "outside/Linked Show/Linked Show - 02.mkv"
    now = fs.tree(top)
    ch = fs.changes(state["tree"], now)
    gone = [g for g in ch["gone"] if state["tree"][g][0] != "dir"]
    new_trash = fs.came(state["trash"], trash.look()) if trash.readable else {}
    report.append({"step": "through-link", "wanted": [want], "gone": gone, "came": ch["came"], "changed": ch["changed"], "trash": sorted(new_trash)})
    state["tree"], state["trash"] = now, (trash.look() if trash.readable else {})
    expect(gone == [want], f"through a folder link: wanted gone [{want}], went {gone}")
    expect(not ch["came"] and not ch["changed"], f"through a folder link, came {ch['came']}, changed {ch['changed']}")
    expect(now.get("library/Linked Show", ("none",))[0] == "link", "the folder link itself is gone")


# ---- a matched library, made once a job and copied for each check -----------------------------

MATCHED = {
    "Sousou no Frieren": 3, "Mushishi": 2, "Cowboy Bebop": 3, "Dungeon Meshi": 2,
    "Shingeki no Kyojin": 2, "Shingeki no Kyojin Season 2": 2,
    "Kono Subarashii Sekai ni Shukufuku wo!": 1, "Overlord": 1, "Isekai Quartet": 1,
    "Zzyzx Qwfp Unmatchable": 1,
}
# A film in a folder of its own reads as a show of one episode until it is matched
MATCHED_FILMS = ["Movies/Kimi no Na wa. (2016).mkv", "Movies/Koe no Katachi (2016).mkv",
                 "Tenki no Ko (2019)/Tenki no Ko (2019) [BD 1080p].mkv"]
# The AniList entry each folder is, by its folder's name
ANILIST = {
    "Sousou no Frieren": 154587, "Mushishi": 457, "Cowboy Bebop": 1, "Dungeon Meshi": 153518,
    "Shingeki no Kyojin": 16498, "Shingeki no Kyojin Season 2": 20958,
    "Kono Subarashii Sekai ni Shukufuku wo!": 21202, "Overlord": 20832,
    "Kimi no Na wa. (2016).mkv": 21519, "Koe no Katachi (2016).mkv": 20954, "Tenki no Ko (2019)": 106286,
}
_seeded = {}
_lock = threading.Lock()


def matched(bed):
    """(root, library, cards): a fresh copy of a window's --root whose library is MATCHED and
    MATCHED_FILMS, scanned and matched on AniList by themselves. Blocked when AniList is down."""
    from kit.lib import anilist, copy_root
    with _lock:
        if "error" in _seeded:
            raise Blocked(_seeded["error"])
        if "root" not in _seeded:
            anilist(bed)
            home = bed.work.parent / "matched"
            lib = media_library(home / "library", bed)
            seed_root = home / "root"
            out = bed.out / "seed"
            ran = bed.app.drive([prelude(), *add(lib), call("AutoMatch"), jobs_done(600),
                                 keep("cards", "vars.all()")],
                                out=out, root=seed_root, name="seed", timeout=900)
            cards = live.Ran(ran.code, ran.log, ran.seconds, out).kept["cards"]
            by = {pathlib.Path(c["path"]).name: c for c in cards}
            if sum(1 for n in ANILIST if (by.get(n) or {}).get("match_info")) < len(ANILIST) // 2:
                _seeded["error"] = "fewer than half the shows matched; AniList is likely refusing this runner"
                (bed.out / "seed-cards.json").write_text(json.dumps(cards, indent=1, ensure_ascii=False), encoding="utf-8")
                raise Blocked(_seeded["error"])
            _seeded.update(root=seed_root, lib=lib, cards=by)
    root = copy_root(_seeded["root"], bed.work / "root")
    return root, _seeded["lib"], _seeded["cards"]


def media_library(folder, bed):
    build(folder, [f"{show}/{show} - {n:02d}.mkv" for show, count in MATCHED.items() for n in range(1, count + 1)]
          + MATCHED_FILMS, bed.clip)
    return folder


@check("library.match", parts=["library.match"], timeout=1200)
def match(bed):
    """Shows and films are matched to the right AniList entry by themselves, and a made-up name to none"""
    root, lib, cards = matched(bed)
    (bed.out / "cards.json").write_text(json.dumps(cards, indent=1, ensure_ascii=False), encoding="utf-8")
    wrong = []
    for name, want in ANILIST.items():
        c = cards.get(name)
        got = ((c or {}).get("match_info") or {}).get("anilist_id")
        if got != want:
            wrong.append(f"{name}: matched to {got}, AniList {want} wanted")
        elif not c.get("poster"):
            wrong.append(f"{name}: matched with no poster")
    for name in ("Kimi no Na wa. (2016).mkv", "Koe no Katachi (2016).mkv", "Tenki no Ko (2019)"):
        c = cards.get(name) or {}
        if not c.get("film"):
            wrong.append(f"{name}: matched, it is still not a film: kind {c.get('kind')}, format {c.get('format')}")
    odd = cards.get("Zzyzx Qwfp Unmatchable") or {}
    if odd.get("match_info"):
        wrong.append(f"a made-up name was matched: {odd['match_info']}")
    ran = drive(bed, [prelude(), {"page": "library", "shot": "match-library", "timeout": 30000},
                     {"page": "metadata", "shot": "match-show-info", "timeout": 30000}], root=root, name="look")
    clean_log(bed, ran)
    bed.note(f"{len(ANILIST) - len(wrong)} of {len(ANILIST)} matched right")
    expect(not wrong, "\n".join(wrong))


@check("library.match.hand", parts=["library.match.hand"], timeout=1200)
def match_hand(bed):
    """A show is matched by hand from a search, then by a pasted link, then unmatched"""
    root, lib, cards = matched(bed)
    card = "vars.find('zzyzx')"
    panel = "driver.item.findItem('match-panel')"
    ran = drive(bed, [
        prelude(),
        *open_series("zzyzx"), {"shot": "hand-0-unmatched"},
        {"click": "series-find-match"},
        until(f"{panel} !== null && {panel}.visible", 10),
        {"click": "match-search"}, {"key": "Ctrl+A"}, {"type": "Mushishi Zoku Shou"},
        until(f"{panel}.results.length > 0 && !{panel}.searching", 60),
        {"eval": f"({{id: {panel}.results[0].id, title: {panel}.results[0].title}})", "as": "first"},
        keep("first", "vars.first"),
        {"shot": "hand-1-search"},
        {"click": "match-result-0"},
        until(f"{card}.match_info && {card}.match_info.anilist_id === vars.first.id", 60),
        jobs_done(300),
        keep("by search", f"{card}.match_info"),
        {"wait": 1000}, {"shot": "hand-2-matched"},
        # By a pasted link
        {"click": "series-more"}, {"click": "Match"},
        until(f"{panel}.visible", 10),
        {"click": "Paste an AniList or MyAnimeList link"},
        {"type": "https://anilist.co/anime/457/Mushishi/"},
        {"click": "Look up"},
        until(f"{panel}.resolved !== null", 60),
        {"shot": "hand-3-link"},
        *tagged("function(it) { return it.msg === 'action-apply' && it.primary === true }", "tb-apply-link"),
        until(f"{card}.match_info && {card}.match_info.anilist_id === 457", 60),
        jobs_done(300),
        keep("by link", f"{card}.match_info"),
        {"wait": 1000}, {"shot": "hand-4-linked"},
        # Unmatched, in two steps
        {"click": "series-more"}, {"click": "Match"},
        until(f"{panel}.visible", 10),
        *tagged("function(it) { return it.text === words.t('match-clear') }", "tb-clear"),
        *tagged("function(it) { return it.text === words.t('match-clear-confirm') }", "tb-clear-sure"),
        until(f"!{card}.match_info", 60),
        jobs_done(),
        keep("cleared", card),
        {"wait": 1000}, {"shot": "hand-5-cleared"},
        # And an automatic match leaves a show cleared by hand alone
        call("AutoMatch"), jobs_done(300),
        keep("after automatch", f"{card}.match_info"),
    ], root=root, name="hand", timeout=900)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    expect("mushishi" in k["first"]["title"].lower(), f"the first result for Mushishi Zoku Shou is {k['first']}")
    expect(k["by search"]["anilist_id"] == k["first"]["id"] and k["by search"]["confirmed"],
           f"matched by search to {k['by search']}, the clicked result is {k['first']}")
    expect(k["by link"]["anilist_id"] == 457 and k["by link"]["confirmed"], f"matched by link to {k['by link']}")
    expect(not k["cleared"].get("match_info"), f"still matched after Clear match: {k['cleared'].get('match_info')}")
    expect(k["after automatch"] is None, f"an automatic match matched the cleared show again: {k['after automatch']}")


@check("library.fixes", parts=["library.fixes"], timeout=900)
def fixes(bed):
    """A quick fix changes what a file is, and its watch history moves with it through a rescan and a restart"""
    lib = build(bed.work / "fixes", ["Fix Show/Fix Show - 07.mkv", "Fix Show/Fix Show - 08.mkv",
                                     "Fix Show/Fix Show - 09.mkv"], bed.clip)
    root = bed.root()
    seven = json.dumps(str(lib / "Fix Show" / "Fix Show - 07.mkv"))
    nine = json.dumps(str(lib / "Fix Show" / "Fix Show - 09.mkv"))
    sheet = "driver.item.findItem('fix-sheet')"
    reading = f"(function() {{ var f = vars.files(); return {{seven: f[{seven}], nine: f[{nine}]}} }})()"
    ran = drive(bed, [
        prelude(), *add(lib),
        {"eval": "vars.watch(vars.id('fix show'), 7); true"},
        until(f"vars.files()[{seven}].watched === true", 30),
        keep("before", reading),
        *open_series("fix show"),
        {"click": "series-more"},
        {"click": "Files"},
        until(f"{sheet} !== null && {sheet}.visible && {sheet}.rows.length === 3", 15),
        {"eval": f"var i = {sheet}.rows.findIndex(function(r) {{ return r.name.indexOf('07') >= 0 }}); driver.item.findItem('fix-number-' + i).objectName = 'tb-seven'; i"},
        {"eval": f"var i = {sheet}.rows.findIndex(function(r) {{ return r.name.indexOf('09') >= 0 }}); driver.item.findItem('fix-kind-' + i).objectName = 'tb-nine-kind'; i"},
        {"click": "tb-seven"}, {"key": "Ctrl+A"}, {"type": "3"},
        {"click": "tb-nine-kind"}, {"wait": 300}, {"click": "Opening"},
        {"wait": 300}, {"shot": "fixes-0-sheet"},
        {"click": "fix-apply"},
        until(f"vars.files()[{seven}].number === 3 && vars.files()[{nine}].extra === 'Op'", 60),
        jobs_done(),
        keep("fixed", reading),
        {"wait": 800}, {"shot": "fixes-1-page"},
        {"eval": "vars.c('RescanSeries', {series: vars.id('fix show')}); true"},
        jobs_done(),
        keep("rescanned", reading),
    ], root=root, name="fixes", timeout=600)
    again = drive(bed, [prelude(), {"wait": 1500}, jobs_done(), keep("restarted", reading)], root=root, name="restart")
    k = {**ran.kept, **again.kept}
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    expect(k["before"]["seven"]["number"] == 7 and k["before"]["seven"]["watched"], f"the start is wrong: {k['before']}")
    for when in ("fixed", "rescanned", "restarted"):
        s, n = k[when]["seven"], k[when]["nine"]
        expect(s["number"] == 3, f"{when}: the file fixed to episode 3 reads {s}")
        expect(s["watched"] is True, f"{when}: the fixed file lost its watched mark: {s}")
        expect(n.get("extra") == "Op", f"{when}: the file fixed to an opening reads {n}")


# ---- the library page, by its own controls -----------------------------------------------------

def _order(page="frame.item.pageItem"):
    return f"{page}.cardIds().map(function(i) {{ return Door.card(i).title }})"


@check("library.view", parts=["library.view"], timeout=1200)
def view(bed):
    """Search, tabs, every sort and direction, grouping, franchises together, densities and hiding work by their controls"""
    root, lib, cards = matched(bed)
    page = "driver.item.findItem('library-page')"
    prep = [
        prelude(),
        # Some scores and a show marked Completed, so the sorts and the Watched tab have something
        # to show. A film played to its end here reaches the Watched tab in library.view.watched
        {"eval": "vars.c('SetScore', {series: vars.id('mushishi'), score: 9}); vars.c('SetScore', {series: vars.id('cowboy bebop'), score: 7});"
                 " vars.c('SetScore', {series: vars.id('dungeon meshi'), score: 8}); vars.c('SetListStatus', {series: vars.id('cowboy bebop'), status: 'Completed'});"
                 " vars.watch(vars.id('frieren'), 1); true"},
        jobs_done(),
        {"page": "library"},
        until(f"driver.item.pageReady('library') && {page}.cardIds().length > 0", 30),
    ]
    steps = list(prep)
    # Start from franchises together and no grouping, then take the franchises apart by the
    # chip, so every series is its own card while the sorts are read
    steps += [{"eval": "Door.call('SetPreferences', {preferences: Object.assign({}, Door.preferences, {library_arrange: 'None', library_group_franchises: true})}); true"},
              until(f"Door.preferences.library_group_franchises === true && {page}.groupFranchises === true", 10),
              {"click": "group-franchises"}, until(f"{page}.groupFranchises === false", 10), {"wait": 600}]
    sorts = ["LastViewed", "Downloaded", "Alpha", "Progress", "CommunityScore", "MyScore"]
    for i, key in enumerate(sorts):
        steps += [
            {"click": "sort-menu"}, {"wait": 200}, {"click": f"sort-menu-option-{i}"}, {"key": "Escape"},
            until(f"{page}.sort === {json.dumps(key)}", 10), {"wait": 600},
            keep(f"sort {key} {i}", f"{{sort: {page}.sort, dir: {page}.direction, shown: {_order(page)},"
                                    f" core: vars.c('ListSeries', {{tab: 'All', query: '', sort: {json.dumps(key)}, direction: {page}.direction, reveal_hidden: false}}).series.map(function(s) {{ return s.title }}),"
                                    f" cards: vars.all().map(function(s) {{ return {{t: s.title, my: s.my_score, community: s.community_score, film: s.film}} }})}}"),
            {"click": "sort-direction"}, until(f"{page}.direction !== {json.dumps('Asc' if key == 'Alpha' else 'Desc')}", 10), {"wait": 600},
            keep(f"flip {key}", f"{{dir: {page}.direction, shown: {_order(page)}}}"),
            {"click": "sort-direction"}, {"wait": 300},
        ]
    steps += [{"click": "sort-menu"}, {"wait": 200}, {"click": "sort-menu-option-2"}, {"key": "Escape"}, until(f"{page}.sort === 'Alpha'", 10), {"shot": "view-0-alpha"}]
    # Tabs
    for tab in ("series", "movies", "watched", "all"):
        steps += [{"click": f"library-filter-tabs-{tab}"}, until(f"{page}.tab.toLowerCase() === {json.dumps(tab)}", 10), {"wait": 600},
                  keep(f"tab {tab}", _order(page)), {"shot": f"view-1-tab-{tab}"}]
    # Search
    steps += [{"click": "library-search"}, {"type": "frieren"}, until(f"{page}.query === 'frieren'", 10), {"wait": 600},
              keep("search", _order(page)), {"shot": "view-2-search"},
              {"click": "library-search-clear"}, until(f"{page}.query === ''", 10), {"wait": 400}]
    # Grouping, each cut losing nobody
    for i, cut in enumerate(["None", "Season", "Type", "Genre", "WatchState"]):
        steps += [{"click": "arrange-menu"}, {"wait": 200}, {"click": f"arrange-menu-option-{i}"}, {"key": "Escape"},
                  until(f"Door.preferences.library_arrange === {json.dumps(cut)}", 10), {"wait": 600},
                  keep(f"group {cut}", f"{{boxes: {page}.boxes().map(function(b) {{ return {{title: b.title, n: b.ids.length}} }}), ids: {page}.cardIds().length}}"),
                  {"shot": f"view-3-group-{cut.lower()}"}]
    steps += [{"click": "arrange-menu"}, {"wait": 200}, {"click": "arrange-menu-option-0"}, {"key": "Escape"}, until("Door.preferences.library_arrange === 'None'", 10)]
    # Franchises together again: the two Attack on Titan seasons in one stack
    steps += [{"click": "group-franchises"}, until(f"{page}.groupFranchises === true", 10), {"wait": 600},
              keep("stacked", f"{page}.sections.map(function(s) {{ return (s.items || []).filter(function(i) {{ return i.kind === 'stack' }}).map(function(i) {{ return i.ids.map(function(x) {{ return Door.card(x).title }}) }}) }})"),
              {"shot": "view-4-franchises"}]
    # Densities
    steps += [{"click": "display-menu"}, {"wait": 400}, keep("compact height", f"{page}.cardHeight"),
              {"click": "display-grid-style-comfortable"}, until("theme.comfortableGrid === true", 10), {"wait": 500},
              keep("comfortable height", f"{page}.cardHeight"), {"key": "Escape"}, {"wait": 300}, {"shot": "view-5-comfortable"},
              {"click": "display-menu"}, {"wait": 400}, {"click": "display-grid-style-compact"}, until("theme.comfortableGrid !== true", 10),
              {"key": "Escape"}, {"wait": 300}]
    # Watched shows hidden from All, then shown again
    steps += [{"click": "display-menu"}, {"wait": 400}, keep("watched shown", f"{page}.showWatched"),
              {"click": "show-watched"}, {"wait": 600}, keep("watched toggled", f"{{on: {page}.showWatched, shown: {_order(page)}}}"),
              {"click": "show-watched"}, {"wait": 400}, {"key": "Escape"}, {"wait": 300}]
    # Hiding: hold a card to pick it, Hide in the bar
    steps += [
        # A hidden show leaves the All list, so its id is kept from before
        {"eval": "vars.mush = vars.id('mushishi'); vars.hid = function() { return vars.c('ListSeries', {tab: 'Hidden', query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: true}).series.some(function(s) { return s.id === vars.mush }) }; true"},
        {"eval": "driver.item.findItem('tile-' + vars.mush) !== null", "expect": True},
        {"eval": "driver.item.findItem('tile-' + vars.mush).objectName = 'tb-mushishi'; true"},
        {"press": "tb-mushishi"}, {"wait": 800}, {"release": "tb-mushishi"},
        until(f"{page}.pickedCount === 1", 10), {"shot": "view-6-picked"},
        {"click": "library-picked-hide"},
        until("vars.hid() === true", 15), {"wait": 600},
        keep("after hide", _order(page)), {"shot": "view-7-hidden"},
        {"eval": "frame.item.go('series', {id: vars.mush}); true"},
        until("driver.item.pageReady('series') && driver.item.findItem('series-page') !== null", 30), {"wait": 800},
        {"click": "series-more"}, {"click": "Unhide"},
        until("vars.hid() === false && vars.find('mushishi') !== null", 15),
        {"page": "library"}, until("driver.item.pageReady('library')", 10), {"wait": 600},
        keep("after unhide", _order(page)),
    ]
    ran = drive(bed, steps, root=root, name="view", timeout=900)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    problems = []
    every = sorted(c["title"] for c in cards.values())
    for i, key in enumerate(sorts):
        s = k[f"sort {key} {i}"]
        if s["shown"] != s["core"]:
            problems.append(f"sort {key} {s['dir']}: the page shows {s['shown']}, the core sorts {s['core']}")
        if sorted(s["shown"]) != sorted(s["core"]):
            problems.append(f"sort {key}: cards lost or added: {s['shown']}")
        f = k[f"flip {key}"]
        if f["shown"] == s["shown"] and len(set(s["shown"])) > 1 and key in ("Alpha", "MyScore"):
            problems.append(f"sort {key}: flipping the direction did not change the order")
        if key == "Alpha" and s["shown"] != sorted(s["shown"], key=lambda t: t.lower()):
            problems.append(f"by title, not in order: {s['shown']}")
        if key == "MyScore":
            mine = {c["t"]: c["my"] for c in s["cards"]}
            top = [t for t in s["shown"] if mine.get(t)][:3]
            if [mine[t] for t in top] != sorted([mine[t] for t in top], reverse=s["dir"] == "Desc"):
                problems.append(f"by my score {s['dir']}, the scored shows are {[(t, mine[t]) for t in top]}")
    films = {c["title"] for c in cards.values() if c.get("film") or c.get("kind") == "Movie"}
    if set(k["tab movies"]) != films:
        problems.append(f"Movies tab shows {k['tab movies']}, the films are {sorted(films)}")
    if set(k["tab series"]) & films:
        problems.append(f"Series tab shows films: {set(k['tab series']) & films}")
    if not any("Bebop" in t for t in k["tab watched"]):
        problems.append(f"Watched tab does not hold the show marked Completed: {k['tab watched']}")
    if len(k["search"]) != 1 or "frieren" not in k["search"][0].lower():
        problems.append(f"a search for frieren shows {k['search']}")
    for cut in ["None", "Season", "Type", "Genre", "WatchState"]:
        g = k[f"group {cut}"]
        if cut != "None" and len(g["boxes"]) < 2:
            problems.append(f"grouped by {cut}: {len(g['boxes'])} boxes")
    stacks = [s for sec in k["stacked"] for s in sec]
    if not any(sorted(len(s) for s in stacks) and any("Shingeki" in t for t in s) and len(s) == 2 for s in stacks):
        problems.append(f"franchises together: the two Attack on Titan seasons are not one stack: {stacks}")
    if not k["comfortable height"] > k["compact height"]:
        problems.append(f"the comfortable grid is no taller than the compact one: {k['comfortable height']} against {k['compact height']}")
    if any("Mushishi" in t for t in k["after hide"]):
        problems.append("a hidden show is still on the page")
    if not any("Mushishi" in t for t in k["after unhide"]):
        problems.append("an unhidden show did not come back")
    bed.note(f"{len(every)} shows; groups: " + "; ".join(f"{c}: {len(k[f'group {c}']['boxes'])}" for c in ["Season", "Type", "Genre", "WatchState"]))
    expect(not problems, "\n".join(problems))


@check("library.view.watched", parts=["library.view"], timeout=900)
def view_watched(bed):
    """A film played to its end here, with nobody signed in, moves to the Watched tab"""
    root, lib, cards = matched(bed)
    page = "driver.item.findItem('library-page')"
    ran = drive(bed, [
        prelude(),
        {"eval": "vars.watch(vars.id('kimi no na wa'), 1); true"},
        jobs_done(),
        keep("film", "(function() { var s = vars.find('kimi no na wa'); var d = vars.detail(s.id); return {watched_here: d.episodes.map(function(e) { return e.watched }), card_watched: s.watched, state: s.watched_state} })()"),
        {"page": "library"},
        until(f"driver.item.pageReady('library') && {page}.cardIds().length > 0", 30), {"wait": 800},
        keep("tabs", f"{page}.tabNames"),
        keep("movies", f"{page}.tabCounts"),
        {"shot": "watched-0-library"},
    ], root=root, name="watched", timeout=600)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    expect(k["film"]["watched_here"] == [True], f"the film played to its end is not watched on its page: {k['film']}")
    expect("Watched" in k["tabs"], f"the film is watched on its own page, the Library has no Watched tab: tabs {k['tabs']},"
                                   f" counts {k['movies']}, card {k['film']}")


# ---- the series page --------------------------------------------------------------------------

@check("library.series", parts=["library.series"], timeout=1200)
def series_page(bed):
    """The series page shows episodes, facts, artwork, seasons and relations, and keeps a note"""
    root, lib, cards = matched(bed)
    note = "Alex Example liked the second half best."
    sp = "driver.item.findItem('series-page')"
    ran = drive(bed, [
        prelude(),
        {"eval": "vars.c('SetListStatus', {series: vars.id('frieren'), status: 'Watching'}); true"},
        jobs_done(),
        *open_series("frieren"),
        until(f"{sp}.detail !== null", 20), {"wait": 1500},
        keep("frieren", f"(function() {{ var d = {sp}.detail; return {{episodes: d.episodes.length, absent: d.absent.length, synopsis: d.synopsis.length,"
                        f" genres: d.genres.length, banner: !!d.banner, artwork: (d.artwork || []).length, characters: d.characters.length,"
                        f" facts: ['series-facts', 'series-genres', 'series-episodes', 'series-head', 'fact-average', 'fact-details'].filter(function(n) {{ return driver.item.findItem(n) !== null }}),"
                        f" rows: vars.walk(function(it) {{ return String(it).indexOf('EpisodeRow') === 0 }}).length}} }})()"),
        {"shot": "series-0-frieren"},
        {"wheel": "series-page", "dy": -1200}, {"wait": 800}, {"shot": "series-1-frieren-lower"},
        # Seasons and relations
        *open_series("shingeki no kyojin season 2"),
        until(f"{sp}.detail !== null", 20),
        {"click": "series-tabs-seasons"}, {"wait": 2500},
        keep("seasons", f"{{tab: {sp}.tab, nodes: vars.walk(function(it) {{ return /^season-[0-9]+$/.test(it.objectName) }}).map(function(it) {{ return it.objectName }}),"
                        f" relations: vars.walk(function(it) {{ return /^relation-[0-9]+$/.test(it.objectName) }}).length}}"),
        {"shot": "series-3-seasons"},
        # A film's page
        *open_series("kimi no na wa"), until(f"{sp}.detail !== null", 20), {"wait": 1200},
        keep("film", "driver.item.findItem('series-film') !== null"),
        {"shot": "series-4-film"},
    ], root=root, name="series", timeout=900)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    f = k["frieren"]
    problems = []
    if f["episodes"] != 3:
        problems.append(f"Frieren lists {f['episodes']} episodes on disk, 3 wanted")
    if f["absent"] < 20:
        problems.append(f"Frieren lists {f['absent']} episodes not on disk, the season has 28")
    for what in ("synopsis", "genres", "characters"):
        if not f[what]:
            problems.append(f"Frieren has no {what}")
    if not (f["banner"] or f["artwork"]):
        problems.append("Frieren has no banner and no artwork")
    missing = {"series-facts", "series-genres", "series-episodes", "series-head"} - set(f["facts"])
    if missing:
        problems.append(f"not on the page: {sorted(missing)}")
    if k["seasons"]["tab"] != 1 or not k["seasons"]["nodes"]:
        problems.append(f"the Seasons tab shows no seasons: {k['seasons']}")
    elif "season-16498" not in k["seasons"]["nodes"]:
        problems.append(f"the Seasons tab of season 2 lacks season 1: {k['seasons']['nodes']}")
    if not k["film"]:
        problems.append("a film's page has no film section")
    expect(not problems, "\n".join(problems))


@check("library.series.notes", parts=["library.series"], timeout=900)
def series_notes(bed):
    """A note written in the series page's own sheet is kept, through a restart, with nobody signed in"""
    root, lib, cards = matched(bed)
    note = "Alex Example liked the second half best."
    sp = "driver.item.findItem('series-page')"
    ran = drive(bed, [
        prelude(),
        # On a list here, as a person with no account puts it, so the menu offers notes
        {"eval": "vars.c('SetListStatus', {series: vars.id('frieren'), status: 'Watching'}); true"},
        jobs_done(),
        *open_series("frieren"), until(f"{sp}.detail !== null", 20), {"wait": 800},
        {"click": "series-more"}, {"wait": 300}, {"shot": "notes-0-menu"}, {"click": "Add notes"},
        until("driver.item.findItem('notes-sheet') !== null && driver.item.findItem('notes-sheet').visible", 10),
        {"click": "notes-input"}, {"type": note}, {"click": "notes-save"},
        {"wait": 3000}, {"shot": "notes-1-saved"},
        keep("after save", "vars.detail(vars.id('frieren')).notes || null"),
        keep("why", f"(function() {{ var r = Door.call('SetSeriesNotes', {{series: vars.id('frieren'), notes: {json.dumps(note)}}}); return r.error || null }})()"),
    ], root=root, name="notes", timeout=600)
    again = drive(bed, [prelude(), {"wait": 1000}, keep("restarted", "vars.detail(vars.id('frieren')).notes || null")], root=root, name="restart")
    k = {**ran.kept, **again.kept}
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    expect(k["after save"] == note, f"the menu offers Add notes, the sheet's Save does not keep the note: {k['after save']!r};"
                                    f" the call answers {k['why']}")
    expect(k["restarted"] == note, f"the note after a restart is {k['restarted']!r}")


@check("library.franchise", parts=["library.franchise"], timeout=1200)
def franchise(bed):
    """Seasons of one show are joined into one franchise, and a crossover joins nobody"""
    root, lib, cards = matched(bed)
    ran = drive(bed, [
        prelude(),
        keep("tags", "vars.all().map(function(s) { return {title: s.title, path: s.path, franchise: s.franchise} })"),
        keep("graph", "vars.c('GetFranchiseGraph', {series: vars.id('shingeki no kyojin season 2')})"),
        {"page": "library", "shot": "franchise-library", "timeout": 30000},
    ], root=root, name="franchise", timeout=600)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    tag = {pathlib.Path(t["path"]).name: (t["franchise"] or {}).get("id") for t in k["tags"]}
    problems = []
    if not tag.get("Shingeki no Kyojin") or tag.get("Shingeki no Kyojin") != tag.get("Shingeki no Kyojin Season 2"):
        problems.append(f"the two Attack on Titan seasons are not one franchise: {tag.get('Shingeki no Kyojin')} and {tag.get('Shingeki no Kyojin Season 2')}")
    cross = {n: tag.get(n) for n in ("Kono Subarashii Sekai ni Shukufuku wo!", "Overlord", "Isekai Quartet")}
    ids = [v for v in cross.values() if v]
    if len(ids) != len(set(ids)):
        problems.append(f"a crossover joined franchises: {cross}")
    others = {n: v for n, v in tag.items() if v and n not in ("Shingeki no Kyojin", "Shingeki no Kyojin Season 2")}
    shared = {v for v in others.values() if list(others.values()).count(v) > 1}
    if shared:
        problems.append(f"unrelated shows share a franchise: {[n for n, v in others.items() if v in shared]}")
    bed.note("franchises: " + ", ".join(f"{n}={v}" for n, v in sorted(tag.items())))
    expect(not problems, "\n".join(problems))


def _remove_when_let_go(bed, folder: pathlib.Path, within=60):
    """Removes a folder as a person would in a file manager. Windows refuses while a program
    holds a file in it open; Anibeam may hold one a moment after a playback, never for long."""
    started = time.monotonic()
    while True:
        try:
            shutil.rmtree(folder)
            break
        except PermissionError as e:
            if time.monotonic() - started > within:
                raise Failed(f"{within} s after its playback closed, Anibeam still holds a file of {folder.name} open"
                             f" and it cannot be removed: {e}")
            time.sleep(1)
    held = time.monotonic() - started
    if held > 2:
        bed.note(f"{folder.name} could be removed only {held:.0f} s after its playback closed")


@check("library.health", parts=["library.health"], timeout=900)
def health(bed):
    """Show info lists the unmatched, the incomplete and the missing, each under its own heading"""
    from kit.lib import anilist
    anilist(bed)
    lib = build(bed.work / "health", ["Mushishi/Mushishi - 01.mkv", "Mushishi/Mushishi - 02.mkv",
                                      "Zzyzx Qwfp Unmatchable/Zzyzx Qwfp Unmatchable - 01.mkv",
                                      "Gone Show/Gone Show - 01.mkv"], bed.clip)
    meta = "driver.item.findItem('metadata-page')"
    sections = f"{meta}.sections.map(function(s) {{ return {{key: s.key, titles: s.rows.map(function(r) {{ return r.series.title }})}} }})"
    ran = live.drive(bed, [
        prelude(), *add(lib),
        {"eval": "vars.c('ApplyMatch', {series: vars.id('mushishi'), target: {Anilist: {id: 457, season: null}}}); true"},
        jobs_done(300),
        until("vars.find('mushishi').match_info && vars.find('mushishi').total_episodes > 2", 60),
        # Watched, so the show is kept as missing when its folder goes, not forgotten
        {"eval": "vars.watch(vars.id('gone show'), 1); true"},
        until("vars.detail(vars.id('gone show')).episodes[0].watched === true", 20),
        *hook("gone"),
        until("vars.find('gone show') === null || vars.find('gone show').missing === true", 60),
        jobs_done(),
        {"page": "metadata"}, until(f"driver.item.pageReady('metadata') && {meta} !== null", 20), {"wait": 1200},
        keep("sections", sections),
        keep("rail", "frame.item.libraryHealthCount"),
        {"shot": "health-show-info"},
    ], root=bed.root(), name="health", hooks={"gone": lambda: _remove_when_let_go(bed, lib / "Gone Show")}, timeout=600)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    where = {t: s["key"] for s in k["sections"] for t in s["titles"]}
    bed.note(f"sections: {where}; the rail counts {k['rail']}")
    problems = []
    if where.get("Zzyzx Qwfp Unmatchable") != "unmatched":
        problems.append(f"the made-up name is under {where.get('Zzyzx Qwfp Unmatchable')}, not unmatched")
    if not any(where.get(t) == "incomplete" for t in where if "mushi" in t.lower()):
        problems.append(f"Mushishi, 2 of 26 on disk, is not under incomplete: {where}")
    if not any(v == "missing" for t, v in where.items() if "gone" in t.lower()):
        problems.append(f"the show whose folder was removed is not under missing: {where}")
    expect(not problems, "\n".join(problems))


@check("library.storage", parts=["library.storage"], timeout=900)
def storage(bed):
    """The picture cache is measured, cleared by its button, and fills again as pages are opened"""
    root, lib, cards = matched(bed)
    count = "vars.c('GetStorage').image_count"
    ran = drive(bed, [
        prelude(),
        {"page": "library"}, until("driver.item.pageReady('library')", 20), {"wait": 3000},
        keep("before", "vars.c('GetStorage')"),
        {"page": "settings", "props": {"tab": "storage"}},
        until("driver.item.findItem('data-clear-images') !== null", 20),
        {"wait": 800}, {"shot": "storage-0-measured"},
        keep("label", "vars.walk(function(it) { return it.label !== undefined && String(it.label).indexOf('image') >= 0 }).map(function(it) { return String(it.label) })"),
        {"click": "data-clear-images"}, {"wait": 400}, {"shot": "storage-1-confirm"},
        *tagged("function(it) { return it.text === words.t('action-clear') && it.objectName !== 'data-clear-images' }", "tb-clear-sure"),
        until(f"{count} === 0", 30),
        {"wait": 800}, {"shot": "storage-2-cleared"},
        keep("cleared", "vars.c('GetStorage')"),
        {"page": "library"}, until("driver.item.pageReady('library')", 20), {"wait": 15000},
        keep("refilled", "vars.c('GetStorage')"),
        keep("posters", "vars.all().filter(function(s) { return !!s.poster }).length"),
        {"shot": "storage-3-library-again"},
    ], root=root, name="storage", timeout=600)
    k = ran.kept
    (bed.out / "kept.json").write_text(json.dumps(k, indent=1, ensure_ascii=False), encoding="utf-8")
    clean_log(bed, ran)
    images = pathlib.Path(root)
    on_disk = sum(f.stat().st_size for f in images.rglob("*") if f.is_file() and f.suffix.lower() in (".jpg", ".jpeg", ".png", ".webp"))
    bed.note(f"before {k['before']}, cleared {k['cleared']}, refilled {k['refilled']}; pictures under the root now {on_disk} bytes")
    bed.note(f"{k['posters']} cards have a poster 15 s after the clear")
    expect(k["before"]["image_count"] > 0 and k["before"]["image_bytes"] > 0, f"nothing measured before: {k['before']}")
    expect(k["cleared"]["image_count"] == 0 and k["cleared"]["image_bytes"] == 0, f"after Clear: {k['cleared']}")
