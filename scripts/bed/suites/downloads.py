"""Downloads on the built-in client: set up by itself, a search on loopback, a download whose
hash is compared, and what lands in the library. Nothing leaves the runner but the fetch of
the client itself on Linux, which is what Anibeam does for everyone."""

import json
import subprocess
import time

from kit import check, expect
from kit.dlbench import (drive, run_kept, ACTIVITY, FIRST_RUN, reveal, window_run, PAGE, Bench, episodes_js, files_under, keep, kept, row_button_js, series_js,
                         tag_js, watch_js)
from kit import qbt
from kit.qbt import Api
from kit.steps import call, jobs_done, until
from kit.torrents import sha256

UNIX = ("linux", "macos")


@check("downloads.engine", parts=["downloads.engine"], timeout=1200)
def engine(bed):
    """A fresh install sets up its own torrent client and downloads a release whole"""
    with Bench(bed) as b:
        r = b.release("[Lumen] Mushishi - 01 [1080p]")
        ran = drive(bed, 
            b.setup()
            + [b.status(), {"shot": "engine-01-ready"}]
            + b.search("Mushishi 01")
            + [keep("found", f"{PAGE}.items.length"), {"shot": "engine-02-found"},
               {"click": "downloads-download"},
               b.torrents_where("return ts.some(function(t) { return t.progress >= 1 })", 240),
               {"wait": 1500}, {"shot": "engine-03-done"},
               keep("listed", f"{PAGE}.torrents.map(function(t) {{ return [t.name, t.state, t.progress, t.save_path] }})")],
            root=b.root, name="engine", timeout=900,
        )
        v = kept(ran)
        s = v["status"]
        bed.note(f"client {s['torrent']['version']} at {s['settings']['torrent_url']}, mode {s['settings']['torrent_mode']}")
        expect(s["settings"]["torrent_mode"] == "Managed", f"the client is {s['settings']['torrent_mode']}, not Anibeam's own")
        expect(v["found"] == 1, f"the search found {v['found']} releases, one was published")
        bed.note(f"the page lists {v['listed']}")
        api = Api(s["settings"]["torrent_url"])
        held = api.torrent(r.torrent.hash)
        expect(held is not None, "the client does not hold the torrent Anibeam was asked to download")
        bed.note(f"the client holds it {held['state']}, saved in {held['save_path']}")
        got = files_under(b.library)
        bed.note(f"in the library folder: {sorted(got)}")
        want = sha256(r.torrent.path)
        expect([p for p, h in got.items() if h == want],
               f"no file in the library folder has the published clip's sha256 {want[:12]}: {got}")
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


def hashes(b) -> dict:
    return files_under(b.library)


def lands(b, r, where: str = ""):
    """The release's clip is in the library folder byte for byte."""
    want = sha256(r.torrent.path)
    got = hashes(b)
    hit = [p for p, h in got.items() if h == want and p.startswith(where)]
    expect(hit, f"{r.title}: no file under {where or 'the library'} has its sha256 {want[:12]}; there are {got}")
    return hit[0]


@check("downloads.library", parts=["downloads.library"], timeout=1200)
def library(bed):
    """A finished download shows up in the library by itself, matched, with no scan asked for"""
    with Bench(bed) as b:
        r = b.release("[Lumen] Dungeon Meshi - 01 [1080p]")
        ran = drive(bed, 
            b.setup()
            + b.search("Dungeon Meshi 01")
            + [{"click": "downloads-download"},
               b.torrents_where("return ts.some(function(t) { return t.progress >= 1 })", 240),
               keep("jobs_after_download", "Door.call('ListJobs', {}).reply.jobs.map(function(j) { return j.kind || j.label || j })"),
               until(f"(function(){{ var s = {series_js('Dungeon Meshi')}; return !!s && {episodes_js('Dungeon Meshi')}.length > 0 }})()", 180),
               until(f"(function(){{ var s = {series_js('Dungeon Meshi')}; return !!s && !!s.match_info && !!s.poster }})()", 240),
               keep("show", series_js("Dungeon Meshi")),
               keep("episodes", episodes_js("Dungeon Meshi")),
               {"page": "library", "shot": "library-01-library", "settle": 1500},
               {"eval": f"frame.item.go('series', {{id: {series_js('Dungeon Meshi')}.id}}); true"},
               until("(driver.item || control.running).pageReady('series')", 30), {"wait": 1500}, {"shot": "library-02-series"}],
            root=b.root, name="library", timeout=900,
        )
        v = kept(ran)
        show = v["show"]
        bed.note(f"{show['title']}: match {json.dumps(show.get('match_info'))[:200]}, {len(v['episodes'])} episode on disk")
        expect([e for e in v["episodes"] if e["number"] == 1], f"episode 1 is not on the show's page: {v['episodes']}")
        lands(b, r, "Dungeon Meshi/")
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


def slow_steps(b, slow, fast):
    return (b.setup()
            + b.search("Mushishi")
            + [keep("found", f"{PAGE}.items.length"),
               {"click": "downloads-download"},
               b.torrents_where(f"var t = ts.filter(function(t) {{ return t.hash === '{slow.torrent.hash}' }})[0];"
                                " return t && t.progress > 0.03 && t.progress < 0.9", 180),
               b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{fast.torrent.hash}' && t.progress >= 1 }})", 180)])


def progress_js(h):
    return f"(({PAGE}.torrents || []).filter(function(t) {{ return t.hash === '{h}' }})[0] || {{progress: -1}}).progress"


@check("downloads.manage", parts=["downloads.manage"], timeout=1500)
def manage(bed):
    """A download stops, goes on, and is removed with its files, from the page"""
    with Bench(bed) as b:
        fast = b.release("[Lumen] Mushishi - 01 [1080p]")
        slow = b.release("[Lumen] Mushishi - 02 [1080p]")
        b.swarm.rate(slow.torrent, 30_000)
        h = slow.torrent.hash
        ran = drive(bed, 
            slow_steps(b, slow, fast)
            + [b.status(), {"eval": f"{PAGE}.clearSearch(); true"}, {"wait": 800},
               # The Downloaded lens of the page, where the show's card sits
               until("(driver.item || control.running).findItem('downloads-lens') !== null", 15),
               {"eval": "(driver.item || control.running).findItem('downloads-lens').picked(3); true"}, {"wait": 800},
               until("!!((driver.item || control.running).findItem('show-card') || (driver.item || control.running).findItem('show-row'))", 30),
               {"eval": tag_js("(driver.item || control.running).findItem('show-card') || (driver.item || control.running).findItem('show-row')", "bed-show"), "expect": True},
               {"click": "bed-show"},
               until(f"{PAGE}.detail !== null", 15), {"wait": 1000},
               {"eval": tag_js(row_button_js(h, 0), "bed-stop"), "expect": True},
               {"shot": "manage-01-downloading"},
               {"click": "bed-stop"},
               b.torrents_where(f"var t = ts.filter(function(t) {{ return t.hash === '{h}' }})[0]; return t && /^(paused|stopped)/.test(t.state)", 30),
               keep("stopped_at", progress_js(h)), {"wait": 8000}, keep("still_at", progress_js(h)),
               {"eval": progress_js(h), "as": "still_n"},
               {"shot": "manage-02-stopped"},
               # The row is drawn again once it stops: its Start button is found afresh
               {"eval": tag_js(row_button_js(h, 0), "bed-start"), "expect": True},
               {"click": "bed-start"},
               until(f"!/^(paused|stopped)/.test((({PAGE}.torrents || []).filter(function(t) {{ return t.hash === '{h}' }})[0] || {{}}).state || 'paused')", 30),
               until(f"{progress_js(h)} > vars.still_n + 0.005", 60),
               keep("went_on_to", progress_js(h)), {"shot": "manage-03-going-on"},
               {"eval": tag_js(row_button_js(h, 1), "bed-remove"), "expect": True},
               {"click": "bed-remove"}, until("(driver.item || control.running).findItem('remove-sheet-confirm') !== null", 10),
               {"shot": "manage-04-remove-sheet"},
               keep("files_tick", "(function(){ var f = (driver.item || control.running).findItem('remove-sheet-files'); return f ? String(f.checked) : 'none' })()"),
               {"click": "remove-sheet-files"}, {"wait": 300},
               keep("files_ticked", "(function(){ var f = (driver.item || control.running).findItem('remove-sheet-files'); return f ? String(f.checked) : 'none' })()"),
               {"shot": "manage-04b-files-ticked"}]
            + [{"click": "remove-sheet-confirm"},
               b.torrents_where(f"return !ts.some(function(t) {{ return t.hash === '{h}' }})", 60),
               {"wait": 1500}, {"shot": "manage-05-removed"}],
            root=b.root, name="manage", timeout=1200,
        )
        v = kept(ran)
        bed.note(f"stopped at {v['stopped_at']:.2f}, 8 s later {v['still_at']:.2f}, after Start {v['went_on_to']:.2f}; files tick {v['files_tick']} then {v['files_ticked']}")
        expect(v["files_ticked"] == "true", f"the remove sheet's files tick reads {v['files_ticked']} after a click")
        expect(abs(v["still_at"] - v["stopped_at"]) < 0.01, f"a stopped download moved on from {v['stopped_at']} to {v['still_at']}")
        expect(v["went_on_to"] > v["still_at"], f"Start did not move it on: {v['still_at']} then {v['went_on_to']}")
        api = Api(v["status"]["settings"]["torrent_url"])
        expect(api.torrent(h) is None, "the removed download is still in the client")
        got = hashes(b)
        # qBittorrent deletes the files after the torrent leaves its list: half a minute for it
        end = time.monotonic() + 30
        while (left := [x.name for x in b.library.rglob("*Mushishi - 02*")]) and time.monotonic() < end:
            time.sleep(1)
        expect(not left, f"the removed download's files are still in the library: {left}")
        lands(b, fast, "Mushishi/")
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


def magnet_steps(b, link_typed: str | None, r) -> list:
    """The magnet in the Downloads field (typed, or already there from a link), the library
    show picked from its rows with Return, and the download to its end."""
    steps = []
    if link_typed:
        steps += [{"click": "downloads-search"}, {"key": "Ctrl+A"}, {"type": link_typed}]
    steps += [until(f"{PAGE}.magnetMode === true && {PAGE}.magnetOk === true", 30),
              until(f"{PAGE}.suggestRows.length > 0", 30), {"wait": 600},
              keep("read", f"{PAGE}.magnet"),
              keep("rows", f"{PAGE}.suggestRows.map(function(r) {{ return r.lib ? 'library ' + r.lib.title : r.ani ? 'anilist ' + r.ani.title : 'film' }})"),
              {"shot": "magnet-01-rows"},
              {"click": "downloads-search"}, {"key": "Return"},
              b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{r.torrent.hash}' && t.progress >= 1 }})", 240),
              {"wait": 1000}, {"shot": "magnet-02-done"}]
    return steps


@check("downloads.replace", on=UNIX, parts=["downloads.manage"], timeout=1200)
def replace(bed):
    """A better release of an episode replaces the one in the library once it has finished"""
    # The old file goes in the pass Anibeam keeps still in any --root or --drive run
    with Bench(bed, natural=True) as b:
        old = b.release("[Lumen] Mushishi - 01 [1080p]")
        better = b.release("[Kumo] Mushishi - 01 [1080p] v2", add=False)
        series = f"({series_js('Mushishi')}).id"
        with bed.window(name="window", env=b.env) as w:
            v = run_kept(w, FIRST_RUN + b.setup() + b.search("Mushishi")
                         + [{"click": "downloads-download"},
                            b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{old.torrent.hash}' && t.progress >= 1 }})", 180),
                            until(f"{episodes_js('Mushishi')}.length === 1", 120),
                            {"eval": "Door.call('DownloadReleasesWith', {items: [{title: " + json.dumps(better.title)
                                     + ", link: " + json.dumps(b.feeds.link(better)) + "}], name: 'Mushishi', options: {series: "
                                     + series + ", replace: [{item: 0, episodes: [1]}], provider: 'Bed RSS'}})", "as": "asked"},
                            keep("asked", "vars.asked"),
                            b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{better.torrent.hash}' && t.progress >= 1 }})", 180),
                            b.torrents_where(f"return !ts.some(function(t) {{ return t.hash === '{old.torrent.hash}' }})", 120),
                            until(f"{episodes_js('Mushishi')}.filter(function(e) {{ return e.number === 1 && e.path.indexOf('Kumo') >= 0 }}).length === 1", 120),
                            keep("episodes", episodes_js("Mushishi"))], 900)
            w.shot("replace-01-done")
        bed.note(f"asked {v['asked']}; then the library has {v['episodes']}")
        lands(b, better, "Mushishi/")
        got = hashes(b)
        expect(not [p for p, x in got.items() if x == sha256(old.torrent.path)], f"the replaced episode's old file is still there: {sorted(got)}")


@check("downloads.magnet", parts=["downloads.magnet"], timeout=1500)
def magnet(bed):
    """A magnet link pasted into Downloads, and one the app is opened with, download into the show"""
    with Bench(bed) as b:
        own = b.own("Mushishi", ["Mushishi - 01.mkv"])
        pasted = b.release("[Lumen] Mushishi - 02 [1080p]", add=False, magnet=True)
        linked = b.release("[Lumen] Mushishi - 03 [1080p]", add=False, magnet=True)
        ran = drive(bed, b.setup() + magnet_steps(b, pasted.torrent.magnet(pasted.title), pasted),
                        root=b.root, name="pasted", timeout=900)
        v = kept(ran)
        bed.note(f"pasted: read as {v['read']}, rows {v['rows']}")
        expect(v["read"]["hash"] == pasted.torrent.hash, f"the magnet was read as {v['read']}")
        lands(b, pasted, "Mushishi/")
        # Opened with the link, the way the system's magnet handler starts the app
        opened = [until("(driver.item || control.running).pageReady('downloads')", 30), until(f"{PAGE}.torrentOn === true", 180)]
        ran = drive(bed, opened + magnet_steps(b, None, linked), root=b.root, name="linked", timeout=900,
                        args=[linked.torrent.magnet(linked.title)])
        bed.note(f"linked: rows {kept(ran)['rows']}")
        lands(b, linked, "Mushishi/")
        now = hashes(b)
        expect(all(now.get(p) == h for p, h in own.items()), f"the person's own file changed or went: {own} now {now}")


@check("downloads.magnet.handover", on=UNIX, parts=["downloads.magnet"], timeout=900)
def magnet_handover(bed):
    """A magnet link opened while the app runs goes to the open window's Downloads and downloads"""
    with Bench(bed) as b:
        b.own("Mushishi", ["Mushishi - 01.mkv"])
        r = b.release("[Lumen] Mushishi - 04 [1080p]", add=False, magnet=True)
        with bed.window(root=b.root, name="window") as w:
            w.run(b.setup(), timeout=400)
            w.run([{"page": "home"}, {"wait": 500}])
            second = bed.app.run("--root", b.root, r.torrent.magnet(r.title), timeout=60, check=False)
            bed.note(f"the second start exited {second.returncode}")
            expect(second.returncode == 0, f"the link never reached the open window; the second start said: {(second.stderr + second.stdout).strip()[-400:]}")
            window_run(w, [until("(driver.item || control.running).pageReady('downloads')", 20)] + magnet_steps(b, None, r), 400)
            w.shot("handover-done")
        lands(b, r, "Mushishi/")


@check("downloads.follow", parts=["downloads.follow"], timeout=1500)
def follow(bed):
    """A show followed from a search gets its next episode by itself when it is posted"""
    with Bench(bed) as b:
        old = [b.release(f"[Lumen] Cowboy Bebop - {n:02d} [1080p]", published=time.time() - 3600 * (3 - n)) for n in (1, 2)]
        new = b.release("[Lumen] Cowboy Bebop - 03 [1080p]", add=False)
        posted = []

        def subscribed():
            api = b.client()
            return api is not None and len(api.rules()) > 0

        def post():
            time.sleep(5)
            b.feeds.add(new)
            posted.append(time.monotonic())

        b.later(subscribed, post)
        ran = drive(bed, 
            b.setup()
            + b.search("Cowboy Bebop")
            + [keep("found", f"{PAGE}.items.length"), {"shot": "follow-01-found"},
               {"click": "downloads-subscribe"},
               until(f"{PAGE}.acting === false && ({PAGE}.actionError !== '' || {PAGE}.rules.length > 0)", 60),
               keep("action_error", f"{PAGE}.actionError"), {"wait": 1500}, {"shot": "follow-02-subscribed"},
               keep("rules", f"{PAGE}.rules"),
               b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{new.torrent.hash}' && t.progress >= 1 }})", 300),
               keep("torrents", f"{PAGE}.torrents.map(function(t) {{ return t.name }})"),
               {"wait": 1000}, {"shot": "follow-03-new-episode"}],
            root=b.root, name="follow", timeout=1200,
        )
        v = kept(ran)
        expect(v["action_error"] == "", f"subscribing said: {v['action_error']}")
        bed.note(f"rules {json.dumps(v['rules'])[:600]}")
        bed.note(f"the client took {v['torrents']}")
        expect(posted, "episode 3 was never posted: the client never showed a rule")
        lands(b, new, "Cowboy Bebop/")


def roll_bench(b):
    """The person's own episodes 1 and 2, and releases of 3 to 8 on the feed."""
    own = b.own("Mushishi", ["Mushishi - 01.mkv", "Mushishi - 02.mkv"])
    rel = {n: b.release(f"[Lumen] Mushishi - {n:02d} [1080p]") for n in range(3, 9)}
    return own, rel


ROLL = {"big": True, "ahead": 2, "over": 3, "delete_watched": True, "keep_watched": 0}
HELD = ("(function(ts){ return ts.filter(function(t) { return t.name.indexOf('Mushishi') >= 0 })"
        ".map(function(t) { return t.name + ' ' + t.progress.toFixed(2) }) })(" + PAGE + ".torrents || [])")


def roll_done(b, rel, ns, timeout=240):
    return b.torrents_where("var want = " + json.dumps([rel[n].torrent.hash for n in ns])
                            + "; return want.every(function(h) { return ts.some(function(t) { return t.hash === h && t.progress >= 1 }) })", timeout)


def roll_start(b, rel) -> list:
    """Rolling on, 2 ahead, and the 6 releases found and downloaded from the page."""
    return (b.setup()
            + [call("SetRollingSettings", {"rolling": ROLL}, "rolled"), keep("rolling", "vars.rolled")]
            + b.search("Mushishi")
            + [keep("found", f"{PAGE}.items.length"), {"click": "downloads-download"},
               roll_done(b, rel, [3, 4]), {"wait": 8000}, keep("first", HELD)])


def own_kept(b, own):
    now = hashes(b)
    for path, h in own.items():
        expect(now.get(path) == h, f"BLOCKER: the person's own {path} was pruned or changed; the folder holds {sorted(now)}")
    return now


def nothing_past(b, ns):
    names = sorted(t["name"] for t in b.client().torrents())
    expect(not [x for x in names if any(f" - {n:02d} " in x for n in ns)], f"the roll fetched past its window: {names}")
    return names


@check("downloads.rolling", parts=["downloads.rolling"], timeout=1500)
def rolling(bed):
    """A long download takes only a few episodes ahead, and two more when asked"""
    with Bench(bed) as b:
        own, rel = roll_bench(b)
        ran = drive(bed, 
            roll_start(b, rel) + [{"shot": "rolling-01-two-ahead"},
                                  *ACTIVITY, until("(driver.item || control.running).findItem('roll-more') !== null"
                                                    " && (driver.item || control.running).findItem('roll-more').enabled", 30),
                                  # The finished episodes are scanned in, and a scan summary can open
                                  # over the page: let the scan end first so the click is not lost
                                  jobs_done(), {"wait": 1000}, {"click": "roll-more"},
                                  until("(frame.item.pageItem.torrents || []).filter(function(t) { return t.name.indexOf('Mushishi') >= 0 }).length > 2", 30),
                                  {"shot": "rolling-01b-asked-more"},
                                  roll_done(b, rel, [3, 4, 5, 6]), {"wait": 8000}, keep("more", HELD),
                                  {"shot": "rolling-02-two-more"}],
            root=b.root, name="rolling", timeout=1200,
        )
        v = kept(ran)
        bed.note(f"found {v['found']}; held at first {v['first']}; after Get more {v['more']}")
        expect(v["found"] == 6, f"the search found {v['found']} of the 6 episodes posted")
        expect(len(v["first"]) == 2, f"with 2 ahead the client was given {v['first']}")
        expect(len(v["more"]) == 4, f"after asking for 2 more the client holds {v['more']}")
        own_kept(b, own)
        bed.note(f"the client holds {nothing_past(b, [7, 8])}")


@check("downloads.rolling.watch", on=UNIX, parts=["downloads.rolling"], timeout=1500)
def rolling_watch(bed):
    """Watching moves a rolling download on by itself and prunes only the watched episodes it downloaded"""
    # Anibeam keeps rolling still in any --root or --drive run, so this one is a window as a
    # person opens it, in a home of its own
    with Bench(bed, natural=True) as b:
        own, rel = roll_bench(b)
        with bed.window(name="window", env=b.env) as w:
            window_run(w, FIRST_RUN + roll_start(b, rel), 600)
            first = w.eval(HELD)
            w.shot("rolling-watch-01-two-ahead")
            watched = [w.eval(watch_js("Mushishi", n)) for n in (1, 2, 3)]
            bed.note(f"held at first {first}; watched 1 to 3: {watched}")
            for n, said in zip((1, 2, 3), watched):
                expect(said == "watched", f"episode {n} could not be played to its end: {said}")
            window_run(w, [roll_done(b, rel, [4, 5])], 300)
            said = w.eval(watch_js("Mushishi", 4))
            expect(said == "watched", f"episode 4 could not be played to its end: {said}")
            window_run(w, [roll_done(b, rel, [5, 6]),
                   b.torrents_where(f"return !ts.some(function(t) {{ return t.hash === '{rel[3].torrent.hash}' }})", 120),
                   {"wait": 8000}], 400)
            after = w.eval(HELD)
            w.shot("rolling-watch-02-moved-on")
        bed.note(f"then {after}")
        expect(len(first) == 2, f"with 2 ahead the client was given {first}")
        now = own_kept(b, own)
        expect(not [p for p, x in now.items() if x == sha256(rel[3].torrent.path)], f"watched episode 3, which the roll downloaded, is still on disk: {sorted(now)}")
        for n in (4, 5, 6):
            lands(b, rel[n], "Mushishi/")
        bed.note(f"the client holds {nothing_past(b, [7, 8])}; on disk {sorted(now)}")


@check("downloads.restart", on=UNIX, parts=["downloads.manage"], timeout=1500)
def restart(bed):
    """Downloads keep their state across a quit, a kill -9 of the app and a kill -9 of its client"""
    with Bench(bed) as b:
        a = b.release("[Lumen] Mushishi - 05 [1080p]")
        c = b.release("[Lumen] Mushishi - 06 [1080p]")
        for r in (a, c):
            b.swarm.rate(r.torrent, 25_000)
        items = [{"title": r.title, "link": b.feeds.link(r)} for r in (a, c)]
        state = lambda r: f"(({PAGE}.torrents || []).filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0] || {{state: 'gone', progress: -1}})"
        with bed.window(root=b.root, name="first") as w:
            w.run(b.setup(), timeout=400)
            w.call("DownloadReleases", {"items": items, "name": "Mushishi"})
            w.run([b.torrents_where(f"return {state(a)}.progress > 0.05 && {state(c)}.progress > 0.05", 120)])
            w.call("ControlTorrents", {"hashes": [a.torrent.hash], "action": "Stop"})
            w.run([b.torrents_where(f"return /^(paused|stopped)/.test({state(a)}.state)", 30)])
            w.shot("restart-01-before-quit")
        api = b.client()
        expect(api and api.up(), "Anibeam's own client stopped when the app quit; it is meant to keep downloading")
        at = api.torrent(c.torrent.hash)["progress"]
        time.sleep(6)
        expect(api.torrent(c.torrent.hash)["progress"] > at, "the download did not go on while the app was closed")
        with bed.window(root=b.root, name="second") as w:
            w.run(Bench.connect(), timeout=120)
            w.run([b.torrents_where(f"return {state(a)}.progress >= 0 && {state(c)}.progress >= 0"
                                    f" && !/^(checking|moving|unknown|allocating)/.test({state(a)}.state)", 120)])
            kept_a = w.eval(f"{state(a)}.state")
            w.shot("restart-02-after-quit")
            expect(kept_a.startswith(("paused", "stopped")), f"the stopped download came back {kept_a} after a restart")
            w.kill()
        killed = subprocess.run(["pkill", "-9", "-f", qbt.OWN_PATTERN])
        bed.note(f"killed the app with SIGKILL, then its client (pkill {killed.returncode})")
        time.sleep(2)
        with bed.window(root=b.root, name="third") as w:
            w.run(Bench.connect(), timeout=180)
            # A client killed mid-write first checks its pieces again: judged once that is over
            w.run([b.torrents_where(f"return {state(a)}.progress >= 0 && {state(c)}.progress >= 0"
                                    f" && !/^(checking|moving|unknown|allocating)/.test({state(a)}.state)", 180)])
            w.shot("restart-03-after-kills")
            after_a = w.eval(f"{state(a)}.state")
            bed.note(f"after both kills the stopped one is {after_a}")
            w.call("ControlTorrents", {"hashes": [a.torrent.hash], "action": "Start"})
            for r in (a, c):
                b.swarm.rate(r.torrent, None)
            w.run([b.torrents_where(f"return {state(a)}.progress >= 1 && {state(c)}.progress >= 1", 300)])
            w.shot("restart-04-finished")
        for r in (a, c):
            lands(b, r, "Mushishi/")
        expect(after_a.startswith(("paused", "stopped")), f"the stopped download came back {after_a} after the kills")
