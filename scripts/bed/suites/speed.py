"""How fast the app opens with a thousand shows, and what an idle window costs, each beside
2.6.0 on the same runner. Its own suite: the two take most of twenty minutes."""

import json
import pathlib
import platform
import re
import sqlite3
import statistics
import subprocess
import time

from kit import call, check, expect
from kit import media
from kit.scene import skip_onboarding
from kit.older import release, this_appimage

OLD = "v2.6.0"
PAGES = ["library", "home", "airing", "stats", "metadata", "downloads", "settings"]
STARTUP = re.compile(r"startup\s+([\d.]+) ms\s+(.+)")


def thousand(bed) -> pathlib.Path:
    """A thousand show folders, each with one tiny real clip: what a scan reads is all there,
    at a size a runner holds."""
    folder = bed.work.parent / "thousand"
    if not (folder / "Example Show 1000").exists():
        for n in range(1, 1001):
            media.clip(folder / f"Example Show {n:04d}" / f"Example Show {n:04d} - 01.mkv", cache=bed.clips, seconds=1, size="160x90")
    return folder


def tree_of(pid: int) -> list:
    """The process and its children, for an AppImage whose AppRun starts the binary."""
    out = [pid]
    try:
        kids = subprocess.run(["pgrep", "-P", str(pid)], capture_output=True, text=True).stdout.split()
    except OSError:
        kids = []
    for k in kids:
        out += tree_of(int(k))
    return out


def breakdown(pid: int) -> dict:
    """Resident MB per process name in the tree, Linux only: which of them holds the memory."""
    out = {}
    if platform.system() != "Linux":
        return out
    for p in tree_of(pid):
        try:
            name = pathlib.Path(f"/proc/{p}/comm").read_text().strip()
            for line in pathlib.Path(f"/proc/{p}/status").read_text().splitlines():
                if line.startswith("VmRSS:"):
                    out[name] = round(out.get(name, 0) + int(line.split()[1]) / 1024, 1)
        except (OSError, IndexError, ValueError):
            pass
    return out


def sample(pid: int):
    """Resident memory in MB and processor seconds used so far, over the process tree."""
    rss = cpu = 0.0
    if platform.system() == "Linux":
        tick = 100.0
        for p in tree_of(pid):
            try:
                stat = pathlib.Path(f"/proc/{p}/stat").read_text().rsplit(")", 1)[1].split()
                cpu += (int(stat[11]) + int(stat[12])) / tick
                for line in pathlib.Path(f"/proc/{p}/status").read_text().splitlines():
                    if line.startswith("VmRSS:"):
                        rss += int(line.split()[1]) / 1024
            except (OSError, IndexError, ValueError):
                pass
        return rss, cpu
    for p in tree_of(pid):
        said = subprocess.run(["ps", "-o", "rss=,time=", "-p", str(p)], capture_output=True, text=True).stdout.split()
        if len(said) == 2:
            rss += int(said[0]) / 1024
            parts = [float(x) for x in said[1].replace("-", ":").split(":")]
            secs = 0.0
            for x in parts:
                secs = secs * 60 + x
            cpu += secs
    return rss, cpu


def measure(bed, app, root, label):
    """Three starts on a root that holds the library: until the first page is painted, the
    page open times, and the memory after every page was opened once."""
    starts, opens, memory = [], {p: [] for p in PAGES}, []
    for n in range(3):
        with app.window(out=bed.out, root=root, name=f"{label}-{n}", env={"ANIBEAM_TIMING": "1"}) as w:
            w.until("frame.item && frame.item.nav && frame.item.nav.current", 120)
            skip_onboarding(w)
            grew = {"start": round(sample(w.process.pid)[0])}
            for p in PAGES:
                ms = w.run([{"eval": f"vars.t0 = Date.now(); frame.item.go({json.dumps(p)}, {{}}); true"},
                            {"until": f"(driver.item || control.running).pageReady({json.dumps(p)})", "timeout": 60000},
                            {"eval": "Date.now() - vars.t0"}], timeout=90)
                opens[p].append(ms)
                grew[p] = round(sample(w.process.pid)[0])
            w.run([{"wait": 2000}])
            memory.append(sample(w.process.pid)[0])
            bed.note(f"{label} start {n}: memory by process {breakdown(w.process.pid)}; MB after each page {grew}; the app's own count {w.eval('Dev.memory()')}")
            if n == 0:
                w.shot(f"{label}-library-page")
        log = (bed.out / f"{label}-{n}.log").read_text("utf-8", "replace")
        marks = {m.group(2).strip(): float(m.group(1)) for m in STARTUP.finditer(log)}
        painted = marks.get("first page painted")
        if painted is not None:
            starts.append(painted)
        else:
            bed.note(f"{label} start {n}: no 'first page painted' mark; marks {list(marks)[:8]}")
    return {
        "start_ms": statistics.median(starts) if starts else None,
        "open_ms": {p: statistics.median(v) for p, v in opens.items()},
        "memory_mb": round(statistics.median(memory), 1),
    }


def seed(bed, app, root, folder):
    # AniList is asked for one show at a time, at the speed it allows: forty minutes for a
    # thousand invented names. That match starts some seconds after a show is found, and again
    # at every start while shows are owed one. So it is stopped here until none has begun for
    # ten seconds, and the shows are then marked as looked up with nothing found
    scanned = ("(function() { var jobs = Door.call('ListJobs', {}).reply.jobs; jobs.forEach(function(j) {"
               " if (j.kind === 'AutoMatch') Door.call('CancelJob', {job: j.id}) });"
               " if (jobs.length || !vars.calm) { vars.calm = Date.now(); return false }"
               " return Date.now() - vars.calm > 10000 })()")
    app.drive([call("AddSource", {"path": str(folder)}, "added"), {"eval": "!vars.added.error", "expect": True},
               {"until": scanned, "timeout": 900000},
               {"eval": "Door.call('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: false}).reply.series.length"}],
              out=bed.out, root=root, name=f"seed-{root.name}", timeout=1200)
    # 2.6.0 kept one anibeam.db, this build has a library.db
    file = next(f for name in ("library.db", "anibeam.db") for f in pathlib.Path(root).rglob(name))
    db = sqlite3.connect(file)
    with db:
        db.execute("UPDATE series SET attempted_at = ?, attempt_version = 3 WHERE provider IS NULL", (int(time.time()),))
    db.close()


@check("frame.speed", on=("linux",), parts=["frame.speed"], timeout=1500)
def speed(bed):
    """With a thousand shows the app paints its first page, opens every page and holds memory no worse than 2.6.0 on the same runner"""
    folder = thousand(bed)
    new, old = this_appimage(bed), release(bed, OLD)
    results = {}
    for label, app in (("this", new), ("2.6.0", old)):
        root = bed.root(f"root-{label}")
        started = time.monotonic()
        seed(bed, app, root, folder)
        bed.note(f"{label}: the scan of 1000 shows took {time.monotonic() - started:.0f} s")
        results[label] = measure(bed, app, root, label)
    (bed.out / "speed.json").write_text(json.dumps(results, indent=1), encoding="utf-8")
    a, b = results["this"], results["2.6.0"]
    bed.note(f"first page painted: {a['start_ms']} ms, 2.6.0 {b['start_ms']} ms")
    bed.note("page opens (ms): " + ", ".join(f"{p} {a['open_ms'][p]:.0f}/{b['open_ms'][p]:.0f}" for p in PAGES))
    bed.note(f"memory: {a['memory_mb']} MB, 2.6.0 {b['memory_mb']} MB")
    worse = []
    if a["start_ms"] and b["start_ms"] and a["start_ms"] > b["start_ms"] * 1.25 + 150:
        worse.append(f"first page painted after {a['start_ms']:.0f} ms, 2.6.0 after {b['start_ms']:.0f} ms")
    for p in PAGES:
        x, y = a["open_ms"][p], b["open_ms"][p]
        if x > y * 1.5 + 100:
            worse.append(f"{p} opens in {x:.0f} ms, 2.6.0 in {y:.0f} ms")
        if x > 2000:
            worse.append(f"{p} takes {x:.0f} ms to open")
    if a["memory_mb"] > b["memory_mb"] * 1.25 + 30:
        worse.append(f"{a['memory_mb']} MB held, 2.6.0 {b['memory_mb']} MB")
    expect(a["start_ms"] is not None, "this build printed no start-up marks under ANIBEAM_TIMING=1")
    expect(not worse, "slower or heavier than 2.6.0 with a thousand shows:\n" + "\n".join(worse))


@check("frame.idle", on=("linux", "macos"), parts=["frame.idle"], timeout=1200)
def idle(bed):
    """An idle window on Home uses next to no processor and does not grow over ten minutes, beside 2.6.0 doing the same"""
    lib = bed.library(shows={"Alex Example Adventures": 2, "Example Street Stories": 2})
    if bed.platform == "linux":
        apps = {"this": this_appimage(bed), "2.6.0": release(bed, OLD)}
    else:
        apps = {"this": bed.app, "2.6.0": release(bed, OLD)}
    windows, rows = {}, {k: [] for k in apps}
    try:
        for label, app in apps.items():
            root = bed.root(f"idle-{label}")
            seed(bed, app, root, lib)
            w = app.window(out=bed.out, root=root, name=f"idle-{label}")
            w.start()
            windows[label] = w
            w.until("frame.item && frame.item.nav && frame.item.nav.current", 120)
            skip_onboarding(w)
            w.run([{"eval": "frame.item.go('home', {}); true"}, {"until": "(driver.item || control.running).pageReady('home')", "timeout": 30000}])
        # Settle a minute, then ten minutes of samples every 15 s. Nobody touches either window.
        time.sleep(60)
        first = {k: sample(w.process.pid) for k, w in windows.items()}
        for _ in range(40):
            time.sleep(15)
            for k, w in windows.items():
                if w.process.poll() is not None:
                    raise AssertionError(f"{k} closed while idle")
                rows[k].append(sample(w.process.pid))
        for k, w in windows.items():
            w.shot(f"idle-{k}")
    finally:
        for w in windows.values():
            try:
                w.stop()
            except Exception:
                pass
    (bed.out / "idle.json").write_text(json.dumps({"first": first, "rows": rows}, indent=1), encoding="utf-8")
    out = {}
    for k in apps:
        rss0, cpu0 = first[k]
        rss1, cpu1 = rows[k][-1]
        out[k] = {"cpu_pct": round(100 * (cpu1 - cpu0) / 600, 2), "rss_start": round(rss0), "rss_end": round(rss1),
                  "rss_peak": round(max(r for r, _ in rows[k]))}
        bed.note(f"{k}: {out[k]['cpu_pct']} % of one core over ten minutes, memory {out[k]['rss_start']} -> {out[k]['rss_end']} MB (peak {out[k]['rss_peak']})")
    a, b = out["this"], out["2.6.0"]
    expect(a["cpu_pct"] < 3, f"an idle window used {a['cpu_pct']} % of a core over ten minutes")
    expect(a["cpu_pct"] <= b["cpu_pct"] * 1.5 + 0.5, f"idle, this build used {a['cpu_pct']} % of a core and 2.6.0 {b['cpu_pct']} %")
    expect(a["rss_end"] - a["rss_start"] < 40, f"an idle window grew from {a['rss_start']} MB to {a['rss_end']} MB in ten minutes")
