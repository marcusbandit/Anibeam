"""Drive steps around the player page: open an episode, wait on it without failing the run,
park on a second and take its picture, and read back what each step measured by its tag."""

import json
import os
import pathlib
import subprocess
import threading
import time

from .checks import Failed
from .steps import call, jobs_done

P = "frame.item.pageItem"
# What the page says about itself, one object
STATE = (
    f"({{t: {P}.timePos, d: {P}.duration, paused: {P}.paused, loaded: {P}.loaded, aid: {P}.aid, sid: {P}.sid,"
    f" speed: {P}.speed, file: {P}.session ? {P}.session.file : -1, chrome: {P}.chromeVisible,"
    f" subDelay: {P}.subDelay, audioDelay: {P}.audioDelay, volume: {P}.volume, aspect: {P}.pictureAspect}})"
)


def seed(folder) -> list:
    """Adds the folder and waits until the scan is done. Nothing is matched: the shows are
    invented, and AniSkip and the trackers stay out of it."""
    return [
        call("AddSource", {"path": str(folder)}, "added"),
        {"eval": "vars.added.error === undefined || vars.added.error === null", "expect": True},
        jobs_done(),
        # The "Folder added" summary comes up once the first scan settles, over whatever page
        # is open by then; it is closed here so it never covers a picture that is read.
        *waitfor("Object.keys(frame.item.firstScans).length === 0", 15, "scans-settled"),
        {"eval": "var sp = frame.item.scanSummaryPanel; if (sp && sp.visible) sp.close(); true"},
    ]


def files(words: str, as_: str) -> dict:
    """vars[as_]: the files of the first show whose title holds the words, by episode number."""
    args = {"query": words, "sort": "Alpha", "direction": "Asc", "reveal_hidden": False}
    # A show watched to its end has moved from All to Watched
    js = (
        f"(function(){{ var a = function(tab) {{ var q = {json.dumps(args)}; q.tab = tab; return Door.call('ListSeries', q).reply.series[0] }};"
        " var s = a('All') || a('Watched');"
        " var d = Door.call('GetSeries', {series: s.id}).reply.detail;"
        " var all = d.episodes.concat(d.unmatched_files || []);"
        " all.sort(function(a, b) { return a.number - b.number });"
        " return all.map(function(e) { return e.file }) })()"
    )
    return {"eval": js, "as": as_}


def tag(name: str, js: str) -> dict:
    """An eval whose value comes back under its name: see `tagged`."""
    return {"eval": f"({{tag: {json.dumps(name)}, v: ({js})}})"}


def tagged(values) -> dict:
    return {v["tag"]: v.get("v") for v in values if isinstance(v, dict) and "tag" in v}


def waitfor(js: str, seconds: float, name: str) -> list:
    """Waits for the JS to be truthy, at most `seconds`, and never fails the run: whether it
    came is the value under `name`."""
    key = f"vars.until_{name.replace('-', '_')}"
    return [
        {"eval": f"{key} = Date.now() + {int(seconds * 1000)}; true"},
        {"until": f"(function(){{ try {{ return !!({js}) }} catch (e) {{ return false }} }})() || Date.now() > {key}",
         "timeout": int(seconds * 1000) + 5000},
        tag(name, f"(function(){{ try {{ return !!({js}) }} catch (e) {{ return false }} }})()"),
    ]


def open_file(var: str, name: str = "opened", seconds: float = 30, **props) -> list:
    """Opens the player on vars[var] and waits for its file to be loaded."""
    extra = "".join(f", {k}: {json.dumps(v)}" for k, v in props.items())
    return [
        {"eval": f"frame.item.go('player', {{file: {var}{extra}}}); true"},
        *waitfor(f"{P} && {P}.loaded === true && {P}.duration > 0", seconds, name),
    ]


def park(at: float, name: str) -> list:
    """Paused on `at` seconds with the chrome away, then a picture called `name`, and the
    position it was taken at under the same name."""
    return [
        {"eval": f"if (!{P}.paused) {P}.togglePause(); {P}.seekTo({at}); true"},
        *waitfor(f"{P}.paused && !{P}.seeking && Math.abs({P}.timePos - {at}) < 0.25", 10, f"{name}-landed"),
        {"wait": 400},
        {"eval": f"{P}.chromeVisible = false; true"},
        {"wait": 350},
        {"shot": name},
        tag(name, STATE),
        mpv_frame(name),
        *again(name),
    ]


def mpv_frame(name: str) -> dict:
    """mpv's own picture of the frame it has, `<name>-mpv.png`: what was decoded, before
    anything is drawn in the window."""
    return {"eval": f"{P}.video.commandBlocking(['screenshot-to-file', Shell.driveOut + '/{name}-mpv.png', 'video']); true"}


# A window drawn on the CPU (Linux under Xvfb, the Mac runners) is now and then caught with
# the video half drawn or not yet drawn; 2.6.0 does the same there, and Windows never. Each
# picture that is read comes with two more taken a moment later, each with its own state.
AGAIN = 2


def again(name: str) -> list:
    steps = []
    for k in range(2, AGAIN + 2):
        steps += [{"wait": 500}, {"shot": f"{name}~{k}"}, tag(f"{name}~{k}", STATE)]
    return steps


def shot_here(name: str, hide=True) -> list:
    """A picture of what is on screen now, and the page's state with it."""
    steps = [{"eval": f"{P}.chromeVisible = false; true"}, {"wait": 350}] if hide else []
    return steps + [{"shot": name}, tag(name, STATE), mpv_frame(name), *again(name)]


class Running:
    """A drive run left going in the background, to be killed in the middle like a crash."""

    def __init__(self, app, steps, out: pathlib.Path, root, name, env=None):
        out.mkdir(parents=True, exist_ok=True)
        script = out / f"{name}.json"
        script.write_text(json.dumps(steps, indent=1), encoding="utf-8")
        self.logpath = out / f"{name}.log"
        self.lines = []
        self.process = subprocess.Popen(
            [str(app.exe), "--root", str(root), "--drive", str(script), "--out", str(out), "--width", "1600",
             "--height", "1000"],
            env=app.env(env), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
            text=True, encoding="utf-8", errors="replace",
        )
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _read(self):
        for line in self.process.stdout:
            self.lines.append(line.rstrip("\n"))

    def wait_for(self, words: str, timeout: float):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if any(words in line for line in self.lines):
                return True
            if self.process.poll() is not None:
                time.sleep(0.5)
                return any(words in line for line in self.lines)
            time.sleep(0.1)
        return False

    def kill(self):
        """No warning and no cleanup, as a crash or a power cut: SIGKILL, TerminateProcess."""
        self.process.kill()
        self.process.wait()
        self.reader.join(5)
        self.logpath.write_text("\n".join(self.lines), encoding="utf-8")

    def values(self):
        out = []
        for line in self.lines:
            if "DRIVE EVAL" in line:
                rest = line.split("DRIVE EVAL", 1)[1].lstrip(": ")
                try:
                    out.append(json.loads(rest))
                except ValueError:
                    out.append(rest)
        return out


def need(ok, what, done=None):
    if not ok:
        raise Failed(what + (f"\n{done}" if done else ""))


__all__ = ["P", "STATE", "Running", "files", "need", "open_file", "park", "seed", "shot_here", "tag", "tagged",
           "waitfor", "os"]
