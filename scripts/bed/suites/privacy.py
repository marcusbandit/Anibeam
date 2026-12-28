"""What Anibeam keeps and sends about a person: the usage log, secrets, privacy mode, and every
host a session talks to."""

import getpass
import json
import os
import pathlib
import re
import shutil
import socket
import subprocess
import time

from kit import Blocked, call, check, expect, jobs_done, until
from kit.scene import skip_onboarding, tap
from suites.pages import seed

PERSON = "Alex Example"
EMAIL = "alex.example@example.com"
PHONE = "+45 5550 1234"
SHOW = "Alex Example Private Diary"
FOLDER = "Alex Example Home"


def personal_library(bed):
    lib = bed.work / FOLDER / EMAIL
    for n in (1, 2):
        bed.clip(lib / SHOW / f"{SHOW} - {n:02d}.mkv")
    bed.clip(lib / "Mushishi" / "Mushishi - 01.mkv")
    return lib


def files_holding(folder: pathlib.Path, needles) -> dict:
    """Every file under the folder that holds any of the needles, byte for byte, with which."""
    found = {}
    raw = [(n, n.encode("utf-8")) for n in needles if n]
    for p in folder.rglob("*"):
        if not p.is_file() or p.stat().st_size > 200_000_000:
            continue
        try:
            data = p.read_bytes()
        except OSError:
            continue
        hits = [n for n, b in raw if b in data or b.lower() in data.lower()]
        if hits:
            found[str(p.relative_to(folder))] = hits
    return found


@check("privacy.log", parts=["privacy.log"], timeout=900)
def usage_log(bed):
    """After a busy session full of personal details the usage log holds none of them, and nothing sent it"""
    lib = personal_library(bed)
    root = bed.root()
    bed.drive([call("AddSource", {"path": str(lib)}, "a"), {"eval": "!vars.a.error", "expect": True}, jobs_done(), call("AutoMatch"), jobs_done(300)],
              root=root, name="seed", timeout=600)
    series = f"Door.call('ListSeries', {{tab: 'All', query: {json.dumps(SHOW)}, sort: 'Alpha', direction: 'Asc', reveal_hidden: false}}).reply.series[0].id"
    out = bed.out / "usage-export.json"
    s = [{"pages": [{"page": p, "shot": f"busy-{p}", "timeout": 30000} for p in ("home", "library", "airing", "downloads", "stats", "metadata", "settings")]},
         {"key": "Ctrl+K"}, {"wait": 300}, {"type": EMAIL}, {"wait": 800},
         {"eval": f"Door.call('SetSeriesNotes', {{series: {series}, notes: {json.dumps(f'Call {PERSON} at {PHONE} or {EMAIL}')}}})"},
         {"eval": f"frame.item.go('series', {{id: {series}}}); true"}, until("(driver.item || control.running).pageReady('series')", 20), {"wait": 800},
         {"eval": f"frame.item.room.setName({json.dumps(PERSON)})", "expect": True},
         {"page": "downloads"}, until("(driver.item || control.running).pageReady('downloads')", 20), {"wait": 300},
         {"eval": f"frame.item.pageItem.takeMagnet({json.dumps(EMAIL)}); true"}, {"wait": 800},
         call("AddSource", {"path": str(bed.work / f'{PERSON} Missing')}),
         {"page": "settings", "props": {"tab": "advanced"}, "shot": "advanced", "timeout": 20000},
         {"eval": "Door.call('GetUsage', {}).reply.usage"},
         {"eval": f"Door.call('ExportUsage', {{path: {json.dumps(str(out))}}})"},
         {"eval": "JSON.parse(Dev.calls(0)).filter(function(c) { return /Usage/.test(c.name) }).map(function(c) { return c.name })"}]
    ran = bed.drive(s, root=root, name="busy", timeout=600)
    usage = next(v for v in ran.values if isinstance(v, dict) and "text" in v and "events" in v)
    calls = ran.values[-1]
    (bed.out / "usage.json").write_text(usage["text"], encoding="utf-8")
    bed.note(f"the log counts {usage['events']} events on {usage['days']} days; usage calls this run: {calls}")
    expect(usage["enabled"] and usage["events"] > 0, f"the usage log counted nothing: {usage}")
    needles = [PERSON, "Alex", EMAIL, "example.com", PHONE, "5550", SHOW, FOLDER, str(root), str(bed.work), getpass.getuser(),
               socket.gethostname(), str(pathlib.Path.home())]
    text = usage["text"]
    inside = [n for n in needles if n and n.lower() in text.lower()]
    expect(out.exists(), "ExportUsage wrote no file")
    exported = out.read_text("utf-8", "replace")
    inside += [f"{n} (in the export)" for n in needles if n and n.lower() in exported.lower()]
    on_disk = {k: v for k, v in files_holding(root, needles).items() if "usage" in k.lower()}
    expect(not inside, f"the usage log holds personal details: {inside}")
    expect(not on_disk, f"the usage log's file holds personal details: {on_disk}")
    expect(not [c for c in calls if "SendUsage" in str(c)], f"the usage log was sent during the session: {calls}")


SECRETS = {
    "fanart": "alexexamplefanartkey0123456789ab",
    "tracker": "alex-example-client-secret-0123456789",
    "torrent": "alex-example-torrent-password-42",
}


def keyring_up(bed):
    """A Secret Service on Linux, as a desktop has: gnome-keyring, unlocked, on the job's bus."""
    if not os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
        raise Blocked("no session bus to put a keyring on")
    if not shutil.which("gnome-keyring-daemon") or not shutil.which("secret-tool"):
        done = subprocess.run(["sudo", "apt-get", "install", "-y", "-qq", "gnome-keyring", "libsecret-tools"], capture_output=True, text=True, timeout=600)
        if done.returncode:
            raise Blocked(f"could not install gnome-keyring: {done.stderr[-400:]}")
    done = subprocess.run(["gnome-keyring-daemon", "--unlock", "--components=secrets", "--replace"], input="alex-example-keyring\n",
                          capture_output=True, text=True, timeout=60)
    for line in done.stdout.splitlines():
        if "=" in line:
            k, _, v = line.partition("=")
            os.environ[k] = v
    probe = subprocess.run(["secret-tool", "store", "--label=probe", "service", "testbed-probe"], input="probe", capture_output=True, text=True, timeout=30)
    if probe.returncode:
        raise Blocked(f"the keyring did not take a probe: {probe.stderr[-300:]}")


def in_keyring(bed) -> str:
    """What the system keyring says it holds for Anibeam."""
    if bed.platform == "linux":
        return subprocess.run(["secret-tool", "search", "--all", "--unlock", "service", "anibeam"], capture_output=True, text=True, timeout=60).stdout + \
            subprocess.run(["secret-tool", "search", "--all", "--unlock", "service", "anibeam"], capture_output=True, text=True, timeout=60).stderr
    if bed.platform == "macos":
        return subprocess.run(["security", "dump-keychain"], capture_output=True, text=True, timeout=60).stdout
    return subprocess.run(["cmdkey", "/list"], capture_output=True, text=True, timeout=60).stdout


def own_folders(bed):
    """Where a run without --root keeps its files, and the env that puts them there. Only such
    a run asks the system keyring: under --root secrets stay in the root's own file on purpose
    (apps/desktop/src/runtime.rs, open_core). On Linux the XDG folders move into the work
    folder; elsewhere they are the runner's own, emptied after."""
    if bed.platform == "linux":
        base = bed.work / "xdg"
        env = {f"XDG_{k.upper()}_HOME": base / k for k in ("data", "config", "cache", "state")}
        return env, [base]
    home = pathlib.Path.home()
    if bed.platform == "macos":
        return {}, [home / "Library" / "Application Support" / "anibeam", home / "Library" / "Caches" / "anibeam"]
    return {}, [pathlib.Path(os.environ["APPDATA"]) / "anibeam", pathlib.Path(os.environ["LOCALAPPDATA"]) / "anibeam"]


def app_lines(text: str) -> str:
    """A drive log without the driver's own lines, which echo the steps and their answers."""
    return "\n".join(line for line in text.splitlines() if not line.startswith("DRIVE "))


@check("privacy.secrets", parts=["privacy.secrets"], timeout=900)
def secrets(bed):
    """A tracker secret, a torrent password and a fanart key go to the system keyring and into no file, log or export"""
    if bed.platform == "linux":
        keyring_up(bed)
    env, folders = own_folders(bed)
    if bed.platform != "linux":
        for f in folders:
            shutil.rmtree(f, ignore_errors=True)
    exports = bed.out / "exports"
    exports.mkdir(exist_ok=True)
    lib = bed.library(shows={"Mushishi": 1})
    s = [call("AddSource", {"path": str(lib)}), jobs_done(),
         call("SetFanartKey", {"key": SECRETS["fanart"]}, "f"), {"eval": "!vars.f.error", "expect": True},
         call("SetTrackerCredentials", {"tracker": "Anilist", "client_id": "98765", "client_secret": SECRETS["tracker"]}, "t"),
         {"eval": "!vars.t.error", "expect": True},
         # The user's own qBittorrent, the one kind of client with a password
         {"eval": f"(function() {{ var s = Door.call('GetDownloads', {{}}).reply.status.settings; s.torrent_mode = 'Existing'; s.torrent_url = 'http://localhost:8080'; s.torrent_username = 'alex'; return Door.call('SetDownloadSettings', {{settings: s, torrent_password: {json.dumps(SECRETS['torrent'])}}}) }})()", "as": "d"},
         {"eval": "!vars.d.error", "expect": True},
         {"eval": "Door.call('GetDownloads', {}).reply.status.settings.has_torrent_password", "expect": True},
         {"page": "settings", "props": {"tab": "appearance"}, "shot": "fanart-saved", "timeout": 20000},
         call("Export", {"path": str(exports / "backup.json"), "private": False}),
         call("Export", {"path": str(exports / "backup-private.json"), "private": True}),
         call("ExportUsage", {"path": str(exports / "usage.json")})]
    try:
        bed.drive(s, name="secrets", env=env, timeout=400)
        # A restart still has them, from wherever they went
        again = bed.drive([{"eval": "Door.call('GetDownloads', {}).reply.status.settings.has_torrent_password"},
                           {"eval": "Door.call('GetTrackers', {}).reply.state.anilist.has_client_secret"},
                           {"eval": "JSON.stringify(Door.call('GetFanartKey', {}).reply)"},
                           {"eval": "(function() { var s = Door.call('GetDownloads', {}).reply.status.settings; return JSON.stringify([s.torrent_mode, s.active_client, s.saved_clients]) })()"}],
                          name="restart", env=env, timeout=200)
        bed.note(f"after a restart: password {again.values[0]}, tracker secret {again.values[1]}, fanart {again.values[2]}, client {again.values[3]}")
        held = {}
        for f in folders:
            held.update({f"{f.name}/{k}": v for k, v in files_holding(f, SECRETS.values()).items()})
        held.update({f"export {k}": v for k, v in files_holding(exports, SECRETS.values()).items()})
        for log in bed.out.glob("*.log"):
            hits = [v for v in SECRETS.values() if v in app_lines(log.read_text("utf-8", "replace"))]
            if hits:
                held[f"log {log.name}"] = hits
        keyring = in_keyring(bed)
        said = (bed.out / "secrets.log").read_text("utf-8", "replace")
        if "keyring unavailable" in said and bed.platform != "linux":
            raise Blocked("the runner's user has no keyring the app can reach, so secrets went to a file as designed")
    finally:
        if bed.platform != "linux":
            for f in folders:
                shutil.rmtree(f, ignore_errors=True)
    entries = keyring.count("anibeam")
    bed.note(f"the system keyring lists anibeam {entries} times")
    expect(again.values[0] is True, "the torrent password was gone after a restart")
    expect(again.values[1] is True, "the tracker secret was gone after a restart")
    expect(not held, f"secrets in plain files: {held}")
    expect(entries >= 3, f"the system keyring holds {entries} entries for anibeam, three secrets were saved:\n{keyring[-800:]}")


BLURRED = ("(function(needle) { var D = (driver.item || control.running), out = [];"
           " function walk(it) { if (!it || !it.visible || it.opacity === 0) return;"
           "  if (it.text !== undefined && String(it.text).indexOf(needle) >= 0 && D.onScreen(it)) {"
           "   var b = null; for (var p = it; p; p = p.parent) if (p.blurred !== undefined) { b = p.blurred; break }"
           "   out.push([String(it.text).slice(0, 60), b]) }"
           "  var k = it.children; for (var i = 0; i < k.length; i++) walk(k[i]) }"
           " walk(window.contentItem); return out })(%s)")


@check("privacy.mode", parts=["privacy.mode"], timeout=600)
def mode(bed):
    """Privacy mode, switched on by its tile, blurs folder paths and the room name wherever they show"""
    lib = personal_library(bed)
    root = bed.root()
    bed.drive([call("AddSource", {"path": str(lib)}), jobs_done()], root=root, name="seed", timeout=300)
    look = lambda tag: [{"eval": f"[{json.dumps(tag)}, {BLURRED % json.dumps(FOLDER)}]"}]
    places = [("library", "settings", {"tab": "library"}), ("storage", "settings", {"tab": "storage"})]
    s = [{"eval": f"frame.item.room.setName({json.dumps(PERSON)})", "expect": True}]
    for on in (False, True):
        tag = "on" if on else "off"
        if on:
            s += [{"page": "settings", "props": {"tab": "security"}}, until("(driver.item || control.running).pageReady('settings')"), {"wait": 400},
                  *tap("privacy-on"), until("frame.item.prefs.privacyMode === true"), {"wait": 300}, {"shot": "security-on"}]
        for name, page, props in places:
            s += [{"page": page, "props": props, "shot": f"{name}-{tag}", "timeout": 20000, "settle": 600}] + look(f"{name}-{tag}")
        s += [{"key": "Ctrl+J"}, until("!!frame.item.roomSheetPanel && frame.item.roomSheetPanel.visible"), {"wait": 500}, {"shot": f"room-{tag}"},
              {"eval": f"[{json.dumps('room-' + tag)}, {BLURRED % json.dumps(PERSON)}]"}, {"key": "Escape"}, {"wait": 300}]
    ran = bed.drive(s, root=root, name="privacy", timeout=400)
    seen = {v[0]: v[1] for v in ran.values if isinstance(v, list) and len(v) == 2 and isinstance(v[0], str)}
    (bed.out / "seen.json").write_text(json.dumps(seen, indent=1, ensure_ascii=False), encoding="utf-8")
    problems = []
    for tag, rows in seen.items():
        if tag.endswith("-off"):
            if not rows:
                bed.note(f"{tag}: the detail does not show here at all")
        else:
            bare = [r[0] for r in rows if r[1] is not True]
            if bare:
                problems.append(f"{tag}: shown in the clear with privacy mode on: {bare[:3]}")
    shown_off = sum(1 for k, v in seen.items() if k.endswith("-off") and v)
    expect(shown_off >= 1, "the personal details never showed even with privacy mode off, so nothing was tested")
    expect(not problems, "\n".join(problems))
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


# ---- every host a session talks to

HOSTNAME = re.compile(r"`(?:https?://)?([a-z0-9-]+(?:\.[a-z0-9-]+)+)(?:[/:][^`]*)?`")


def allowed_hosts(repo: pathlib.Path) -> set:
    text = (repo / "docs" / "safety-audit.md").read_text("utf-8")
    hosts = set()
    for m in HOSTNAME.finditer(text):
        h = m.group(1)
        if re.search(r"\.(co|com|net|org|moe|app|tv|io|me|dev|de)$", h) and not h.endswith((".rs", ".md", ".toml", ".json", ".yml")):
            hosts.add(h)
    return hosts


def sni_of(hexbytes: bytes):
    """The server name in a TLS ClientHello, or None."""
    b = hexbytes
    try:
        if len(b) < 50 or b[0] != 0x16 or b[5] != 0x01:
            return None
        i = 9 + 2 + 32
        i += 1 + b[i]
        i += 2 + int.from_bytes(b[i:i + 2], "big")
        i += 1 + b[i]
        end = i + 2 + int.from_bytes(b[i:i + 2], "big")
        i += 2
        while i + 4 <= end and i + 4 <= len(b):
            kind, size = int.from_bytes(b[i:i + 2], "big"), int.from_bytes(b[i + 2:i + 4], "big")
            if kind == 0:
                n = int.from_bytes(b[i + 7:i + 9], "big")
                return b[i + 9:i + 9 + n].decode("ascii", "replace")
            i += 4 + size
    except (IndexError, ValueError):
        return None
    return None


STRACE_BUF = re.compile(r'(?:write|sendto|sendmsg|writev)\((\d+), .*?"((?:\\x[0-9a-f]{2})+)"')
STRACE_CONNECT = re.compile(r'connect\(\d+, \{sa_family=AF_INET6?, sin6?_port=htons\((\d+)\), (?:sin_addr=inet_addr\("([^"]+)"\)|inet_pton\(AF_INET6, "([^"]+)")')
RESOLVE = re.compile(r'"name"\s*:\s*"([a-z0-9.-]+\.[a-z]{2,})"', re.I)


EXECVE = re.compile(r'^execve\("([^"]+)".* = 0$')
SPAWN = re.compile(r'^(?:clone3?|fork|vfork)\(.*\)\s+=\s+(\d+)$')


def programs(folder: pathlib.Path) -> dict:
    """Which program each traced thread belongs to: its own last execve, else its parent's.
    Parents come from the clone and fork answers in each thread's own file (strace -ff)."""
    own, parent = {}, {}
    for f in folder.glob("trace.*"):
        tid = f.suffix.lstrip(".")
        for line in f.read_text("utf-8", "replace").splitlines():
            e = EXECVE.match(line)
            if e:
                # -xx writes every string as hex escapes
                path = re.sub(r"\\x([0-9a-f]{2})", lambda h: chr(int(h.group(1), 16)), e.group(1))
                own[tid] = pathlib.Path(path).name
            c = SPAWN.match(line)
            if c:
                parent[c.group(1)] = tid
    def of(tid, depth=0):
        if tid in own or depth > 50:
            return own.get(tid, "?")
        return of(parent[tid], depth + 1) if tid in parent else "?"
    return {f.suffix.lstrip("."): of(f.suffix.lstrip(".")) for f in folder.glob("trace.*")}


def read_trace(folder: pathlib.Path):
    """Host names looked up, TLS server names and addresses, each with the program that sent it."""
    names, snis, addresses = {}, {}, {}
    who = programs(folder)
    for f in folder.glob("trace.*"):
        prog = who.get(f.suffix.lstrip("."), "?")
        for line in f.read_text("utf-8", "replace").splitlines():
            c = STRACE_CONNECT.search(line)
            if c and c.group(1) not in ("53",):
                addresses.setdefault(f"{c.group(2) or c.group(3)}:{c.group(1)}", set()).add(prog)
            m = STRACE_BUF.search(line)
            if m:
                data = bytes.fromhex(m.group(2).replace("\\x", ""))
                sni = sni_of(data)
                if sni:
                    snis.setdefault(sni, set()).add(prog)
                if b'"name"' in data:
                    for n in RESOLVE.findall(data.decode("utf-8", "replace")):
                        names.setdefault(n, set()).add(prog)
                # A plain DNS query over UDP, in case resolved is not the way
                if len(data) > 12 and data[2] & 0x80 == 0 and data[4:6] == b"\x00\x01":
                    i, parts = 12, []
                    while i < len(data) and data[i] and data[i] < 64:
                        parts.append(data[i + 1:i + 1 + data[i]].decode("ascii", "replace"))
                        i += 1 + data[i]
                    if len(parts) >= 2:
                        names.setdefault(".".join(parts), set()).add(prog)
    return names, snis, addresses


@check("privacy.network", on=("linux",), parts=["privacy.network", "privacy.log"], timeout=1200)
def network(bed):
    """A whole session connects only to hosts docs/safety-audit.md names, and never to the usage log's endpoint"""
    if not shutil.which("strace"):
        done = subprocess.run(["sudo", "apt-get", "install", "-y", "-qq", "strace"], capture_output=True, text=True, timeout=600)
        if done.returncode:
            raise Blocked(f"could not install strace: {done.stderr[-300:]}")
    traces = bed.work / "traces"
    traces.mkdir()
    wrapper = bed.work / "anibeam-traced"
    wrapper.write_text("#!/bin/sh\n"
                       "if [ \"$1\" = ctl ]; then exec \"$REAL_APP\" \"$@\"; fi\n"
                       f"exec strace -f -ff -qq -s 700 -xx -e trace=connect,sendto,sendmsg,write,writev,execve,clone,clone3,fork,vfork -o {traces}/trace \"$REAL_APP\" \"$@\"\n")
    wrapper.chmod(0o755)
    os.environ["REAL_APP"] = str(bed.app.exe)
    from kit.app import App

    traced = App(wrapper, bed.platform)
    root = bed.root()
    lib = bed.library()
    w = traced.window(out=bed.out, root=root, name="session", env={"ANIBEAM_SILENT": "1"})
    w.start(timeout=120)
    try:
        w.until("frame.item && frame.item.firstPagePainted", 120)
        skip_onboarding(w)
        w.run(seed(lib), timeout=600)
        w.run([{"pages": [{"page": p, "timeout": 30000, "settle": 1500} for p in ("home", "library", "airing", "feed", "watching", "stats", "metadata", "downloads", "recommended", "settings")]}], timeout=400)
        w.run([{"eval": "frame.item.go('series', {id: Door.call('ListSeries', {tab: 'All', query: 'frieren', sort: 'Alpha', direction: 'Asc', reveal_hidden: false}).reply.series[0].id}); true"},
               until("(driver.item || control.running).pageReady('series')", 30), {"wait": 5000}, jobs_done(120)], timeout=200)
        w.shot("session")
        w.run([{"eval": "frame.item.joinRoomLink('K7QM2X'); true"}, {"wait": 4000}])
        w.ctl("quit", check=False)
        # strace follows every child, and the torrent engine the app started outlives it on
        # purpose; the app has gone once its control socket stops answering
        end = time.monotonic() + 60
        while time.monotonic() < end and w.ctl("where", check=False).returncode == 0:
            time.sleep(0.5)
        expect(w.ctl("where", check=False).returncode != 0, "the window did not close after quit")
    finally:
        if w.process and w.process.poll() is None:
            w.process.kill()
            w.process.wait()
        w.logfile.close()
    names, snis, addresses = read_trace(traces)
    allowed = allowed_hosts(bed.repo)
    hosts = {}
    for d in (names, snis):
        for h, progs in d.items():
            hosts.setdefault(h, set()).update(progs)
    (bed.out / "hosts.json").write_text(json.dumps({"hosts": {h: sorted(p) for h, p in sorted(hosts.items())},
                                                    "addresses": {a: sorted(p) for a, p in sorted(addresses.items())},
                                                    "allowed": sorted(allowed)}, indent=1), encoding="utf-8")
    bed.note("hosts and who asked: " + "; ".join(f"{h} ({', '.join(sorted(p))})" for h, p in sorted(hosts.items())))
    expect(hosts, f"the trace caught no host at all, so nothing was tested ({len(addresses)} connections)")

    def named(h):
        # Multicast DNS on the local network: the cast discovery row of the safety guide
        return h == "localhost" or h.endswith(".local") or h in allowed or any(h.endswith("." + a) for a in allowed)
    engine = "qbittorrent-nox"
    own = sorted(h for h, p in hosts.items() if not named(h) and p - {engine})
    theirs = sorted(h for h, p in hosts.items() if not named(h) and p == {engine})
    expect("dev.anibeam.app" not in hosts, "the session reached dev.anibeam.app, where the usage log goes, with nobody pressing send")
    problems = []
    if own:
        problems.append(f"Anibeam itself reached hosts docs/safety-audit.md does not name: {own}")
    if theirs:
        problems.append(f"the qbittorrent-nox Anibeam starts reached hosts docs/safety-audit.md does not name: {theirs}")
    expect(not problems, "\n".join(problems))
