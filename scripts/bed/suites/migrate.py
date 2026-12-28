"""The update from one database to three when things go wrong: a long history, the update
killed again and again half way, an old app killed with its last writes still in the WAL or
still running, a folder that cannot be written, a full disk, and going back to 2.6.0."""

import json
import os
import pathlib
import platform
import shutil
import sqlite3
import stat
import subprocess
import time

from kit import Blocked, check, expect
from kit import fill, old
from kit.updating import Live
from suites.update import filled, opened, same

FROM = "v2.6.0"


def grow(db, rows: int) -> int:
    """`rows` more plays in the watch log, spread back over years, made from the ones there."""
    conn = sqlite3.connect(db)
    cols = [c for c in fill.columns(conn, "main", "watch_log") if c != "id"]
    base = conn.execute(f"SELECT {', '.join(cols)} FROM watch_log").fetchall()
    expect(base, "the fill left no plays in the watch log to grow it from")
    at = cols.index("at")
    now = int(time.time())
    more = []
    for i in range(rows):
        r = list(base[i % len(base)])
        r[at] = now - 3600 - i * 1800
        more.append(r)
    conn.executemany(f"INSERT INTO watch_log ({', '.join(cols)}) VALUES ({', '.join('?' * len(cols))})", more)
    conn.commit()
    n = conn.execute("SELECT count(*) FROM watch_log").fetchone()[0]
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()
    return n


def big(bed, root, rows=40000):
    """A 2.6.0 library with a history of tens of thousands of plays, read back by 2.6.0."""
    app, _ = filled(bed, FROM, root, name="small")
    n = grow(root / "data" / "anibeam.db", rows)
    back = app.drive(fill.read(FROM, "old"), out=bed.out, root=root, name="old-read", timeout=900)
    bed.note(f"{n} plays in the watch log, {(root / 'data' / 'anibeam.db').stat().st_size // 1024} KB")
    return app, fill.the_read(back.values), n


def files_now(data):
    return sorted(p.name for p in data.iterdir() if p.is_file())


@check("update.data.large", on="linux", parts=["update.data"], timeout=2400)
def large(bed):
    """A history of tens of thousands of plays from 2.6.0 is all in this build, and its stats add up the same"""
    root = bed.root()
    data = root / "data"
    _, before, n = big(bed, root)
    snap = fill.snapshot(data, bed.work / "snap")
    started = time.monotonic()
    after = opened(bed, root)
    bed.note(f"the first start with the history took {time.monotonic() - started:.1f} s, reads and pictures included")
    got = sqlite3.connect(data / "stats.db").execute("SELECT count(*) FROM watch_log").fetchone()[0]
    expect(got == n, f"{n} plays in 2.6.0's watch log, {got} in stats.db")
    same(bed, before, after, snap, data)


@check("update.crash.kill", on="linux", parts=["update.crash"], timeout=2400)
def killed(bed):
    """The first start of this build killed again and again at every moment of the move loses nothing, and the next start finishes it"""
    root = bed.root()
    data = root / "data"
    app, before, _ = big(bed, root)
    snap = fill.snapshot(data, bed.work / "snap")
    print_old = fill.digest(data)
    seen = []
    for i, delay in enumerate((0.2, 0.5, 0.8, 1.1, 1.4, 1.7, 2.0, 2.5, 3.0, 4.0, 5.0, 7.0)):
        run = Live(bed.app, fill.read("", f"k{i}"), out=bed.out, root=root, name=f"kill-{i}")
        time.sleep(delay)
        run.kill()
        state = files_now(data)
        seen.append(f"{delay}s: {' '.join(f for f in state if f != 'anibeam.db')}")
        expect(fill.digest(data) == print_old, f"anibeam.db changed when the start was killed after {delay} s")
    bed.note("after each kill: " + " | ".join(seen))
    after = opened(bed, root)
    expect((data / "library.db").exists(), "no library.db after the kills and a full start")
    left = [f for f in files_now(data) if f.endswith((".new", ".new-wal", ".new-journal"))]
    expect(not left, f"a move cut short left {left} behind")
    same(bed, before, after, snap, data)


def late_writes():
    """2.6.0 changes two things, says so, and waits to be killed."""
    return [
        *fill.settle(FROM, 120),
        {"eval": "Door.call('SetScore', {series: Door.call('ListSeries', {tab: 'All', query: 'frieren', sort: 'Alpha',"
                 " direction: 'Asc', reveal_hidden: true}).reply.series[0].id, score: 3.5})"},
        {"eval": "Door.call('SetHidden', {series: Door.call('ListSeries', {tab: 'All', query: 'bebop', sort: 'Alpha',"
                 " direction: 'Asc', reveal_hidden: true}).reply.series[0].id, hidden: true})"},
        {"eval": "'late writes done'"},
        {"wait": 600000},
    ]


def card(read, words):
    for s in read["ListSeries"]["reply"]["series"]:
        if words in s["path"].lower():
            return s
    return {}


@check("update.crash.wal", on=("linux", "macos"), parts=["update.crash", "update.data"], timeout=2400)
def unflushed(bed):
    """What 2.6.0 wrote just before it was killed, still only in its WAL, is in this build"""
    root = bed.root()
    data = root / "data"
    app, _ = filled(bed, FROM, root)
    run = Live(app, late_writes(), out=bed.out, root=root, name="old-killed")
    run.wait_for("late writes done", 300)
    wal = data / "anibeam.db-wal"
    run.kill()
    size = wal.stat().st_size if wal.exists() else 0
    bed.note(f"the WAL held {size} bytes when 2.6.0 was killed")
    if not size:
        raise Blocked("2.6.0 had written its WAL back before it was killed, so nothing was left in one")
    snap = fill.snapshot(data, bed.work / "snap")
    after = opened(bed, root)
    expect(card(after, "frieren").get("my_score") == 3.5, f"the score 2.6.0 gave just before it was killed is {card(after, 'frieren').get('my_score')}, not 3.5")
    # A hidden show leaves the list, so its row says it
    db = sqlite3.connect(f"file:{(data / 'library.db').as_posix()}?mode=ro", uri=True)
    hidden = db.execute("SELECT hidden FROM series WHERE folder_name = 'Cowboy Bebop'").fetchall()
    db.close()
    expect(hidden == [(1,)] and not card(after, "bebop"), f"the show 2.6.0 hid just before it was killed is not hidden: {hidden}")
    rows, counts = fill.compare_rows(snap, data)
    bed.note(f"{sum(k for _, k in counts.values())} of {sum(n for n, _ in counts.values())} rows found as they were")
    rows = [r for r in rows if not fill.provided(r)]
    expect(not rows, "rows differ:\n" + "\n".join(rows[:30]))


@check("update.crash.running", on=("linux", "macos"), parts=["update.crash", "update.data"], timeout=2400)
def both_open(bed):
    """This build started while 2.6.0 still has the library open loses nothing 2.6.0 writes after"""
    root = bed.root()
    data = root / "data"
    app, before = filled(bed, FROM, root)
    steps = [
        *fill.settle(FROM, 120),
        {"eval": "'open and waiting'"},
        {"wait": 45000},
        {"eval": "Door.call('SetScore', {series: Door.call('ListSeries', {tab: 'All', query: 'frieren', sort: 'Alpha',"
                 " direction: 'Asc', reveal_hidden: true}).reply.series[0].id, score: 2.5})", "as": "late"},
        {"eval": "JSON.stringify(vars.late)"},
        {"eval": "'late write done'"},
    ]
    run = Live(app, steps, out=bed.out, root=root, name="old-open")
    run.wait_for("open and waiting", 300)
    started = time.monotonic()
    second = bed.drive(fill.read("", "new-beside"), root=root, name="new-beside", timeout=300, check=False)
    bed.note(f"this build beside 2.6.0: exit {second.code} after {time.monotonic() - started:.1f} s, "
              f"{'a library.db' if (data / 'library.db').exists() else 'no library.db'}; {second.failure or ''}")
    run.wait_for("late write done", 120)
    code = run.end(120)
    bed.note(f"2.6.0 ended with {code}; its late write said {[l for l in run.log().splitlines() if 'DRIVE EVAL' in l][-2:]}")
    after = opened(bed, root, "new-after")
    expect(card(after, "frieren").get("my_score") == 2.5,
           f"2.6.0 scored a show 2.5 while this build had opened the library beside it, and this build now says {card(after, 'frieren').get('my_score')}")


@check("update.readonly", on=("linux", "macos"), parts=["update.crash"], timeout=2400)
def readonly(bed):
    """A data folder that cannot be written loses nothing, says so, and the update finishes once it can"""
    root = bed.root()
    data = root / "data"
    _, before = filled(bed, FROM, root)
    snap = fill.snapshot(data, bed.work / "snap")
    print_old = fill.digest(data)
    modes = {p: p.stat().st_mode for p in [data, *data.iterdir()]}
    for p in data.iterdir():
        p.chmod(0o444 if p.is_file() else 0o555)
    data.chmod(0o555)
    try:
        ran = bed.drive([*fill.settle("v9", 60), {"eval": fill.READ}, {"wait": 1000}, {"shot": "readonly"}], root=root,
                        name="readonly", timeout=300, check=False)
    finally:
        for p, m in modes.items():
            p.chmod(m)
    errors = [l for l in ran.log.splitlines() if "store" in l.lower() or "read-only" in l.lower() or "permission" in l.lower()]
    bed.note(f"read-only: exit {ran.code}, {ran.failure or 'no failure'}; {errors[:3]}")
    expect(fill.digest(data) == print_old, "anibeam.db changed while its folder could not be written")
    reads = [v for v in ran.values if isinstance(v, dict) and "ListSeries" in v]
    if reads and not reads[0]["ListSeries"].get("error"):
        shows = reads[0]["ListSeries"]["reply"]["series"]
        expect(len(shows) == len(before["ListSeries"]["reply"]["series"]),
               f"with the folder read-only the library shows {len(shows)} shows of {len(before['ListSeries']['reply']['series'])}, as if the rest were gone")
    after = opened(bed, root)
    same(bed, before, after, snap, data)
    told(ran, "the data folder could not be written")


# Where each of the failure screen's parts is, and whether it is whole inside the window
PLACES = """(function(){
  var r = {};
  ["start-failed-title", "start-failed-detail", "start-failed-retry", "start-failed-quit"].forEach(function(n){
    var i = control.find(n);
    if (!i) { r[n] = null; return }
    // The line scrolls inside its box: the box is what has to fit
    if (n === "start-failed-detail") i = i.parent.parent;
    var p = i.mapToItem(null, 0, 0);
    r[n] = {y: Math.round(p.y), h: Math.round(i.height), inside: p.y >= 0 && p.y + i.height <= window.height + 0.5};
  });
  return r;
})()"""


def long_detail() -> str:
    """The line a migration that ran out of room gives: its whole SQL, then SQLite's reason."""
    sql = pathlib.Path("crates/foundation/src/store/sql/0001_initial.sql")
    text = sql.read_text("utf-8") if sql.exists() else "CREATE TABLE example (id INTEGER PRIMARY KEY);\n" * 200
    return f"rusqlite_migration error while executing query '{text}': database or disk is full"


@check("update.retry", on="linux", parts=["update.crash"], timeout=2400)
def retry(bed):
    """A window that could not open the library because its folder was read-only opens it with Try again once the folder can be written"""
    root = bed.root()
    data = root / "data"
    _, before = filled(bed, FROM, root)
    shows = len(before["ListSeries"]["reply"]["series"])
    modes = {p: p.stat().st_mode for p in [data, *data.iterdir()]}
    for p in data.iterdir():
        p.chmod(0o444 if p.is_file() else 0o555)
    data.chmod(0o555)
    # A real window on the X server the suite runs under, not offscreen: it stays open
    win = bed.window(root=root, name="retry", env={"QT_QPA_PLATFORM": "xcb"})
    win.start(wait=False)
    try:
        failure = win.until("window.failedToOpen ? Door.failure : false", 120)
        platform_name = win.eval("Qt.platform.pluginName")
        bed.note(f"platform {platform_name}; the window says {failure}")
        expect(platform_name == "xcb", f"the window ran on {platform_name}, not on the X server")
        expect(isinstance(failure, dict) and failure.get("cause") == "start-failed-locked",
               f"a read-only data folder should name the locked folder, the window says {failure}")
        win.shot("retry-failed")
        places = win.eval(PLACES)
        expect(all(v and v["inside"] for v in places.values()), f"part of the failure screen is off the window: {places}")
        # A failure whose line is a whole migration's SQL: the buttons still on screen
        # Cleared first so the screen takes it as a new failure; in one eval, since a window
        # with no failure and no frame makes ctl wait for the frame
        win.eval(f"Door.failure = ({{}}); Door.failure = ({{cause: 'start-failed-full', detail: {json.dumps(long_detail())}}})")
        win.run([{"wait": 500}])
        win.shot("retry-long")
        places = win.eval(PLACES)
        bed.note(f"with a {len(long_detail())} character line: {places}")
        expect(all(v and v["inside"] for v in places.values()),
               f"with a line of {len(long_detail())} characters part of the failure screen is off the window: {places}")
        win.eval(f"Door.failure = ({{}}); Door.failure = ({json.dumps(failure)})")
        # The folder can be written again, and Try again is pressed
        for p, m in modes.items():
            p.chmod(m)
        modes = {}
        win.ctl("click", "start-failed-retry")
        win.until("Door.ready && !!frame.item && !!frame.item.nav", 120)
        got = win.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc", "reveal_hidden": True})
        win.run([{"wait": 1500}])
        win.shot("retry-opened")
        expect(len(got["series"]) == shows, f"after Try again the library shows {len(got['series'])} shows of {shows}")
        expect((data / "library.db").exists(), "after Try again there is no library.db: the update did not finish")
    finally:
        for p, m in modes.items():
            p.chmod(m)
        win.stop()
    warnings = [l for l in win.log().splitlines() if "panicked" in l or "ReferenceError" in l or "TypeError" in l]
    expect(not warnings, "errors in the window's log:\n" + "\n".join(warnings[:10]))


def told(ran, what):
    """Last, after the data is checked: a start that could not open the library showed why."""
    expect(ran.ok or ran.shots, f"{what}, and the window closed (exit {ran.code}) with nothing on screen to say why;"
                                f" only stderr did: {[l for l in ran.log.splitlines() if l.startswith('anibeam:')][:3]}")


def sockets(folder, names):
    """Sockets an old run left are not copied; nothing reads them."""
    return [n for n in names if stat.S_ISSOCK(os.lstat(os.path.join(folder, n)).st_mode)]


@check("update.fulldisk", on="linux", parts=["update.crash"], timeout=2400)
def full_disk(bed):
    """A disk too full for the three new files loses nothing, and the update finishes once there is room"""
    if not shutil.which("mkfs.ext4"):
        raise Blocked("no mkfs.ext4 on this runner")
    image, mount = bed.work / "small.img", bed.work / "small"
    mb = 600
    subprocess.run(["truncate", "-s", f"{mb}M", str(image)], check=True)
    subprocess.run(["mkfs.ext4", "-q", "-m", "0", str(image)], check=True)
    mount.mkdir()
    sudo = lambda *a: subprocess.run(["sudo", "-n", *map(str, a)], capture_output=True, text=True)
    if sudo("mount", "-o", "loop", image, mount).returncode:
        raise Blocked("the small disk could not be mounted")
    try:
        sudo("chown", f"{os.getuid()}:{os.getgid()}", mount)
        # 2.6.0 lives on the small disk from the start, so no path in its data changes
        root = mount / "root"
        data = root / "data"
        _, before, _ = big(bed, root, rows=60000)
        snap = fill.snapshot(data, bed.work / "snap")
        db = (data / "anibeam.db").stat().st_size
        # Fill what is left but a little less than the move needs
        free = shutil.disk_usage(mount).free
        filler = mount / "filler"
        left = max(0, free - db // 3)
        with open(filler, "wb") as f:
            while left > 0:
                left -= f.write(b"\0" * min(left, 1 << 24))
        os.sync()
        bed.note(f"{db // 1024} KB database, {shutil.disk_usage(mount).free // 1024} KB free on a {mb} MB disk")
        print_old = fill.digest(data)
        ran = bed.drive([*fill.settle("v9", 60), {"eval": fill.READ}, {"wait": 1000}, {"shot": "full"}], root=root,
                        name="full", timeout=300, check=False)
        bed.note(f"full disk: exit {ran.code}, {ran.failure or 'no failure'}; files {files_now(data)}")
        expect(fill.digest(data) == print_old, "anibeam.db changed on the full disk")
        expect(not (data / "library.db").exists() or (data / "library.db").stat().st_size > 0,
               "an empty library.db was left on the full disk")
        # Room: the filler gone
        filler.unlink()
        bed.note(f"{shutil.disk_usage(mount).free // 1024} KB free once there is room")
        after = opened(bed, root, "new-room")
        same(bed, before, after, snap, data)
        told(ran, "the disk was full")
    finally:
        sudo("umount", "-l", mount)


@check("update.downgrade", parts=["update.downgrade", "update.data"], timeout=2400)
def downgrade(bed):
    """2.6.0 opens its own data as it was after this build ran, and what it changes then is in this build the next time"""
    root = bed.root()
    data = root / "data"
    app, before = filled(bed, FROM, root)
    opened(bed, root, "new")
    back = fill.the_read(app.drive(fill.read(FROM, "back"), out=bed.out, root=root, name="back-read", timeout=600).values)
    found, _ = fill.compare_reads(before, back)
    expect(not found, "2.6.0 does not find its data as it left it after this build ran:\n" + "\n".join(found[:30]))
    app.drive([*fill.settle(FROM, 60),
               {"eval": "Door.call('SetScore', {series: Door.call('ListSeries', {tab: 'All', query: 'frieren', sort: 'Alpha',"
                        " direction: 'Asc', reveal_hidden: true}).reply.series[0].id, score: 4.5})", "as": "s"},
               {"eval": "!vars.s.error", "expect": True}], out=bed.out, root=root, name="back-change", timeout=300)
    again = opened(bed, root, "again")
    score = card(again, "frieren").get("my_score")
    bed.note(f"the score 2.6.0 gave after going back is {score} in this build the next time")
    expect(score == 4.5, f"2.6.0, gone back to, scored a show 4.5; updating again, this build says {score}: "
                         "what was done in 2.6.0 after the first update is lost")
