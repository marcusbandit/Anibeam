"""Watch together on one machine: a relay of either kind, and members, each its own window,
root and library, driven through the app's own room code (apps/desktop/qml/room/Room.qml)."""

import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request

from .checks import Blocked, Failed
from .steps import call, jobs_done
from .tools import Process, free_port, quiet, tool, wait_port

# A show AniList knows, so every member's copy is matched to the same id: a room finds the
# episode in a member's library by that id.
SHOW = "Sousou no Frieren"
EPISODES = 3
SECONDS = 150


def seed_steps(folder):
    return [
        call("AddSource", {"path": str(folder)}, "added"),
        {"eval": "vars.added.error === undefined || vars.added.error === null", "expect": True},
        jobs_done(),
        call("AutoMatch"),
        jobs_done(300),
    ]


def anilist_up() -> bool:
    req = urllib.request.Request(
        "https://graphql.anilist.co",
        data=b'{"query":"{Media(search:\\"Sousou no Frieren\\",type:ANIME){id}}"}',
        headers={"Content-Type": "application/json", "Accept": "application/json"})
    for _ in range(3):
        try:
            with urllib.request.urlopen(req, timeout=20) as r:
                return r.status == 200
        except urllib.error.HTTPError as e:
            if e.code < 500 and e.code != 429:
                return True
        except Exception:  # noqa: BLE001
            pass
        time.sleep(5)
    return False


def parallel(fns):
    """Runs the functions at once and returns their results in order; the first error is raised."""
    out, errors = [None] * len(fns), []

    def one(i, fn):
        try:
            out[i] = fn()
        except BaseException as e:  # noqa: BLE001
            errors.append(e)

    threads = [threading.Thread(target=one, args=(i, fn), daemon=True) for i, fn in enumerate(fns)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if errors:
        raise errors[0]
    return out


class NativeRelay:
    """anibeam-relay, which keeps its rooms in memory."""

    kind = "native"

    def __init__(self, bed):
        # The tools job builds it for Linux; elsewhere it is built here
        self.exe = tool(bed, "anibeam-relay") if bed.platform == "linux" else built_relay(bed)
        self.port = free_port()
        self.url = f"http://127.0.0.1:{self.port}"
        self.proc = Process([self.exe, "--listen", f"127.0.0.1:{self.port}"], bed.out / "relay.log")

    def start(self):
        self.proc.start()
        wait_port(self.port, process=self.proc.process)
        return self

    def kill(self):
        self.proc.kill()

    def stop(self):
        self.proc.stop()

    def health(self) -> bool:
        try:
            with urllib.request.urlopen(self.url + "/health", timeout=5) as r:
                return r.status == 200
        except Exception:
            return False


class WorkerRelay:
    """The Cloudflare Worker relay under `wrangler dev --local`: Durable Objects kept on disk,
    no Cloudflare account. The tools job builds it with worker-build."""

    kind = "worker"
    WRANGLER = "wrangler@4.161.0"

    def __init__(self, bed):
        built = tool(bed, "worker") / "build"
        if not (built / "index.js").exists():
            raise Blocked("the tools job left no built Worker")
        if not shutil.which("npx"):
            raise Blocked("this runner has no node to run wrangler with")
        self.dir = bed.work / "worker"
        shutil.copytree(built, self.dir / "build", dirs_exist_ok=True)
        # The repository's config without the custom domain and the build command: the build
        # is done, and a local run serves no domain
        text = (bed.repo / "relay/worker/wrangler.toml").read_text("utf-8")
        text = re.sub(r"(?m)^routes = .*\n", "", text)
        text = re.sub(r"(?ms)^\[build\]\n.*?(?=^\[)", "", text)
        (self.dir / "wrangler.toml").write_text(text, encoding="utf-8")
        self.port = free_port()
        self.url = f"http://127.0.0.1:{self.port}"
        self.state = bed.work / "worker-state"
        self.log = bed.out / "wrangler.log"
        self.proc = None

    def start(self, timeout=240):
        self.proc = Process(
            ["npx", "--yes", self.WRANGLER, "dev", "--local", "--ip", "127.0.0.1", "--port", self.port,
             "--persist-to", self.state, "--show-interactive-dev-session=false"],
            self.log, env={"WRANGLER_SEND_METRICS": "false", "CI": "1"}, cwd=self.dir, group=True,
        ).start()
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if not self.proc.alive():
                raise Failed(f"wrangler dev ended:\n{self.proc.log()[-2000:]}")
            if self.health():
                return self
            time.sleep(1)
        raise Failed(f"wrangler dev did not answer /health in {timeout} s:\n{self.proc.log()[-2000:]}")

    def health(self) -> bool:
        try:
            with urllib.request.urlopen(self.url + "/health", timeout=5) as r:
                return r.status == 200
        except Exception:
            return False

    def kill(self):
        # npx starts node, which starts workerd: the whole group goes. It is a group of its
        # own; the check's group holds the runner's step
        if self.proc and self.proc.process:
            try:
                os.killpg(self.proc.process.pid, 9)
            except (ProcessLookupError, PermissionError):
                pass
            self.proc.kill()
        subprocess.run(["pkill", "-9", "-f", "--", f"wrangler.* --port {self.port}"], check=False)
        subprocess.run(["pkill", "-9", "-f", "--", "workerd serve"], check=False)

    def stop(self):
        self.kill()


class Member:
    """One person in a room: a window with a root of its own."""

    def __init__(self, bed, name, root, size=(1280, 800)):
        self.bed, self.name, self.root = bed, name, root
        self.w = bed.window(root=root, name=f"window-{name.lower()}", size=size)

    def start(self):
        self.w.start(timeout=90)
        quiet(self.w)
        return self

    def js(self, src, timeout=60):
        return self.w.eval(src, timeout)

    def until(self, src, timeout=30, what=""):
        try:
            return self.w.until(src, timeout)
        except Failed as e:
            raise Failed(f"{self.name}: {what or src} did not happen in {timeout} s ({e})")

    def setup(self, relay_url, name=None):
        """The local relay, then the name. Each setPrefs writes the whole preferences as the
        window last heard them, so the name waits until the relay is heard, or it would put
        the live relay back."""
        self.relay_url = relay_url
        if self.js(f"frame.item.room.setRelay({json.dumps(relay_url)})") is not True:
            raise Failed(f"{self.name}: the relay was not taken: {self.js('frame.item.room.error')}")
        self.until(f"Door.preferences.room_relay === {json.dumps(relay_url)}", 10, "the relay setting landing")
        if self.js(f"frame.item.room.setName({json.dumps(name or self.name)})") is not True:
            raise Failed(f"{self.name}: the name was not taken: {self.js('frame.item.room.error')}")
        self.until(f"Door.preferences.room_name === {json.dumps(name or self.name)}", 10, "the name landing")
        self.local()

    def local(self):
        """Never a room on the live relay: the check stops first."""
        relay = self.js("Door.preferences.room_relay")
        if relay != getattr(self, "relay_url", None) or not str(relay).startswith("http://127.0.0.1:"):
            raise Failed(f"{self.name}: the relay setting is {relay!r}, not the check's own; stopped before any room")

    def episodes(self):
        """The file id of each episode, by number."""
        listed = self.w.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc",
                                            "reveal_hidden": False})["series"]
        if not listed:
            return {}
        detail = self.w.call("GetSeries", {"series": listed[0]["id"]})["detail"]
        return {int(e["number"]): e["file"] for e in detail["episodes"]}

    def matched(self):
        listed = self.w.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc",
                                            "reveal_hidden": False})["series"]
        return bool(listed) and bool(listed[0].get("match_info"))

    def open(self, file):
        self.js(f"frame.item.go('player', {{file: {int(file)}}}); true")
        self.until("(control.running || driver.item).pageReady('player') && frame.item.pageItem.loaded === true "
                   "&& frame.item.pageItem.duration > 100", 60, "the player opening")

    def create(self):
        self.local()
        self.js("frame.item.room.create(frame.item.pageItem.session.session); true")
        self.until("frame.item.room.inRoom === true", 30, "the room starting")
        return self.js("frame.item.room.info.code")

    def join(self, code, timeout=60):
        self.local()
        self.js(f"frame.item.room.join({json.dumps(code)}); true")
        self.until("frame.item.room.inRoom === true", 30, "joining")
        self.until("(control.running || driver.item).pageReady('player') && frame.item.pageItem.loaded === true "
                   "&& frame.item.pageItem.roomed === true", timeout, "the player opening in the room")

    def state(self):
        """Where this player is, read in one go with this machine's clock."""
        return self.js(
            "(function(){ var p = (control.running || driver.item).pageReady('player') ? frame.item.pageItem : null;"
            " var r = frame.item.room;"
            " return { t: Date.now(), pos: p ? p.timePos : null, paused: p ? p.paused : null,"
            " roomed: p ? p.roomed : false, inRoom: r.inRoom, code: r.inRoom ? r.info.code : '',"
            " connected: r.inRoom ? r.info.connected : false, detached: r.inRoom ? r.info.detached : false,"
            " members: r.inRoom ? r.info.members.map(function(m){ return m.name + ':' + m.ready }) : [],"
            " error: r.error } })()"
        )

    def shot(self, name):
        try:
            self.js("if ((control.running || driver.item).pageReady('player')) frame.item.pageItem.showChrome(); true")
        except Failed:
            pass
        return self.w.shot(name)

    def stop(self):
        self.w.stop()

    def kill(self):
        self.w.kill()


def spread(members, samples=3, gap=1.0):
    """How far each member's player is from the first one's, in seconds, worst of a few
    readings taken at once. Each reading carries its own clock, so the playing ones are
    moved to one moment before they are compared."""
    worst = {}
    readings = []
    for _ in range(samples):
        got = parallel([m.state for m in members])
        readings.append(got)
        t0 = got[0]["t"]
        for m, s in zip(members, got):
            if s["pos"] is None:
                raise Failed(f"{m.name} has no player open: {s}")
        for m, s in zip(members[1:], got[1:]):
            moved = lambda r: r["pos"] - (0 if r["paused"] else (r["t"] - t0) / 1000)  # noqa: E731
            d = abs(moved(s) - moved(got[0]))
            worst[m.name] = max(worst.get(m.name, 0), d)
        time.sleep(gap)
    return worst, readings


def make_library(bed, name="library", episodes=EPISODES):
    folder = bed.work / name
    for n in range(1, episodes + 1):
        bed.clip(folder / SHOW / f"{SHOW} - {n:02d}.mkv", seconds=SECONDS, size="320x180")
    return folder


def tidy(fn):
    """Stops the clients a check's roots started, however the check ends."""
    import functools

    @functools.wraps(fn)
    def run(bed):
        try:
            return fn(bed)
        finally:
            stop_clients(bed.work)
    return run


def stop_clients(*roots):
    """The qBittorrent each root's window starts outlives the window, as it does for a person.
    A check stops the ones it started, so they do not eat the next check's CPU."""
    if sys.platform == "win32":
        # No pkill: the check's own clients are the only ones on the runner
        if roots:
            subprocess.run(["taskkill", "/F", "/T", "/IM", "qbittorrent-nox.exe"], capture_output=True, check=False)
        return
    for r in roots:
        subprocess.run(["pkill", "-f", f"qbittorrent-nox.*{r}"], check=False)


def seeded_roots(bed, names, library, empty=()):
    """One matched root, copied for every member: each copy then has the same show under the
    same AniList id, with no second match against AniList. Names in `empty` get a root with
    nothing in its library."""
    if not anilist_up():
        raise Blocked("AniList does not answer, and a room needs the show matched")
    template = bed.root("template")
    listing = call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc", "reveal_hidden": False})
    # Matched, however the jobs say it (an older build lists its jobs another way)
    matched = {"until": "(function(){ var s = Door.call('ListSeries', {tab: 'All', query: '', sort: 'Alpha',"
                        " direction: 'Asc', reveal_hidden: false}).reply.series; return s.length > 0 && !!s[0].match_info })()",
               "timeout": 300000}
    if bed.platform == "windows":
        listed = bed.drive([*seed_steps(library), matched, listing], root=template, name="template",
                           timeout=900, check=False).values[-1]
        listed = (listed.get("reply") or {}).get("series", []) if isinstance(listed, dict) else []
    else:
        w = bed.window(root=template, name="window-template")
        with w:
            quiet(w)
            w.run([*seed_steps(library), matched], timeout=700)
            listed = w.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc",
                                           "reveal_hidden": False})["series"]
    if not listed or not listed[0].get("match_info"):
        raise Failed(f"the show was not matched on AniList: {json.dumps(listed)[:600]}")
    bed.note(f"matched {listed[0]['title']!r}, AniList {listed[0]['match_info']}"[:300])
    stop_clients(template)
    roots = {}
    for n in names:
        if n in empty:
            roots[n] = bed.root(f"root-{n.lower()}")
            continue
        target = bed.work / f"root-{n.lower()}"
        shutil.copytree(template, target, ignore=shutil.ignore_patterns("*.sock", "*.lock", "qbittorrent", "ipc-socket"))
        roots[n] = target
    return roots


# ---- A room between windows driven apart (bed.drive), for Windows, which has no ctl

class Board:
    """A noticeboard on loopback: one window's drive leaves a word, the other's reads it."""

    def __init__(self):
        import http.server

        words = self.words = {}

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_POST(self):
                n = int(self.headers.get("Content-Length") or 0)
                words[self.path.strip("/")] = self.rfile.read(n).decode()
                self.send_response(200)
                self.end_headers()

            def do_GET(self):
                v = words.get(self.path.strip("/"))
                self.send_response(200 if v is not None else 404)
                self.end_headers()
                if v is not None:
                    self.wfile.write(v.encode())

        self.port = free_port()
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", self.port), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.port}"

    def say(self, key, js_value):
        """Steps that leave the value of the JS under `key`, and wait until it is there, so a
        drive that ends next does not take the word with it."""
        return [{"eval": f"(function(){{ var x = new XMLHttpRequest(); x.onreadystatechange = function() {{"
                         f" if (x.readyState === 4) vars.said_{key} = x.status }};"
                         f" x.open('POST', '{self.url}/{key}'); x.send(String({js_value})); return true }})()"},
                {"until": f"vars.said_{key} === 200", "timeout": 10000}]

    def hear(self, key, timeout=300):
        """A step that waits until `key` is on the board, then has it in vars.<key>."""
        return {"until": f"(function(){{ if (vars.{key} !== undefined) return true;"
                         f" if (!vars.asking_{key}) {{ vars.asking_{key} = true; var x = new XMLHttpRequest();"
                         f" x.onreadystatechange = function() {{ if (x.readyState === 4) {{ vars.asking_{key} = false;"
                         f" if (x.status === 200) vars.{key} = x.responseText }} }};"
                         f" x.open('GET', '{self.url}/{key}'); x.send() }} return false }})()",
                "timeout": int(timeout * 1000)}

    def stop(self):
        self.server.shutdown()


SAMPLE = ("JSON.stringify({ t: Date.now(), pos: frame.item.pageItem.timePos, paused: frame.item.pageItem.paused,"
          " members: frame.item.room.inRoom ? frame.item.room.info.members.length : 0 })")
FIRST_FILE = ("(function(){ var s = Door.call('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc',"
              " reveal_hidden: false}).reply.series; var e = Door.call('GetSeries', {series: s[0].id}).reply.detail"
              ".episodes.filter(function(e){ return e.number === 1 }); return e[0].file })()")
PLAYER_UP = ("(control.running || driver.item).pageReady('player') && frame.item.pageItem.loaded === true"
             " && frame.item.pageItem.duration > 100")


def setup_steps(relay_url, name):
    """As Member.setup: the relay, heard, then the name, then a stop unless it is the local relay."""
    url = json.dumps(relay_url)
    return [{"eval": QUIET_JS},
            {"eval": f"frame.item.room.setRelay({url})", "expect": True},
            {"until": f"Door.preferences.room_relay === {url}", "timeout": 10000},
            {"eval": f"frame.item.room.setName({json.dumps(name)})", "expect": True},
            {"until": f"Door.preferences.room_name === {json.dumps(name)}", "timeout": 10000},
            {"eval": f"Door.preferences.room_relay === {url} && Door.preferences.room_relay.indexOf('http://127.0.0.1:') === 0",
             "expect": True}]


QUIET_JS = ("(function(){ var o = frame.item.onboardingPanel; if (o && o.visible) { o.visible = false;"
            " frame.item.escapeStack.pop(o) } return true })()")


def samples(n, prefix):
    out = []
    for i in range(n):
        out += [{"wait": 1000}, {"eval": f"'{prefix} ' + {SAMPLE}"}]
    return out


def host_steps(board, relay_url):
    return setup_steps(relay_url, "Ada") + [
        {"eval": FIRST_FILE, "as": "file"},
        {"eval": "frame.item.go('player', {file: vars.file}); true"},
        {"until": PLAYER_UP, "timeout": 60000},
        {"eval": "if (!frame.item.pageItem.paused) frame.item.pageItem.togglePause(); true"},
        {"until": "frame.item.pageItem.paused === true"},
        {"eval": "frame.item.room.create(frame.item.pageItem.session.session); true"},
        {"until": "frame.item.room.inRoom === true", "timeout": 30000},
        *board.say("code", "frame.item.room.info.code"),
        {"until": "frame.item.room.info.members.length === 2 && frame.item.room.info.members"
                  ".every(function(m) { return m.ready === 'Ready' })", "timeout": 180000},
        {"eval": "frame.item.pageItem.seekTo(30); true"},
        {"until": "Math.abs(frame.item.pageItem.timePos - 30) < 0.5", "timeout": 10000},
        {"wait": 1500},
        {"eval": "frame.item.pageItem.togglePause(); true"},
        {"until": "frame.item.pageItem.paused === false"},
        *samples(16, "HOST"),
        {"eval": "frame.item.pageItem.showChrome(); true"},
        {"shot": "host-playing"},
        {"eval": "frame.item.pageItem.togglePause(); true"},
        {"until": "frame.item.pageItem.paused === true"},
        {"wait": 2000},
        *samples(2, "HOST"),
        board.hear("bye", 120),
        {"until": "frame.item.room.info.members.length === 1", "timeout": 15000},
        {"shot": "host-alone"},
        {"eval": "frame.item.room.leave(); true"},
    ]


def member_steps(board, relay_url):
    return setup_steps(relay_url, "Grace") + [
        board.hear("code", 600),
        {"eval": "frame.item.room.join(vars.code); true"},
        {"until": "frame.item.room.inRoom === true", "timeout": 30000},
        {"until": PLAYER_UP + " && frame.item.pageItem.roomed === true", "timeout": 60000},
        {"until": "frame.item.pageItem.paused === false", "timeout": 120000},
        *samples(14, "MEMBER"),
        {"eval": "frame.item.pageItem.showChrome(); true"},
        {"shot": "member-playing"},
        {"until": "frame.item.pageItem.paused === true", "timeout": 30000},
        {"wait": 2000},
        *samples(2, "MEMBER"),
        {"eval": "frame.item.room.leave(); true"},
        {"until": "frame.item.room.inRoom === false", "timeout": 10000},
        *board.say("bye", "'bye'"),
    ]


def apart(host_values, member_values, settle=6.0):
    """How far the member's readings are from the host's, in seconds: playing once it has
    played `settle` seconds (as the Linux checks wait before they measure), in its first
    seconds of play, and paused. The host's line is the median of its readings' offsets from
    the clock, so one late reading of its position does not move it."""
    def read(values, tag):
        return [json.loads(v[len(tag) + 1:]) for v in values if isinstance(v, str) and v.startswith(tag + " ")]
    hs, ms = read(host_values, "HOST"), read(member_values, "MEMBER")
    hp = sorted(h["pos"] - h["t"] / 1000 for h in hs if not h["paused"])
    mp = [m for m in ms if not m["paused"]]
    if not hp or not mp:
        return None, hs, ms
    # Paused means paused after playing: a reading from before play is another position
    host_played = max(h["t"] for h in hs if not h["paused"])
    hz = sorted(h["pos"] for h in hs if h["paused"] and h["t"] > host_played)
    mz = [m for m in ms if m["paused"] and m["t"] > mp[-1]["t"]]
    line = hp[len(hp) // 2]
    first = mp[0]["t"]
    off = [(m["t"] - first, abs(m["pos"] - (line + m["t"] / 1000))) for m in mp]
    worst = {"playing": max((d for t, d in off if t >= settle * 1000), default=None),
             "first seconds": max((d for t, d in off if t < settle * 1000), default=0.0),
             "paused": max((abs(m["pos"] - hz[len(hz) // 2]) for m in mz), default=None) if hz else None}
    return worst, hs, ms


def built_relay(bed):
    """anibeam-relay built from this checkout, where the tools job does not reach."""
    exe = bed.repo / "target" / "release" / ("anibeam-relay.exe" if bed.platform == "windows" else "anibeam-relay")
    if not exe.exists():
        started = time.monotonic()
        cmd = ["cargo", "build", "--release", "--locked", "-p", "anibeam-relay"]
        try:
            done = subprocess.run(cmd, cwd=bed.repo, capture_output=True, text=True, timeout=1500)
        except (OSError, subprocess.TimeoutExpired) as e:
            raise Blocked(f"building anibeam-relay here failed: {e}") from e
        if done.returncode:
            raise Blocked(f"building anibeam-relay here failed: {(done.stdout + done.stderr)[-1500:]}")
        bed.note(f"anibeam-relay built from the checkout in {time.monotonic() - started:.0f} s")
    return exe
