"""What every downloads check stands on: a library folder, a swarm and a search on loopback,
releases of clips made here, and Anibeam's own qBittorrent kept to this runner."""

import json
import pathlib
import platform
import re
import threading
import time

from . import media, qbt
from .feeds import Feeds, Release
from .checks import Blocked, Failed
from .steps import call, jobs_done, until
from .torrents import Swarm, sha256

PAGE = "frame.item.pageItem"
# What the release list says of the sends that failed, "" for none
FAILED = f"({PAGE}.listEnds.filter(function(e) {{ return !e.ok }}).map(function(e) {{ return (e.text + ' ' + e.detail).trim() }}).join(' '))"


def js(v) -> str:
    return json.dumps(v)


class Bench:
    """With `natural` the app runs as a person starts it, with no --root: a home of its own
    by environment instead, for what Anibeam only does outside a sandbox."""

    def __init__(self, bed, *, tls=None, library=True, natural=False):
        self.bed = bed
        if natural:
            self.root, home = None, bed.work / "home"
            if platform.system() == "Linux":
                self.env = {f"XDG_{k.upper()}_HOME": home / k for k in ("data", "config", "cache", "state")}
                self.data = home / "data" / "anibeam"
            elif platform.system() == "Darwin":
                self.env = {"HOME": home}
                self.data = home / "Library" / "Application Support" / "anibeam"
            else:
                raise Blocked("a run with no --root needs a window that stays open, which Windows has not got")
            for folder in self.env.values():
                folder.mkdir(parents=True, exist_ok=True)
        else:
            self.root, self.env = bed.root(), None
            self.data = self.root / "data"
        self.seed = bed.work / "seed"
        self.seed.mkdir(parents=True, exist_ok=True)
        self.library = bed.work / "library"
        if library:
            self.library.mkdir(parents=True, exist_ok=True)
        self.swarm = Swarm()
        self.feeds = Feeds(tls=tls)
        self.made = 0
        qbt.stop_own()
        qbt.quiet_own(self.data / "qbittorrent")

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def close(self):
        qbt.stop_own()
        self.swarm.close()
        self.feeds.close()

    def file(self, name: str, *, folder: pathlib.Path | None = None, seconds=12) -> pathlib.Path:
        """A clip of its own: every one differs, so a mixed up file shows in its hash."""
        self.made += 1
        target = (folder or self.seed) / name
        return media.clip(target, cache=self.bed.clips, seconds=seconds, tone=200 + 7 * self.made)

    def release(self, title: str, *, files=None, add=True, magnet=False, **more) -> Release:
        """A release named `title`: one clip `<title>.mkv`, or a folder of `files`, seeded."""
        if files:
            folder = self.seed / title
            folder.mkdir(parents=True, exist_ok=True)
            for f in files:
                self.file(f, folder=folder)
            torrent = self.swarm.add(folder)
        else:
            torrent = self.swarm.add(self.file(f"{title}.mkv"))
        r = Release(title, torrent, magnet=magnet, **more)
        self.feeds.know(r)
        if add:
            self.feeds.add(r)
        return r

    def own(self, show: str, names) -> dict:
        """Files the person had before Anibeam downloaded anything: `<library>/<show>/<name>`,
        by path with their sha256."""
        made = {}
        for name in names:
            f = self.file(name, folder=self.library / show)
            made[f.relative_to(self.library).as_posix()] = sha256(f)
        return made

    def client(self) -> "qbt.Api | None":
        """Anibeam's own client as its profile names it, once it has been set up."""
        port = qbt.own_port(self.data / "qbittorrent")
        return qbt.Api(f"http://127.0.0.1:{port}") if port else None

    def later(self, when, then, timeout=600):
        """Runs `then` in a thread of its own once `when` is true: something that happens in
        the world while a drive runs, such as a new episode being posted."""
        def wait():
            end = time.monotonic() + timeout
            while time.monotonic() < end:
                try:
                    if when():
                        then()
                        return
                except OSError:
                    pass
                time.sleep(1)
        threading.Thread(target=wait, daemon=True).start()

    # Drive steps

    def setup(self, *, source=True, library=True, connect=True, timeout=300) -> list:
        steps = []
        if library:
            steps += [call("AddSource", {"path": str(self.library)}, "lib"),
                      {"eval": "vars.lib.error ? JSON.stringify(vars.lib.error) : 'ok'", "expect": "ok"}, jobs_done()]
        if source:
            steps += [call("AddCustomEndpoint", {"name": "Bed RSS", "url": self.feeds.rss_url, "credentials": []}, "src"),
                      {"eval": "vars.src.error ? JSON.stringify(vars.src.error) : 'ok'", "expect": "ok"}]
        if connect:
            steps += self.connect(timeout)
        return steps

    @staticmethod
    def connect(timeout=300) -> list:
        """The Downloads page open with its client answering."""
        return [{"page": "downloads"},
                until(f"{PAGE}.torrentOn === true || ({PAGE}.clientFailed === true && !{PAGE}.connecting)", timeout),
                {"eval": f"{PAGE}.torrentOn ? 'on' : JSON.stringify({PAGE}.status && {PAGE}.status.torrent)", "expect": "on"}]

    @staticmethod
    def search(query: str, timeout=90) -> list:
        """Types the words into the Downloads field and presses Return, as a person does."""
        return [{"eval": f"{PAGE}.clearSearch ? {PAGE}.clearSearch() : 0; 1"},
                {"click": "downloads-search"}, {"key": "Ctrl+A"}, {"type": query}, {"key": "Return"},
                until(f"{PAGE}.searching === false && ({PAGE}.state !== null || {PAGE}.searchError !== '')", timeout),
                {"eval": f"{PAGE}.searchError", "expect": ""}]

    @staticmethod
    def torrents_where(test_js: str, timeout=240) -> dict:
        """Waits until the page's own list of torrents passes `test_js`, a function body over `ts`."""
        return until(f"(function(ts){{ {test_js} }})({PAGE}.torrents || [])", timeout)

    @staticmethod
    def status(name="status") -> dict:
        return keep(name, "Door.call('GetDownloads', {}).reply.status")


# A window with no --root is a first run: the walkthrough opens over everything, and Skip
# setup on its Welcome is what a person in a hurry presses; the Home tour after it goes too
FIRST_RUN = [until("frame.item.onboardingShown === true", 60), {"wait": 500}, {"click": "onboarding-skip-all"},
             until("frame.item.onboardingShown === false", 15), {"wait": 2000},
             {"eval": "(function(){ var t = (driver.item || control.running).findItem('tour-skip');"
                      " if (t) { t.clicked(); return 'tour skipped' } return 'no tour' })()"}, {"wait": 500}]


def keep(name: str, expr: str) -> dict:
    """An eval whose value `kept` (a drive) or `run_kept` (a window) finds again by name."""
    return {"eval": f"{js(name + '=')} + JSON.stringify({expr})", "as": f"kept_{re.sub(r'[^A-Za-z0-9_]', '_', name)}"}


def run_kept(w, steps, timeout=600) -> dict:
    """Runs drive steps in a window that stays open and returns their `keep` values by name."""
    gather = ("(function(){ var o = []; for (var k in vars) if (k.indexOf('kept_') === 0) o.push(vars[k]); return o })()")
    said = window_run(w, list(steps) + [{"eval": gather}], timeout) or []
    return kept(type("Ran", (), {"values": said})())


def window_run(w, steps, timeout=600):
    """`w.run`, and on a failure a picture and what the page held, which ctl does not say."""
    try:
        return w.run(revealed(steps), timeout=timeout)
    except Failed as e:
        seen = ""
        try:
            w.shot(f"{w.name}-failed")
            seen = json.dumps(w.eval(f"(function(){{ var p = {PAGE}; return {{where: control.where(), onboarding: frame.item.onboardingShown,"
                                     " searching: p.searching, error: p.searchError, state: !!p.state, items: p.items ? p.items.length : -1,"
                                     " endpoints: p.endpoints ? p.endpoints.map(function(e) { return e.name }) : null, torrentOn: p.torrentOn} })()", 30))[:800]
        except Exception as more:
            seen = f"(nothing more: {more})"
        raise Failed(f"{e} | then: {seen}") from None


def kept(ran) -> dict:
    """The values of a drive's `keep` steps, by name; a later one of a name wins."""
    out = {}
    for v in ran.values:
        if isinstance(v, str):
            m = re.match(r"^([\w.-]+)=(.*)$", v, re.S)
            if m:
                try:
                    out[m.group(1)] = json.loads(m.group(2))
                except ValueError:
                    out[m.group(1)] = m.group(2)
    return out


def files_under(folder: pathlib.Path) -> dict:
    """Every finished file under `folder`, by its path inside it, with its sha256."""
    return {p.relative_to(folder).as_posix(): sha256(p) for p in sorted(folder.rglob("*"))
            if p.is_file() and not re.search(r"\.(!qB|parts)$", p.name)}


# JS over the library, for drive steps

def series_js(words: str) -> str:
    """The first library show whose title holds the words, or null."""
    args = {"tab": "All", "query": words, "sort": "Alpha", "direction": "Asc", "reveal_hidden": False}
    return f"(Door.call('ListSeries', {js(args)}).reply.series || [])[0] || null"


def episodes_js(words: str) -> str:
    """The episodes on disk of that show: [{file, number, path, watched}], or []."""
    return (f"(function(){{ var s = {series_js(words)}; if (!s) return [];"
            " var d = Door.call('GetSeries', {series: s.id}).reply.detail;"
            " return (d.episodes || []).map(function(e) { return {file: e.file, number: e.number, path: e.path, watched: e.watched} }) })()")


def watch_js(words: str, number: int, seconds: float = 12) -> str:
    """Plays episode `number` to its end the way the player reports it: open, a scrub to the
    credits, closed at the end. Returns what was recorded, or an error."""
    return (f"(function(){{ var es = {episodes_js(words)}.filter(function(e) {{ return e.number === {number} }});"
            f" if (!es.length) return 'no episode {number}';"
            " var o = Door.call('OpenPlayback', {file: es[0].file}); if (o.error) return JSON.stringify(o.error);"
            " var id = o.reply.session.session;"
            f" Door.call('Tick', {{session: id, position: {seconds - 1}, paused: false}});"
            f" var c = Door.call('ClosePlayback', {{session: id, position: {seconds}, reason: 'Ended'}});"
            " if (c.error) return JSON.stringify(c.error);"
            f" var now = {episodes_js(words)}.filter(function(e) {{ return e.number === {number} }});"
            " return now.length && now[0].watched ? 'watched' : 'closed at the end, but not watched' })()")


# Scrolls an item's page until it sits in the middle of the view, as a person scrolls to a
# row below the fold of a small window; an item in the upper three quarters is left alone
SCROLL_TO = ("function(it){ var g = it.mapToItem(null, 0, 0), H = (driver.item || control.running).hostWindow.contentItem.height;"
             # The bottom of a page can sit under a bar of its own (Settings' Save and Discard)
             " if (g.y >= 0 && g.y + it.height <= H * 0.75) return 'in view';"
             " for (var f = it.parent; f; f = f.parent) if (f.contentY !== undefined && f.contentHeight !== undefined && f.contentHeight > f.height && f.height > H / 3) {"
             " var y = it.mapToItem(f.contentItem, 0, 0).y;"
             " f.contentY = Math.max(0, Math.min(y - f.height / 2 + it.height / 2, f.contentHeight - f.height)); return 'scrolled' }"
             " return 'in view' }")


def reveal(name: str) -> list:
    return [{"eval": f"(function(){{ var it = (driver.item || control.running).findItem({js(name)}); return it ? ({SCROLL_TO})(it) : 'none' }})()"},
            {"wait": 600}]


# The summary of a folder scan opens over everything once the scan is through, which can be
# long after the folder was added: a person closes it before the next click
CLOSE_SUMMARY = {"eval": "(function(){ var s = frame.item.scanSummaryPanel; if (!s || !s.visible) return 'no summary';"
                         " s.close(); return 'closed the scan summary' })()"}


def revealed(steps) -> list:
    """The steps with every click on a named item scrolled into view first, and a scan summary
    that opened over the page closed."""
    out = []
    for st in steps:
        if isinstance(st, dict) and "click" in st:
            out.append(CLOSE_SUMMARY)
        name = st.get("click") if isinstance(st, dict) else None
        # A name a step gave (bed-...) was scrolled to when it was given: a view that drops
        # what scrolls out would lose the name
        if isinstance(name, str) and re.fullmatch(r"[a-z0-9]+(-[a-z0-9]+)+", name) and not name.startswith("bed-"):
            out += reveal(name)
        out.append(st)
    return out


def drive(bed, steps, **more):
    """`bed.drive` with clicks scrolled into view, for the small windows of Windows and macOS."""
    return bed.drive(revealed(steps), **more)


# The Activity column folds into a button on a small window: opened like a person opens it
ACTIVITY = [{"eval": f"(function(){{ var p = {PAGE}; if (p.activityShown || p.activityOpen) return 'shown';"
                     " var b = (driver.item || control.running).findItem('activity-open'); if (!b) return 'no button'; b.clicked(); return 'opened' })()"},
            {"wait": 800}]


def tag_js(find: str, name: str) -> str:
    """Gives the item `find` (a JS expression) an objectName, so a click step can press it."""
    return (f"(function(){{ var it = {find}; if (!it) return false; ({SCROLL_TO})(it);"
            f" it = {find}; if (!it) return false; it.objectName = {js(name)}; return true }})()")


def row_button_js(hash_: str, index: int) -> str:
    """The `index`th button of the torrent row showing this hash: 0 Stop or Start, 1 Remove."""
    return ("(function(){ var stack = [(driver.item || control.running).hostWindow.contentItem]; while (stack.length) {"
            " var it = stack.pop(); if (it.torrent && it.torrent.hash === " + js(hash_) + " && it.stop !== undefined) {"
            " var row = null; for (var i = 0; i < it.children.length; i++) if (it.children[i].spacing !== undefined) row = it.children[i];"
            f" if (row) return row.children[{index}]; }}"
            " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()")
