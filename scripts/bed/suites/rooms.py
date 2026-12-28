"""Watch together through both relays: a host and three members, each its own window, root
and copy of the show, kept in step through play, pause, seek, a late join, the host's
control, kicks, leaving and lost connections. Positions are compared in seconds."""

import json
import pathlib
import time
import urllib.error
import urllib.request

from kit import Failed, check, expect
from kit.room import (Board, Member, NativeRelay, WorkerRelay, apart, host_steps, make_library, member_steps, parallel,
                      seeded_roots, spread, stop_clients, tidy)

# How far apart two players may be once the room has settled, in seconds. The core seeks
# a player that is further off than this on a new play state (sync::STATE_SLACK) and
# nudges its speed past a quarter of that.
IN_STEP = 0.5

HOST, MEMBERS, LATE = "Ada", ["Grace", "Linus"], "Alex"


def playing(m, want: bool, timeout=20):
    m.until(f"(control.running || driver.item).pageReady('player') && frame.item.pageItem.paused === {str(not want).lower()}",
            timeout, "playing" if want else "pausing")


def toggle(m):
    m.js("frame.item.pageItem.togglePause(); true")


def seek(m, to):
    m.js(f"frame.item.pageItem.seekTo({to}); true")


def everyone_at(people, to, timeout=20):
    parallel([lambda m=m: m.until(f"Math.abs(frame.item.pageItem.timePos - {to}) < {IN_STEP}", timeout,
                                  f"the player reaching {to} s") for m in people])


def ready(host, count, timeout=90):
    host.until(f"frame.item.room.info.members.length === {count} && frame.item.room.info.members"
               ".every(function(m) { return m.ready === 'Ready' })", timeout, f"{count} members ready")


def measure(bed, people, what, soft):
    worst, readings = spread(people)
    line = ", ".join(f"{n} {d:.2f} s" for n, d in worst.items())
    bed.note(f"{what}: {line}")
    (bed.out / f"positions-{what.replace(' ', '-')}.json").write_text(json.dumps(readings, indent=1), encoding="utf-8")
    bad = {n: round(d, 2) for n, d in worst.items() if d > IN_STEP}
    if bad:
        soft.append(f"{what}: more than {IN_STEP} s from the host: {bad}")
    return worst


class Room:
    """A relay, a host and members with a matched copy of the show each."""

    def __init__(self, bed, relay_kind, late=True, empty=()):
        self.bed = bed
        names = [HOST, *MEMBERS] + ([LATE] if late else [])
        self.library = make_library(bed)
        self.roots = seeded_roots(bed, names, self.library, empty=empty)
        self.relay = (NativeRelay if relay_kind == "native" else WorkerRelay)(bed).start()
        self.host = Member(bed, HOST, self.roots[HOST])
        self.members = [Member(bed, n, self.roots[n]) for n in MEMBERS]
        self.late = Member(bed, LATE, self.roots[LATE]) if late else None
        self.open = []

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        for m in self.open:
            try:
                m.stop()
            except Exception:  # noqa: BLE001
                if m.w.process is not None:
                    m.kill()
        self.relay.stop()
        stop_clients(*self.roots.values())

    def start(self, people):
        parallel([p.start for p in people])
        self.open += people
        for p in people:
            p.setup(self.relay.url)

    def begin(self):
        """The host opens episode 1 and starts the room; the members join with its code."""
        self.start([self.host, *self.members])
        files = self.host.episodes()
        expect(len(files) == 3, f"the host's library has {files}")
        self.host.open(files[1])
        self.code = self.host.create()
        expect(isinstance(self.code, str) and len(self.code) == 6, f"room code {self.code!r}")
        started = time.monotonic()
        parallel([lambda m=m: m.join(self.code) for m in self.members])
        ready(self.host, 1 + len(self.members))
        self.bed.note(f"room {self.code}: {len(self.members)} members joined and ready in "
                      f"{time.monotonic() - started:.1f} s")
        return files

    @property
    def people(self):
        return [self.host, *self.members] + ([self.late] if self.late in self.open else [])


def sync_story(bed, room, soft):
    """Play, pause, seek from the host and from a member, a late join, the next episode."""
    people = [room.host, *room.members]
    # The room starts where the host's player is, which may be playing already
    room.host.js("if (!frame.item.pageItem.paused) frame.item.pageItem.togglePause(); true")
    parallel([lambda m=m: playing(m, False) for m in people])
    toggle(room.host)
    parallel([lambda m=m: playing(m, True) for m in people])
    time.sleep(6)
    measure(bed, people, "playing", soft)
    room.host.shot("1-host-playing")

    toggle(room.host)
    parallel([lambda m=m: playing(m, False) for m in people])
    time.sleep(1.5)
    measure(bed, people, "paused", soft)

    seek(room.host, 60)
    everyone_at(people, 60)
    toggle(room.host)
    parallel([lambda m=m: playing(m, True) for m in people])
    time.sleep(5)
    measure(bed, people, "after the host seeks to 60 s", soft)

    # A member moves the room: everyone may, until the host says otherwise
    seek(room.members[0], 100)
    everyone_at(people, 100, 15)
    time.sleep(4)
    measure(bed, people, "after a member seeks to 100 s", soft)
    for m in people:
        m.shot(f"2-{m.name.lower()}-in-step")

    # Someone arrives late, while it plays
    if room.late is not None:
        room.start([room.late])
        started = time.monotonic()
        room.late.join(room.code)
        took = time.monotonic() - started
        people = room.people
        ready(room.host, len(people))
        time.sleep(4)
        bed.note(f"the late member was in the room and playing {took:.1f} s after joining")
        measure(bed, people, "after a late join", soft)
        # Past the slack a tick nudges the speed by 5 %, so a later look shows whether it closes
        time.sleep(10)
        measure(bed, people, "a late join, 16 s on", soft)
        room.late.shot("3-late-member")

    # The host moves on: the whole room follows to episode 2
    room.host.js("frame.item.pageItem.openNext(); true")
    parallel([lambda m=m: m.until(
        "(control.running || driver.item).pageReady('player') && frame.item.room.inRoom && frame.item.room.info.episode"
        " && frame.item.room.info.episode.episode_key === '2' && frame.item.pageItem.roomed === true"
        " && frame.item.pageItem.loaded === true", 45, "following the host to episode 2") for m in people])
    ready(room.host, len(people), 45)
    lines = [m.js("frame.item.pageItem.episodeLine") for m in people]
    bed.note(f"episode 2 is open on every player: {lines}")
    for m in people:
        m.shot(f"4-{m.name.lower()}-episode-2")
    return people


def relay_gone(bed, room, people, tag, timeout=30):
    """Kills the relay, proves it is gone, and waits for every member to see it, with what
    each said second by second in relay-gone-<tag>.json."""
    import socket
    import subprocess

    room.relay.kill()
    with socket.socket() as s:
        s.settimeout(2)
        refused = s.connect_ex(("127.0.0.1", room.relay.port)) != 0
    left = subprocess.run(["ss", "-tnp", f"( sport = :{room.relay.port} or dport = :{room.relay.port} )"],
                          capture_output=True, text=True, check=False).stdout
    bed.note(f"relay killed: port closed {refused}; sockets on it: {left.strip().splitlines()[1:]}"[:600])
    timeline, end = [], time.monotonic() + timeout
    while True:
        got = parallel([m.state for m in people])
        timeline.append({m.name: {k: g[k] for k in ("inRoom", "connected", "error")} for m, g in zip(people, got)})
        if all(not g["inRoom"] or not g["connected"] for g in got) or time.monotonic() > end:
            break
        time.sleep(1)
    (bed.out / f"relay-gone-{tag}.json").write_text(json.dumps(timeline, indent=1), encoding="utf-8")
    still = [m.name for m, g in zip(people, got) if g["inRoom"] and g["connected"]]
    if still:
        raise Failed(f"{', '.join(still)} still connected {timeout} s after the relay was killed "
                     f"(port closed: {refused})")
    bed.note(f"everyone saw the relay go within {len(timeline)} readings")


def finish(soft):
    expect(not soft, "\n".join(soft))


@check("rooms.native", on="linux", parts=["rooms.native", "rooms.many"], timeout=1200)
@tidy
def native(bed):
    """A host and three members on the self-hosted relay stay within half a second through play, pause, seek, a late join and the next episode"""
    soft = []
    with Room(bed, "native") as room:
        room.begin()
        sync_story(bed, room, soft)
    finish(soft)


@check("rooms.control", on="linux", parts=["rooms.control", "rooms.native"], timeout=1200)
@tidy
def control(bed):
    """The host's control, a kick, leaving, a member killed and back, and the relay killed and back"""
    soft = []
    with Room(bed, "native") as room:
        room.begin()
        host, grace, linus = room.host, *room.members
        people = [host, grace, linus]
        host.js("if (frame.item.pageItem.paused) frame.item.pageItem.togglePause(); true")
        parallel([lambda m=m: playing(m, True) for m in people])

        # Only the host: a member's pause moves that member alone, and Re-sync brings it back
        host.js("frame.item.room.setControl('Host'); true")
        grace.until("frame.item.room.info.control === 'Host'", 10, "hearing that only the host controls")
        toggle(grace)
        grace.until("frame.item.room.info.detached === true", 10, "being detached by its own pause")
        time.sleep(2)
        others = [s["paused"] for s in parallel([host.state, linus.state])]
        if any(others):
            soft.append(f"a member's pause under the host's control paused the others: host, Linus paused {others}")
        grace.shot("1-grace-detached")
        grace.js("frame.item.room.resync(); true")
        grace.until("frame.item.room.info.detached === false && frame.item.pageItem.paused === false", 15, "re-syncing")
        time.sleep(4)
        measure(bed, people, "after Re-sync", soft)

        # Everyone again: a member's pause pauses the room
        host.js("frame.item.room.setControl('Everyone'); true")
        linus.until("frame.item.room.info.control === 'Everyone'", 10, "hearing everyone controls again")
        toggle(linus)
        parallel([lambda m=m: playing(m, False) for m in people])
        toggle(host)
        parallel([lambda m=m: playing(m, True) for m in people])

        # A member killed with no warning comes back with the code
        room.start([room.late])
        alex = room.late
        alex.join(room.code)
        ready(host, 4)
        alex.kill()
        room.open.remove(alex)
        started = time.monotonic()
        try:
            host.until("frame.item.room.info.members.filter(function(m){ return m.name === 'Alex' }).length === 0"
                       " || frame.item.room.info.members.some(function(m){ return m.name === 'Alex' && m.ready !== 'Ready' })",
                       150, "seeing the killed member go")
            bed.note(f"the host saw the killed member go after {time.monotonic() - started:.1f} s")
        except Failed as e:
            soft.append(str(e))
        host.shot("2-host-member-killed")
        alex = Member(bed, LATE, room.roots[LATE])
        room.late = alex
        room.start([alex])
        alex.join(room.code)
        time.sleep(4)
        measure(bed, [host, grace, linus, alex], "the killed member back", soft)

        # The host removes Linus: Linus is out and told why
        lid = host.js("frame.item.room.info.members.filter(function(m){ return m.name === 'Linus' })[0].id")
        host.js(f"frame.item.room.kick({lid}); true")
        linus.until("frame.item.room.inRoom === false", 15, "being removed")
        host.until("frame.item.room.info.members.every(function(m){ return m.name !== 'Linus' })", 15,
                   "dropping Linus from the list")
        # Told on screen: the room's own error line, or the core's words anywhere visible
        kicked_words = "words.t('core-room-kicked')"
        try:
            linus.until(f"frame.item.room.error !== '' || {SHOWN_AS % kicked_words}.length > 0", 10, "being told")
            told = True
        except Failed:
            told = False
        said = linus.js(f"frame.item.room.error || {kicked_words}")
        bed.note(f"Linus after the kick: told {told}, {said!r}")
        linus.shot("3-linus-kicked")
        if not told:
            soft.append(f"the kicked member was not told why the room ended (the words would be {said!r})")

        # Grace leaves on her own
        grace.js("frame.item.room.leave(); true")
        grace.until("frame.item.room.inRoom === false", 10, "leaving")
        host.until("frame.item.room.info.members.every(function(m){ return m.name !== 'Grace' })", 15,
                   "dropping Grace from the list")
        host.shot("4-host-after-leave")

        # The relay dies. Rooms live in its memory, so after a restart the room is gone, and
        # everyone still in it has to be told so rather than wait for ever
        people = [host, alex]
        relay_gone(bed, room, people, "native")
        room.relay.start()
        started = time.monotonic()
        ends = []
        for m in people:
            try:
                m.until("frame.item.room.inRoom === false", 150, "hearing the room is gone")
                gone = time.monotonic() - started
                closed = "words.t('core-room-closed')"
                try:
                    m.until(f"frame.item.room.error !== '' || {SHOWN_AS % closed}.length > 0", 10, "being told")
                    told = True
                except Failed:
                    told = False
                ends.append(f"{m.name} {gone:.0f} s, told {told}, {m.js(f'frame.item.room.error || {closed}')!r}")
                if not told:
                    soft.append(f"{m.name} was not told the room ended when the relay lost it")
            except Failed as e:
                soft.append(str(e))
        bed.note("after the relay restarted: " + "; ".join(ends))
        for m in people:
            m.shot(f"5-{m.name.lower()}-relay-restarted")
        # And a new room works at once on the relay that came back
        code = host.create()
        alex.join(code)
        ready(host, 2)
        bed.note(f"a new room {code} worked after the restart")
    finish(soft)


# Every visible text that holds `want`, and whether it is drawn as typed
SHOWN_AS = """(function(want){ var found = [];
  function walk(it) { if (!it) return;
    if (it.visible && typeof it.text === 'string' && it.text.indexOf(want) >= 0)
      found.push({ plain: it.textFormat === Text.PlainText, format: it.textFormat, width: Math.round(it.implicitWidth),
                   name: it.objectName || String(it).split('(')[0] });
    var k = it.children || []; for (var i = 0; i < k.length; i++) walk(k[i]) }
  walk(window.contentItem); walk(window.overlay); return found })(%s)"""


@check("rooms.names", on="linux", parts=["rooms.native"], timeout=900)
@tidy
def names(bed):
    """A member named <b>Alex</b> is shown as typed in the room panel, on the host's screen and on their own (#1889)"""
    typed = "<b>Alex</b>"
    library = make_library(bed)
    roots = seeded_roots(bed, [HOST, "Alex"], library)
    relay = NativeRelay(bed).start()
    host, alex = Member(bed, HOST, roots[HOST]), Member(bed, "Alex", roots["Alex"])
    try:
        parallel([host.start, alex.start])
        host.setup(relay.url)
        alex.setup(relay.url, name=typed)
        files = host.episodes()
        host.open(files[1])
        code = host.create()
        alex.join(code)
        ready(host, 2)
        seen = {}
        for m in (host, alex):
            m.js("frame.item.openRoom(); true")
            m.until(f"{SHOWN_AS % json.dumps(typed)}.length > 0", 15, f"{typed} on screen")
            seen[m.name] = m.js(SHOWN_AS % json.dumps(typed))
            m.w.shot(f"{m.name.lower()}-room-panel")
        bed.note(f"texts holding {typed}: {json.dumps(seen)}")
        drawn = {n: [f["name"] for f in found if not f["plain"]] for n, found in seen.items()}
        drawn = {n: v for n, v in drawn.items() if v}
        expect(not drawn, f"{typed} is drawn as markup, not shown as typed, on: {drawn}")
    finally:
        for m in (host, alex):
            try:
                m.stop()
            except Exception:  # noqa: BLE001
                m.kill()
        relay.stop()
        stop_clients(*roots.values())


@check("rooms.apart", on=("macos", "windows"), parts=["rooms.native", "rooms.many"], timeout=2700)
@tidy
def rooms_apart(bed):
    """A host and a member, each its own window and root, on the self-hosted relay: the member follows the host's seek, play and pause within half a second"""
    library = make_library(bed)
    roots = seeded_roots(bed, ["Ada", "Grace"], library)
    relay = NativeRelay(bed).start()
    board = Board()
    try:
        host, member = parallel([
            lambda: bed.drive(host_steps(board, relay.url), root=roots["Ada"], name="host", timeout=900,
                              size=(1280, 800), check=False),
            lambda: bed.drive(member_steps(board, relay.url), root=roots["Grace"], name="member", timeout=900,
                              size=(1280, 800), check=False),
        ])
    finally:
        board.stop()
        relay.stop()
        stop_clients(*roots.values())
    expect(host.ok and member.ok, f"host: {host.failure or host.code}; member: {member.failure or member.code}")
    worst, hs, ms = apart(host.values, member.values)
    (bed.out / "positions.json").write_text(json.dumps({"host": hs, "member": ms}, indent=1), encoding="utf-8")
    expect(worst is not None, f"no readings: host {len(hs)}, member {len(ms)}")
    bed.note("the member from the host: " + ", ".join(f"{k} {v:.2f} s" for k, v in worst.items() if v is not None)
             + f" ({len(ms)} readings)")
    expect(worst["playing"] is not None and worst["paused"] is not None,
           f"too few readings once settled or paused: {worst}")
    bad = {k: round(worst[k], 2) for k in ("playing", "paused") if worst[k] > IN_STEP}
    expect(not bad, f"more than {IN_STEP} s from the host: {bad}")


@check("rooms.link", on=("macos", "windows"), parts=["rooms.page"], timeout=120)
def link(bed):
    """The installed app takes anibeam:// links, so the room page's Open in Anibeam reaches it"""
    if bed.platform == "macos":
        import plistlib

        app = next((p for p in pathlib.Path(bed.app.exe).resolve().parents if p.suffix == ".app"), None)
        expect(app is not None, f"no .app around {bed.app.exe}")
        info = plistlib.loads((app / "Contents" / "Info.plist").read_bytes())
        schemes = [s for t in info.get("CFBundleURLTypes", []) for s in t.get("CFBundleURLSchemes", [])]
        bed.note(f"{app.name} declares URL schemes {schemes}")
        expect("anibeam" in schemes, f"{app.name}'s Info.plist declares no anibeam scheme (it has {schemes})")
    else:
        import winreg

        found = {}
        for hive, name in ((winreg.HKEY_CURRENT_USER, "HKCU"), (winreg.HKEY_LOCAL_MACHINE, "HKLM")):
            try:
                with winreg.OpenKey(hive, r"Software\Classes\anibeam") as k:
                    winreg.QueryValueEx(k, "URL Protocol")
                    with winreg.OpenKey(k, r"shell\open\command") as c:
                        found[name] = winreg.QueryValueEx(c, "")[0]
            except OSError:
                pass
        bed.note(f"anibeam:// handlers in the registry: {found}")
        expect(found, "no anibeam:// handler is registered (Software\\Classes\\anibeam with URL Protocol)")
        expect(any("anibeam" in v.lower() for v in found.values()), f"the handler does not run Anibeam: {found}")


@check("rooms.page", on="linux", parts=["rooms.page"], timeout=900)
@tidy
def page(bed):
    """The room link opens its page in a browser, the button points at the app, and the anibeam:// link joins a running window"""
    from kit.browser import Browser

    soft = []
    with Room(bed, "native", late=False) as room:
        # Every --root window asks for the same bus name and takes it from the one before, so
        # the window that is to get the link opens last
        room.start([room.host])
        room.start([room.members[0]])
        files = room.host.episodes()
        room.host.open(files[1])
        room.code = room.host.create()
        link = room.host.js("frame.item.room.info.link")
        bed.note(f"the room's link: {link}")
        expect(link == f"{room.relay.url}/{room.code}", f"the link is {link!r}, the relay {room.relay.url}")
        with Browser(bed) as b:
            for w, h, tag in ((1280, 800, "desktop"), (390, 844, "phone")):
                p = b.page(w, h)
                p.goto(link)
                text = p.inner_text("main")
                p.screenshot(path=str(bed.out / f"page-{tag}.png"))
                if room.code not in text or "Frieren" not in text:
                    soft.append(f"the {tag} page says {text!r}")
                href = p.get_attribute("#open", "href")
                if href != f"anibeam://room/{room.code}":
                    soft.append(f"Open in Anibeam points at {href!r}")
                # Nothing takes anibeam:// in a bare browser: the page turns to the code to copy
                p.click("#open")
                try:
                    p.wait_for_selector("main.gone", timeout=9000)
                    p.screenshot(path=str(bed.out / f"page-{tag}-not-taken.png"))
                except Exception:  # noqa: BLE001
                    soft.append(f"the {tag} page did not turn to the code when nothing took the link")
                p.close()
            p = b.page(1280, 800)
            p.goto(room.relay.url + "/")
            p.fill("input", room.code.lower())
            p.keyboard.press("Enter")
            # The page's script goes to /<CODE> itself after the submit
            try:
                p.wait_for_url(lambda u: u.rstrip("/").endswith("/" + room.code), timeout=10000)
            except Exception:  # noqa: BLE001
                soft.append(f"the find page went to {p.url} for {room.code.lower()}")
            p.screenshot(path=str(bed.out / "page-found.png"))
            try:
                urllib.request.urlopen(room.relay.url + "/ZZZZZZ", timeout=10)
                soft.append("a code no room has answered 200")
            except urllib.error.HTTPError as e:
                if e.code != 404:
                    soft.append(f"a code no room has answered {e.code}")
            p.goto(room.relay.url + "/ZZZZZZ")
            p.screenshot(path=str(bed.out / "page-no-room.png"))
            p.close()

        # The link the page opens, given to the app as the desktop's handler gives it
        grace = room.members[0]
        handler = bed.app.run("--root", grace.root, f"anibeam://room/{room.code}", timeout=60, check=False)
        said = (handler.stdout + handler.stderr).strip()[-300:]
        bed.note(f"anibeam anibeam://room/{room.code} exited {handler.returncode}: {said!r}")
        try:
            grace.until("frame.item.room.inRoom === true && (control.running || driver.item).pageReady('player') "
                        "&& frame.item.pageItem.roomed === true", 60, "joining from the anibeam:// link")
            joined = True
        except Failed as e:
            joined = False
            soft.append(f"{e}; the window then: {grace.state()}")
        grace.shot("joined-from-link")
        if joined:
            ready(room.host, 2)
        handlers = [f.name for f in pathlib.Path("/usr/share/applications").glob("*.desktop")
                    if "x-scheme-handler/anibeam" in f.read_text("utf-8", "replace")]
        bed.note(f"anibeam:// opens with {handlers or 'nothing'}")
        if not handlers:
            soft.append("the installed package registers nothing for anibeam:// links")
    finish(soft)
