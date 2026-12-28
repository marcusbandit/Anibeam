"""What the library and backup suites share: JS helpers for drive steps, invented trees of
files, a drive that goes away and comes back on each system, and a look at AniList."""

import json
import os
import pathlib
import platform
import shutil
import stat
import string
import subprocess
import unicodedata
import urllib.request

from .checks import Blocked, Failed
from .steps import until

# Helpers every library drive starts with, in vars: c (a call that throws on an error), all
# (every card), find (the first card whose title or path holds the words), detail, files
# (what every file in the library reads as, by path), tagged and tap (a real click on an item
# found by a JS test rather than by a fixed name).
JS = r"""
vars.c = function(n, a) { var r = Door.call(n, a || {}); if (r.error) throw new Error(n + ': ' + JSON.stringify(r.error)); return r.reply };
vars.all = function() { return vars.c('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: true}).series };
vars.find = function(w) { w = String(w).toLowerCase(); return vars.all().filter(function(s) { return s.title.toLowerCase().indexOf(w) >= 0 || s.path.toLowerCase().indexOf(w) >= 0 })[0] || null };
vars.id = function(w) { var s = vars.find(w); if (!s) throw new Error('no show holds ' + w); return s.id };
vars.detail = function(id) { return vars.c('GetSeries', {series: id}).detail };
vars.files = function() {
  var out = {};
  vars.all().forEach(function(s) {
    var d = vars.detail(s.id);
    d.episodes.forEach(function(e) { out[e.path] = {series: s.title, sid: s.id, kind: s.kind, film: !!s.film, season: e.season, number: e.number, file: e.file, watched: e.watched, sidecars: e.sidecars.map(function(x) { return x.path }), versions: (e.versions || []).length} });
    d.extras.forEach(function(e) { out[e.path] = {series: s.title, sid: s.id, extra: e.kind, index: e.index, file: e.file, sidecars: e.sidecars.map(function(x) { return x.path })} });
    d.unmatched_files.forEach(function(e) { out[e.path] = {series: s.title, sid: s.id, unread: true, file: e.file} });
  });
  return out };
vars.state = function() { return vars.all().map(function(s) { var d = vars.detail(s.id); return {title: s.title, path: s.path, missing: s.missing, hidden: s.hidden, anilist: s.match_info ? s.match_info.anilist_id : null, confirmed: s.match_info ? s.match_info.confirmed : null, on_disk: s.episodes_on_disk, watched: d.episodes.filter(function(e) { return e.watched }).map(function(e) { return e.number }), list: s.list_status, score: s.my_score, notes: d.notes || null} }) };
vars.has = function(p) { var r = vars.c('Lookup', {path: p}); return r.file !== null && r.file !== undefined };
vars.play = function(file, upto) { var s = vars.c('OpenPlayback', {file: file}).session.session; vars.c('ReportChapters', {session: s, chapters: [], duration: 60}); var p = 0; for (; p <= upto; p += 1) vars.c('Tick', {session: s, position: p, paused: false}); vars.c('ClosePlayback', {session: s, position: p, reason: p >= 59 ? 'Ended' : 'Stopped'}); return true };
vars.watch = function(id, number) { var e = vars.detail(id).episodes.filter(function(x) { return x.number === number })[0]; if (!e) throw new Error('no episode ' + number); return vars.play(e.file, 59) };
vars.sources = function() { return vars.c('ListSources').sources };
vars.walk = function(test) { var stack = [window.contentItem], hits = []; while (stack.length) { var it = stack.pop(); if (!it.visible) continue; try { if (test(it) && driver.item.shown(it)) hits.push(it) } catch (e) {} var k = it.children; for (var i = k.length - 1; i >= 0; i--) stack.push(k[i]) } return hits };
vars.tag = function(test, name) { var hits = vars.walk(test); if (!hits.length) throw new Error('nothing on screen for ' + name); hits[0].objectName = name; return true };
vars.same = function(a, b) { var n = function(p) { return String(p).replace(/\\/g, '/').replace(/^\/private\//, '/').toLowerCase() }; return n(a) === n(b) };
vars.row = function(path) { return function(it) { return it.episode !== undefined && it.episode !== null && vars.same(it.episode.path, path) && String(it).indexOf('EpisodeRow') === 0 } };
vars.reveal = function(name) { var it = driver.item.findItem(name), moved = false; if (!it) return false; for (var p = it.parent; p; p = p.parent) { if (p.contentY === undefined || p.contentHeight === undefined || !(p.contentHeight > p.height)) continue; var y = it.mapToItem(p, 0, it.height / 2).y; if (y < p.height * 0.1 || y > p.height * 0.9) { p.contentY = Math.max(0, Math.min(p.contentHeight - p.height, p.contentY + y - p.height / 2)); moved = true } } return moved };
vars.under = function(name) { var it = driver.item.findItem(name); if (!it) return null; var c = it.mapToItem(null, it.width / 2, it.height / 2), at = window.contentItem, chain = []; while (at) { var q = at.mapFromItem(null, c.x, c.y), k = at.childAt(q.x, q.y); if (!k) break; chain.push(String(k).split('(')[0] + (k.objectName ? '#' + k.objectName : '') + (k.enabled === false ? '!off' : '')); at = k } return {x: c.x, y: c.y, chain: chain} };
vars.fileOf = function(path) { var f = vars.files(); for (var k in f) if (vars.same(k, path)) return f[k].file; return null };
vars.pickOf = function(path) { var r = vars.row(path); return function(it) { if (it.objectName !== 'episode-pick') return false; for (var p = it.parent; p; p = p.parent) if (r(p)) return true; return false } };
true
"""


def seen_first(steps) -> list:
    """Before a click or press on a named item, the list it sits in is scrolled to show it, as a
    person would: a small window (the macOS and Windows runners) has much of a page below the
    fold, and a click there lands on nothing. Clicks by words find only what is on screen."""
    out = []
    for step in steps:
        target = step.get("click", step.get("press")) if isinstance(step, dict) else None
        if isinstance(target, str) and target and " " not in target and target == target.lower() and "-" in target:
            # A scroll glides; the click waits it out only when there was one
            t = json.dumps(target)
            out += [{"eval": f"vars.movedAt = Date.now(); vars.moved = vars.reveal ? vars.reveal({t}) : false;"
                             f" var it = driver.item.findItem({t}), c = it ? it.mapToItem(null, it.width / 2, it.height / 2) : null;"
                             f" ({{moved: vars.moved, x: c ? Math.round(c.x) : null, y: c ? Math.round(c.y) : null, w: window.width, h: window.height}})"},
                    until("!vars.moved || Date.now() - vars.movedAt > 900", 5)]
            # A hand rests on a thing a moment before it clicks; a press 30 ms after the
            # pointer came can be lost while the page is still taking in the move
            if "click" in step:
                out += [{"hover": target}, {"wait": 300}]
        out.append(step)
    return out


def drive(bed, steps, **more):
    """bed.drive, with what `keep` steps kept in `.kept`."""
    from .live import Ran
    ran = bed.drive(seen_first(steps), **more)
    return Ran(ran.code, ran.log, ran.seconds, ran.out)


def prelude() -> dict:
    return {"eval": " ".join(line.strip() for line in JS.strip().splitlines())}


def tagged(test_js: str, name: str) -> list:
    """Steps that wait for an item the JS test picks, give it `name`, and click it."""
    return [until(f"vars.tag({test_js}, {json.dumps(name)})", 20), {"click": name}]


def norm(path: str) -> str:
    """A path as two systems may spell it, for comparing."""
    return os.path.normcase(os.path.normpath(unicodedata.normalize("NFC", str(path))))


def build(root: pathlib.Path, files, clip) -> pathlib.Path:
    """`files` are paths below root; a video gets a real clip, anything else a few invented
    bytes of its own (subtitles, pictures, notes)."""
    for rel in files:
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        if rel.endswith((".mkv", ".mp4")):
            clip(target)
        else:
            target.write_text(f"1\n00:00:01,000 --> 00:00:02,000\n{rel}\n", encoding="utf-8")
    return root


def anilist(bed):
    """Raises Blocked unless public AniList answers, with nobody signed in."""
    body = json.dumps({"query": "{ Media(id: 457) { id } }"}).encode()
    request = urllib.request.Request("https://graphql.anilist.co", data=body,
                                     headers={"Content-Type": "application/json", "Accept": "application/json",
                                              "User-Agent": "anibeam-testbed"})
    try:
        with urllib.request.urlopen(request, timeout=20) as r:
            said = json.loads(r.read())
    except Exception as e:
        raise Blocked(f"AniList did not answer: {e}")
    if (said.get("data") or {}).get("Media", {}).get("id") != 457:
        raise Blocked(f"AniList answered oddly: {str(said)[:300]}")


def copy_root(seed: pathlib.Path, to: pathlib.Path) -> pathlib.Path:
    """A copy of a closed window's --root, without its sockets."""
    def skip(folder, names):
        return [n for n in names if stat.S_ISSOCK(os.lstat(os.path.join(folder, n)).st_mode)]
    if to.exists():
        shutil.rmtree(to)
    shutil.copytree(seed, to, ignore=skip, symlinks=True)
    return to


def run(*args, check=True, timeout=120):
    done = subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=timeout)
    if check and done.returncode:
        raise Blocked(f"{' '.join(map(str, args))} failed: {(done.stdout + done.stderr)[-600:]}")
    return done


class Drive:
    """A drive that can be pulled and plugged back in while Anibeam runs, as a person's own
    drive comes and goes: a loop-mounted ext4 image on Linux, a disk image under /Volumes on a
    Mac, an attached VHD with its own drive letter on Windows. `where` is the folder on it that
    holds the library."""

    def __init__(self, work: pathlib.Path):
        self.work = work
        self.system = platform.system()
        self.letter = None
        self.mnt = work / "drive"
        if self.system == "Linux":
            if not shutil.which("sudo"):
                raise Blocked("no sudo to mount a disk image")
            self.mnt.mkdir(parents=True, exist_ok=True)
            self.image = work / "drive.img"
            run("truncate", "-s", "96M", self.image)
            run("mkfs.ext4", "-q", "-F", self.image)
        elif self.system == "Darwin":
            name = "TBAway" + os.urandom(3).hex()
            self.mnt = pathlib.Path("/Volumes") / name
            self.image = work / "drive.dmg"
            run("hdiutil", "create", "-quiet", "-size", "96m", "-fs", "HFS+", "-volname", name, self.image)
        else:
            used = set(_windows_letters())
            free = [c for c in "PQRSTUVWXYJKLMNO" if c not in used]
            if not free:
                raise Blocked("no free drive letter for the VHD")
            self.letter = free[0] + ":"
            self.image = work / "drive.vhdx"
            self._diskpart(f'create vdisk file="{self.image}" maximum=96 type=expandable', f'select vdisk file="{self.image}"',
                           "attach vdisk", "create partition primary", 'format fs=ntfs label="TBAway" quick',
                           f"assign letter={self.letter[0]}")
            self._wait(True)
            self.plugged = True
            return
        self.plugged = False
        self.plug()
        if self.system == "Linux":
            run("sudo", "-n", "chown", f"{os.getuid()}:{os.getgid()}", self.mnt)

    def _diskpart(self, *lines):
        script = self.work / "diskpart.txt"
        script.write_text("\n".join(lines) + "\n", encoding="ascii")
        done = run("diskpart", "/s", script, check=False, timeout=180)
        if done.returncode:
            raise Blocked(f"diskpart failed: {(done.stdout + done.stderr)[-600:]}")

    def _wait(self, there: bool):
        import time
        deadline = time.monotonic() + 30
        while os.path.exists(str(self.top)) != there:
            if time.monotonic() > deadline:
                raise Blocked(f"{self.top} {'never came' if there else 'never went'}")
            time.sleep(0.25)

    @property
    def top(self) -> pathlib.Path:
        return pathlib.Path(self.letter + "\\") if self.letter else self.mnt

    @property
    def where(self) -> pathlib.Path:
        return self.top / "Anime"

    def plug(self):
        if self.system == "Linux":
            run("sudo", "-n", "mount", "-o", "loop", self.image, self.mnt)
        elif self.system == "Darwin":
            run("hdiutil", "attach", "-quiet", "-nobrowse", self.image)
        else:
            self._diskpart(f'select vdisk file="{self.image}"', "attach vdisk", "select partition 1",
                           f"assign letter={self.letter[0]} noerr")
        self._wait(True)
        self.plugged = True

    def pull(self):
        """As a cable pulled: nothing waits for Anibeam to let go."""
        if self.system == "Linux":
            if run("sudo", "-n", "umount", self.mnt, check=False).returncode:
                run("sudo", "-n", "umount", "-l", self.mnt)
        elif self.system == "Darwin":
            run("hdiutil", "detach", "-quiet", "-force", self.mnt)
        else:
            self._diskpart(f'select vdisk file="{self.image}"', "detach vdisk")
        self.plugged = False
        if self.where.exists():
            raise Failed(f"{self.where} is still there after the drive was pulled")

    def close(self):
        if self.plugged:
            try:
                self.pull()
            except (Blocked, Failed):
                pass


def _windows_letters():
    return [c for c in string.ascii_uppercase if os.path.exists(f"{c}:\\")]
