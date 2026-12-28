"""The frame around every page: the rail, Back and Forward, the keys, Tab, Activity, links, a
second start, window sizes and the wheel."""

import json
import subprocess
import time

from kit import call, check, expect, jobs_done, until
from kit import media
from kit.scene import CUT, OVERLAP, tap
from kit.words import own_words, t

WINDOWS = ("linux", "macos")
SHOWS = {"Alex Example Adventures": 2, "Example Street Stories": 2, "The Example Garden": 1}
PAGE = "frame.item.nav.current.page"
TABS = ["appearance", "library", "browse", "player", "keys", "downloads", "tracking", "connections",
        "plugins", "storage", "security", "advanced", "about", "supporters"]

# macOS says full screen, at full size, as its animation starts, and drops a change asked for
# before it ends; nothing tells when it has, so the key back waits as long as a person would
SETTLE = {"wait": 1500}
BACK = "(Qt.platform.os !== 'osx' || window.height <= vars.wh)"


def add(folder):
    """The folder as a library, scanned, with no lookup: invented names match nothing."""
    return [call("AddSource", {"path": str(folder)}, "added"),
            {"eval": "!vars.added.error", "expect": True}, jobs_done(900)]


def seeded(bed, folder, name="root"):
    """A root whose library is the folder, added in a run of its own: a folder added while the
    window is open brings up the first scan's summary over the page, one known at start never."""
    root = bed.root(name)
    bed.drive(add(folder), root=root, name=f"seed-{name}", timeout=1000)
    return root


def on_page(name, timeout=15):
    return until(f"(driver.item || control.running).pageReady({json.dumps(name)})", timeout)


def clean(ran):
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


@check("frame.navigation", parts=["frame.navigation"], timeout=600)
def navigation(bed):
    """The rail and its tabs reach every page, Back and Forward walk the way back, by keys and the mouse's own buttons, and Ctrl+K finds a show"""
    lib = bed.library(shows=SHOWS)
    root = seeded(bed, lib)
    steps = []
    visited = ["home"]
    for key in ("library", "airing", "downloads", "settings"):
        steps += [{"click": f"rail-{key}"}, on_page(key), {"wait": 200}, {"shot": f"rail-{key}"}]
        visited.append(key)
    for _ in range(len(visited) - 1):
        steps += [{"key": "Alt+Left"}, {"wait": 150}, {"eval": PAGE}]
    steps += [{"key": "Alt+Right"}, {"wait": 150}, {"eval": PAGE}, {"key": "Alt+Right"}, {"wait": 150}, {"eval": PAGE}]
    # The mouse's back and forward buttons, anywhere in the window
    mouse = "Shell.driveMouse(window, {t}, 900, 500, Qt.{b}, 0)"
    for b in ("BackButton", "ForwardButton"):
        steps += [{"eval": mouse.format(t=1, b=b) + "; " + mouse.format(t=3, b=b) + "; true"}, {"wait": 150}, {"eval": PAGE}]
    # The library's own tabs, by their words
    steps += [{"click": "rail-library"}, on_page("library")]
    for page, msg in (("watching", "library-tab-on-my-list"), ("metadata", "library-tab-health"), ("stats", "library-tab-stats"), ("library", "rail-library")):
        steps += [{"click": t(msg), "nth": 1 if page != "library" else 2}, on_page(page), {"wait": 200}, {"shot": f"tab-{page}"}]
    # Every settings tab by its own button
    steps += [{"click": "rail-settings"}, on_page("settings")]
    for tab in TABS:
        steps += [*tap(f"settings-tabs-{tab}"), until(f"frame.item.pageItem.current === {json.dumps(tab)}"), {"wait": 150}, {"shot": f"settings-{tab}"}]
    # Ctrl+K from anywhere: the library with its search taking the keys
    steps += [{"key": "Ctrl+K"}, on_page("library"),
              until("String(window.activeFocusItem).indexOf('QQuickTextInput') === 0 || String(window.activeFocusItem).indexOf('TextInput') >= 0"),
              {"type": "Garden"}, {"wait": 600},
              until("Door.call('ListSeries', {tab: 'All', query: 'Garden', sort: 'Alpha', direction: 'Asc', reveal_hidden: false}).reply.series.length === 1"),
              {"until": "(driver.item || control.running).findWords('The Example Garden').length > 0 && (driver.item || control.running).findWords('Alex Example Adventures').length === 0", "timeout": 5000},
              {"shot": "ctrl-k"}]
    ran = bed.drive(steps, root=root, name="navigation", timeout=500)
    pages = [v for v in ran.values if isinstance(v, str)]
    want = list(reversed(visited[:-1])) + ["library", "airing", "library", "airing"]
    bed.note(f"Back and Forward went {pages}")
    expect(pages == want, f"Back, Forward and the mouse's buttons went {pages}, expected {want}")
    clean(ran)


def player_steps(file_id_js):
    p = "frame.item.pageItem"
    s = [{"eval": f"frame.item.go('player', {{file: {file_id_js}}}); true"},
         until(f"(driver.item || control.running).pageReady('player') && {p}.loaded === true && {p}.duration > 30", 30),
         {"wait": 500}]

    def press(key, js, expect_=True, timeout=5):
        # Waits for the key's effect up to its time, then says whether it came; one key that
        # misses does not hide the rest
        ms = int(timeout * 1000)
        return [{"eval": "vars.k0 = Date.now(); true"}, {"key": key},
                {"until": f"({js}) || Date.now() - vars.k0 > {ms}", "timeout": ms + 5000}, {"eval": f"[{json.dumps(key)}, !!({js})]"}]

    s += [{"eval": f"vars.p = {p}.paused; true"}]
    s += press("Space", f"{p}.paused !== vars.p")
    s += press("k", f"{p}.paused === vars.p")
    s += [{"eval": f"{p}.seekTo(20); true"}, until(f"Math.abs({p}.timePos - 20) < 1.5")]
    s += press("Right", f"{p}.timePos >= 24")
    s += press("Left", f"{p}.timePos < 23")
    s += [{"eval": f"vars.t = {p}.timePos; true"}]
    s += press("l", f"{p}.timePos >= vars.t + 9")
    s += press("j", f"{p}.timePos <= vars.t + 1")
    # The first frame step just after a seek and a pause did not move, in 2.6.0 as here, while
    # a second did; so one step straight to mpv first, then the key on a settled frame
    s += [{"eval": f"{p}.paused || {p}.togglePause(); true"}, until(f"{p}.paused"),
          {"eval": f"vars.k0 = Date.now(); vars.m = {p}.video.getProperty('time-pos'); {p}.video.command(['frame-step']); true"},
          {"until": f"{p}.video.getProperty('time-pos') > vars.m || Date.now() - vars.k0 > 5000", "timeout": 10000},
          {"wait": 300}, {"eval": f"vars.f = {p}.timePos; true"}]
    s += press(".", f"{p}.timePos > vars.f")
    s += [{"eval": f"['frame step', vars.m, vars.f, {p}.timePos, {p}.video.getProperty('estimated-frame-number')]"}]
    s += press(",", f"{p}.timePos < vars.f + 0.04")
    s += press("]", f"{p}.speed === 1.25")
    s += press("[", f"{p}.speed === 1")
    s += press("]", f"{p}.speed === 1.25")
    s += press("Backspace", f"{p}.speed === 1")
    s += [{"eval": f"vars.v = {p}.volume; true"}]
    s += press("Down", f"{p}.volume === vars.v - 5")
    s += press("Up", f"{p}.volume === vars.v")
    s += press("m", "Player.mute === true")
    s += press("m", "Player.mute === false")
    s += [{"eval": f"vars.sid = {p}.sid; true"}]
    s += press("c", f"{p}.sid !== vars.sid")
    s += press("c", f"{p}.sid === vars.sid")
    s += press("z", f"Math.abs({p}.subDelay + 0.1) < 0.001")
    s += press("Shift+Z", f"Math.abs({p}.subDelay) < 0.001")
    s += press("a", f"Math.abs({p}.audioDelay + 0.1) < 0.001")
    s += press("Shift+A", f"Math.abs({p}.audioDelay) < 0.001")
    s += [{"eval": f"{p}.seekTo(2); true"}, until(f"{p}.timePos < 4")]
    s += press("PageDown", f"{p}.timePos >= 18")
    s += press("PageUp", f"{p}.timePos < 4")
    s += [{"eval": f"{p}.seekTo(30); true"}, until(f"{p}.timePos > 28")]
    s += press("Home", f"{p}.timePos < 2")
    s += press("Ctrl+Right", f"{p}.timePos > 2")
    s += press("?", "(driver.item || control.running).findItem('player-keys') !== null")
    s += [{"wait": 300}, {"shot": "player-keys-list"}]
    s += press("?", "(driver.item || control.running).findItem('player-keys') === null")
    # macOS reports full screen before its animation fills the screen, and a key in between
    # lands mid-change, so each waits for the window to reach its size, as a person sees it
    s += [{"eval": "vars.wh = window.height; true"}]
    s += press("f", "window.visibility === Window.FullScreen") + [SETTLE]
    s += press("F11", f"window.visibility !== Window.FullScreen && {BACK}")
    s += [{"eval": "vars.file = frame.item.nav.current.props.file; true"}]
    s += press("n", f"frame.item.nav.current.props.file !== vars.file && {p}.loaded === true", timeout=20)
    s += press("p", f"frame.item.nav.current.props.file === vars.file && {p}.loaded === true", timeout=20)
    s += press("s", f"{p}.loaded === true")
    held = ("[window.visibility, frame.item.escapeStack.entries.map(function(e) { return e.kind }), String(window.activeFocusItem).slice(0, 40)]")
    s += [{"eval": f"['before Escape', {held}, frame.item.nav.current.page]"}]
    s += press("Escape", "frame.item.nav.current.page !== 'player'", timeout=10)
    s += [{"eval": f"['after Escape', {held}, frame.item.nav.current.page]"}]
    return s


@check("frame.keyboard", parts=["frame.keyboard"], timeout=900)
def keyboard(bed):
    """Every key Settings, Keyboard lists does what it says, in the player and on every page"""
    lib = bed.work / "library"
    for n in (1, 2):
        media.rich_clip(lib / "Alex Example Adventures" / f"Alex Example Adventures - {n:02d}.mkv")
    bed.library("library", shows={"Example Street Stories": 2, "The Example Garden": 1})
    root = seeded(bed, lib)
    s = [{"page": "settings", "props": {"tab": "keys"}, "shot": "settings-keys"}]
    s += [{"eval": "Door.call('ListSeries', {tab: 'All', query: 'Adventures', sort: 'Alpha', direction: 'Asc', reveal_hidden: false}).reply.series[0].id", "as": "sid"},
          {"eval": "(function() { var d = Door.call('GetSeries', {series: vars.sid}).reply.detail; var e = d.episodes.slice(); e.sort(function(a, b) { return a.number - b.number }); return e.map(function(x) { return x.file }) })()", "as": "files"}]
    s += player_steps("vars.files[0]")
    # The frame's keys, on the library
    app = []
    app += [{"page": "library"}, on_page("library"), {"wait": 300}]
    app += [{"key": "Ctrl+,"}, on_page("settings"), {"eval": "['Ctrl+,', frame.item.nav.current.page === 'settings']"}]
    app += [{"key": "Alt+Left"}, on_page("library"), {"eval": "['Alt+Left', true]"}]
    app += [{"key": "Alt+Right"}, on_page("settings"), {"eval": "['Alt+Right', true]"}]
    app += [{"key": "Alt+Left"}, on_page("library")]
    app += [{"key": "?"}, until("(driver.item || control.running).findItem('player-keys') !== null"), {"wait": 300}, {"shot": "frame-keys-list"},
            {"eval": "['?', true]"}, {"key": "Escape"}, until("(driver.item || control.running).findItem('player-keys') === null"), {"eval": "['Escape closes it', true]"}]
    app += [{"key": "Ctrl+L"}, until("frame.item.drawerPanel.open === true"), {"eval": "['Ctrl+L', true]"},
            {"key": "Ctrl+L"}, until("frame.item.drawerPanel.open === false")]
    app += [{"key": "Ctrl+J"}, until("!!frame.item.roomSheetPanel && frame.item.roomSheetPanel.visible === true"), {"eval": "['Ctrl+J', true]"},
            {"wait": 300}, {"shot": "ctrl-j"}, {"key": "Escape"}, until("!frame.item.roomSheetPanel.visible")]
    app += [{"key": "/"}, until("String(window.activeFocusItem).indexOf('TextInput') >= 0"), {"eval": "['/', true]"},
            {"key": "Escape"}, {"key": "Escape"}, {"wait": 200}]
    app += [{"key": "Ctrl+F"}, until("String(window.activeFocusItem).indexOf('TextInput') >= 0"), {"eval": "['Ctrl+F', true]"},
            {"key": "Escape"}, {"key": "Escape"}, {"wait": 200}]
    app += [{"page": "settings"}, on_page("settings"), {"key": "Ctrl+K"}, on_page("library"),
            until("String(window.activeFocusItem).indexOf('TextInput') >= 0"), {"eval": "['Ctrl+K', true]"},
            {"key": "Escape"}, {"key": "Escape"}, {"wait": 200}]
    lp = "(driver.item || control.running).findItem('library-page')"
    # A card takes focus by Tab (frame.focus walks that); here the first one is given it
    # straight, since what is tested is the keys that act on a focused card
    tile_focus = ("(function() { var D = (driver.item || control.running), best = null;"
                  " function walk(it) { if (!it || !it.visible) return; if (/^tile-/.test(it.objectName) && D.onScreen(it)) { if (!best) best = it; return }"
                  "  for (var i = 0; i < it.children.length; i++) walk(it.children[i]) }"
                  " walk(frame.item); if (best) best.forceActiveFocus(Qt.TabFocusReason); return !!best })()")
    app += [{"eval": tile_focus, "expect": True}, until("window.activeFocusItem && /^tile-/.test(window.activeFocusItem.objectName)")]
    app += [{"key": "Ctrl+Space"}, until(f"{lp}.pickedIds().length === 1"), {"eval": "['Ctrl+Space', true]"}]
    app += [{"key": "Right"}, {"key": "Right"}, {"key": "Shift+Space"}, until(f"{lp}.pickedIds().length === 3"), {"eval": "['Shift+Space', true]"}]
    picks = f"[{lp}.pickedIds().length, frame.item.escapeStack.entries.length, String(window.activeFocusItem).slice(0, 40)]"
    app += [{"eval": f"['picks before Escape', {picks}]"}, {"eval": "vars.k0 = Date.now(); true"}, {"key": "Escape"},
            {"until": f"{lp}.pickedIds().length === 0 || Date.now() - vars.k0 > 3000", "timeout": 8000},
            {"eval": f"['picks after Escape', {picks}]"}, {"eval": f"['Escape clears the picks', {lp}.pickedIds().length === 0]"},
            {"eval": f"{lp}.clearPicks(); true"}]
    app += [{"key": "Ctrl+A"}, until(f"{lp}.pickedIds().length >= 3"), {"eval": "['Ctrl+A', true]"}, {"wait": 300}, {"shot": "ctrl-a"},
            {"key": "Escape"}, until(f"{lp}.pickedIds().length === 0")]
    app += [{"eval": tile_focus, "expect": True}, until("window.activeFocusItem && /^tile-/.test(window.activeFocusItem.objectName)"),
            {"key": "Shift+F10"}, until("frame.item.escapeStack.entries.length === 1"), {"eval": "['Shift+F10', true]"}, {"wait": 200}, {"shot": "shift-f10"},
            {"key": "Escape"}, until("frame.item.escapeStack.entries.length === 0")]
    app += [{"eval": "vars.wh = window.height; true"}, {"key": "F11"}, until("window.visibility === Window.FullScreen"), {"eval": "['F11', true]"}, SETTLE,
            {"key": "F11"}, until(f"window.visibility !== Window.FullScreen && {BACK}")]
    ran = bed.drive(s + app + [{"key": "Ctrl+Q"}, {"wait": 5000}, {"log": "still open after Ctrl+Q"}],
                    root=root, name="keys", timeout=600, check=False)
    pressed = [v for v in ran.values if isinstance(v, list) and len(v) == 2 and isinstance(v[0], str)]
    bed.note("pressed: " + ", ".join(k for k, ok in pressed if ok))
    bed.note(f"the player around Escape (visibility, escape stack, focus, page): {[v for v in ran.values if isinstance(v, list) and v and str(v[0]).endswith(' Escape') and len(v) == 3]}")
    bed.note(f"picked cards around Escape (picked, escape stack, focus): {[v for v in ran.values if isinstance(v, list) and v and str(v[0]).startswith('picks')]}")
    bed.note(f"frame step (mpv from, key from, key to, frame): {[v for v in ran.values if isinstance(v, list) and v and v[0] == 'frame step']}")
    missed = [k for k, ok in pressed if not ok]
    expect(ran.failure is None, f"a key did not do what it says: {ran.failure}")
    expect(not missed, f"keys that did not do what Settings, Keyboard says: {missed}")
    expect("still open after Ctrl+Q" not in ran.log, "Ctrl+Q did not quit")
    expect(ran.code == 0, f"the app ended with {ran.code} after Ctrl+Q")
    clean(ran)


FOCUS = ("(function() { var f = window.activeFocusItem; if (!f) return null;"
         " var p = f.mapToItem(null, 0, 0);"
         " return [(driver.item || control.running).kindOf(f), f.objectName || '', Math.round(p.x), Math.round(p.y), Math.round(f.width), Math.round(f.height),"
         " ((driver.item || control.running).shown(f) ? 1 : 0) + ((driver.item || control.running).onScreen(f) ? 2 : 0), (driver.item || control.running).wordsOf(f).slice(0, 40)] })()")


@check("frame.focus", parts=["frame.focus"], timeout=900)
def focus(bed):
    """Tab walks the controls of every page and settings tab in reading order, each one seen on screen, and never gets stuck"""
    lib = bed.library(shows=SHOWS)
    places = [("home", {}), ("library", {}), ("watching", {}), ("metadata", {}), ("stats", {}), ("airing", {}), ("downloads", {})]
    places += [("settings", {"tab": tab}) for tab in TABS]
    root = seeded(bed, lib)
    s = []
    marks = []
    for page, props in places:
        name = page + ("-" + props["tab"] if props else "")
        s += [{"page": page, "props": props}, on_page(page), {"wait": 400}, {"eval": f"[{json.dumps(name)}]"}]
        for _ in range(30):
            s += [{"key": "Tab"}, {"eval": FOCUS}]
        s += [{"shot": f"tab-{name}"}]
        marks.append(name)
    ran = bed.drive(s, root=root, name="focus", timeout=800)
    walks, cur = {}, None
    for v in ran.values:
        if isinstance(v, list) and len(v) == 1 and isinstance(v[0], str):
            cur = v[0]
            walks[cur] = []
        elif cur is not None and (v is None or (isinstance(v, list) and len(v) == 8)):
            walks[cur].append(v)
    (bed.out / "focus.json").write_text(json.dumps(walks, indent=1, ensure_ascii=False), encoding="utf-8")
    problems = []
    for name, walk in walks.items():
        stops = [w for w in walk if w]
        if not stops:
            problems.append(f"{name}: Tab never put the focus anywhere")
            continue
        hidden = [w for w in stops if not w[6] & 1]
        if hidden:
            problems.append(f"{name}: Tab landed on something with no size or not drawn: {[(w[0], w[1] or w[7], f'{w[4]}x{w[5]} at {w[2]},{w[3]}') for w in hidden[:4]]}")
        away = [w for w in stops if w[6] & 1 and not w[6] & 2]
        if away:
            problems.append(f"{name}: Tab focused {len(away)} controls out of view and the page did not scroll to them: {[(w[0], w[1] or w[7], f'at {w[2]},{w[3]}') for w in away[:4]]}")
        seen = set()
        cycle = []
        for w in stops:
            key = (w[0], w[1], w[2], w[3])
            if key in seen:
                break
            seen.add(key)
            cycle.append(w)
        stuck = sum(1 for a, b in zip(stops, stops[1:]) if a == b)
        if stuck and len(cycle) > 1:
            problems.append(f"{name}: Tab stayed on {stops[0][0]} {stops[0][1]!r} for {stuck} presses")
        # Reading order inside a column: top to bottom. A move to a column further right, or
        # back to the rail, is the next column or the wrap to the start.
        backs = []
        for a, b in zip(cycle, cycle[1:]):
            if b[2] < 90 or a[2] < 90 or b[2] >= a[2] + a[4] or b[2] + b[4] <= a[2]:
                continue
            if b[3] + b[5] <= a[3] - 4:
                backs.append(f"{a[0]} {a[1] or a[7]!r} at y {a[3]} then {b[0]} {b[1] or b[7]!r} at y {b[3]}")
        if backs:
            problems.append(f"{name}: Tab goes back up the page: {backs[:3]}")
        bed.note(f"{name}: {len(cycle)} stops")
    expect(not problems, "\n".join(problems))
    clean(ran)


@check("frame.activity", parts=["frame.activity"], timeout=600)
def activity(bed):
    """Activity lists a scan and a failed folder, and the error's words can be read whole"""
    lib = bed.library(shows=SHOWS)
    gone = bed.work / "Alex Example Gone"
    gone.mkdir()
    s = add(lib)
    s += [call("AddSource", {"path": str(gone)}, "second"), jobs_done()]
    # A folder that vanishes under the app is the error a person meets
    s += [{"eval": "true", "log": "removing the folder"}]
    ran0 = bed.drive(s, root=bed.root(), name="setup", timeout=300)
    clean(ran0)
    gone.rmdir()
    s = [call("Rescan", {}, "rescan"), jobs_done(),
         {"key": "Ctrl+L"}, until("frame.item.drawerPanel.open === true"), {"wait": 800},
         {"shot": "activity"}, {"texts": "activity"},
         {"eval": "Door.call('RecentEvents', {limit: 50}).reply"}]
    ran = bed.drive(s, root=bed.root(), name="activity", timeout=300)
    texts = ran.texts.get("activity", [])
    drawer = [x for x in texts if "activity" in x["p"].lower() or "drawer" in x["p"].lower()]
    rows = drawer or texts
    events = ran.values[-1]
    (bed.out / "events.json").write_text(json.dumps(events, indent=1, ensure_ascii=False), encoding="utf-8")
    bed.note(f"{len(rows)} pieces of text in the drawer")
    words = " ".join(x["t"] for x in rows)
    expect("Gone" in words or "gone" in words or "missing" in words.lower() or "Alex Example Gone" in json.dumps(events),
           f"the vanished folder shows nowhere in Activity: {words[:600]}")
    cut = [x for x in rows if x["cut"]]
    expect(not cut, f"cut words in Activity: {[x['t'] for x in cut][:5]}")
    clean(ran)


ROOM = "anibeam://room/K7QM2X"
MAGNET = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=Alex%20Example%2001"
REPO = "anibeam://add-repo?url=https%3A%2F%2Fexample.com%2Findex.min.json"


@check("frame.instance", on=("linux",), parts=["frame.instance", "frame.links"], timeout=600)
def instance(bed):
    """A second start hands its room, magnet and source list link to the open window and leaves.
    Linux only: the hand-off is D-Bus, which a Mac has only with Homebrew's dbus
    (apps/desktop/src/dbus/instance.rs), and the link types are claimed only on Linux
    (apps/desktop/src/scheme.rs)."""
    root = bed.root()
    with bed.window(root=root, name="first") as w:
        w.until("frame.item && frame.item.firstPagePainted", 60)
        if w.eval("!!frame.item.onboardingPanel && frame.item.onboardingPanel.visible"):
            w.run([{"until": "(driver.item || control.running).findItem('onboarding-skip-all') !== null", "timeout": 15000}, {"click": "onboarding-skip-all"}])
        w.until("!frame.item.onboardingPanel || !frame.item.onboardingPanel.visible", 10)
        results = []
        for link, js, shot in (
            (ROOM, "!!frame.item.room.waiting && frame.item.room.waiting.code === 'K7QM2X' || frame.item.room.busy === 'join' || frame.item.room.inRoom || frame.item.room.error !== ''", "room"),
            (MAGNET, f"frame.item.nav.current.page === 'downloads' && frame.item.pageItem.query === {json.dumps(MAGNET)}", "magnet"),
            (REPO, "frame.item.nav.current.page === 'settings' && !!frame.item.repoLink && frame.item.repoLink.url === 'https://example.com/index.min.json'", "repo"),
        ):
            done = bed.app.run("--root", root, link, timeout=30, check=False)
            results.append(f"{shot}: second start exited {done.returncode}")
            expect(done.returncode == 0, f"a second start with {link[:40]} exited {done.returncode}: {(done.stdout + done.stderr)[-800:]}")
            w.until(js, 15)
            w.shot(f"handed-{shot}")
            w.run([{"key": "Escape", "focus": True}, {"wait": 300}])
        # A plain second start leaves the first one as the only window
        done = bed.app.run("--root", root, timeout=30, check=False)
        expect(done.returncode == 0, f"a plain second start exited {done.returncode}")
        expect(w.process.poll() is None, "the first window closed when a second start came")
        bed.note("; ".join(results))


@check("frame.instance.windows", on=("windows",), parts=["frame.instance"], timeout=300)
def instance_windows(bed):
    """On Windows, with no `anibeam ctl`: a second start while a window is open leaves with 0
    and the first window stays"""
    root = bed.root()
    out = bed.out
    script = out / "first.json"
    script.write_text(json.dumps([until("frame.item && frame.item.nav && frame.item.nav.current", 60),
                                  {"log": "ready for a second start"}, {"wait": 20000}, {"shot": "after"}]), encoding="utf-8")
    log = out / "first.log"
    with open(log, "wb") as f:
        first = subprocess.Popen([str(bed.app.exe), "--root", str(root), "--drive", str(script), "--out", str(out)],
                                 env=bed.app.env(), stdout=f, stderr=f, stdin=subprocess.DEVNULL)
    try:
        end = time.monotonic() + 90
        while "ready for a second start" not in log.read_text("utf-8", "replace"):
            expect(first.poll() is None, f"the first window closed: {log.read_text('utf-8', 'replace')[-1500:]}")
            expect(time.monotonic() < end, "the first window never got ready")
            time.sleep(0.5)
        done = bed.app.run("--root", root, timeout=30, check=False)
        bed.note(f"a second start exited {done.returncode}: {(done.stdout + done.stderr).strip()[-300:]}")
        expect(first.poll() is None, "the first window closed when a second start came")
        expect(done.returncode == 0, f"a second start while a window is open exited {done.returncode}, so a person who starts Anibeam again sees nothing: {(done.stdout + done.stderr)[-600:]}")
        first.wait(timeout=60)
    finally:
        if first.poll() is None:
            first.kill()


@check("frame.links", parts=["frame.links"], timeout=600)
def links(bed):
    """The app started with a room, a magnet or a source list link opens it where it belongs"""
    cases = [
        (ROOM, "!!frame.item.room.waiting && frame.item.room.waiting.code === 'K7QM2X' || frame.item.room.busy === 'join' || frame.item.room.inRoom || frame.item.room.error !== ''", "room"),
        (MAGNET, f"frame.item.nav.current.page === 'downloads' && frame.item.pageItem.query === {json.dumps(MAGNET)}", "magnet"),
        (REPO, "frame.item.nav.current.page === 'settings' && !!frame.item.repoLink && frame.item.repoLink.url === 'https://example.com/index.min.json'", "repo"),
        ("anibeam://add-repo?url=http%3A%2F%2Fexample.com%2Findex.json", "!!frame.item.repoLink && frame.item.repoLink.refused !== ''", "repo-refused"),
    ]
    for link, js, name in cases:
        ran = bed.drive([until(js, 20), {"wait": 600}, {"shot": name}], root=bed.root(name), name=name, args=[link], timeout=120)
        clean(ran)


def overflow_js():
    """Items that reach past the window's right or bottom edge without a clipping parent."""
    return ("(function() { var W = window.width, H = window.height, out = [];"
            " function walk(it, clipped) { if (!it || !it.visible || it.opacity === 0) return;"
            "  if (it.width > 0 && it.height > 0 && !clipped) { var p = it.mapToItem(null, 0, 0);"
            "   if ((p.x + it.width > W + 2 || p.x < -2) && (it.text !== undefined || it.objectName)) out.push([(driver.item || control.running).kindOf(it), it.objectName || String(it.text || '').slice(0, 30), Math.round(p.x), Math.round(p.x + it.width)]) }"
            "  var k = it.children; for (var i = 0; i < k.length; i++) walk(k[i], clipped || it.clip) }"
            " walk(frame.item, false); return out.slice(0, 20) })()")


@check("frame.sizes", parts=["frame.sizes"], timeout=1500)
def sizes(bed):
    """Every page fits windows from 640x480 to 3840x2160: nothing past the edge, no words over words, no words cut in a wide box"""
    lib = bed.library(shows=SHOWS)
    root = seeded(bed, lib)
    pages = ["home", "library", "watching", "metadata", "stats", "airing", "downloads"]
    problems = []
    for w, h in ((640, 480), (800, 600), (1280, 720), (1920, 1080), (3840, 2160)):
        s = [{"eval": "['min', window.minimumWidth, window.minimumHeight]"}]
        # A hover tip the pointer left up is the frame's overlay, not the page's layout
        look = lambda name: {"eval": f"(frame.item.hideTip(), [{json.dumps(name)}, {overflow_js()}, {CUT}, {OVERLAP}])"}
        for p in pages:
            s += [{"page": p, "shot": f"{w}x{h}-{p}", "timeout": 30000, "settle": 600}, look(p)]
        for tab in ("appearance", "player", "downloads", "about"):
            s += [{"page": "settings", "props": {"tab": tab}, "shot": f"{w}x{h}-settings-{tab}", "timeout": 30000, "settle": 600}, look("settings-" + tab)]
        s += [{"eval": "[window.width, window.height]"}]
        ran = bed.drive(s, root=root, name=f"{w}x{h}", size=(w, h), timeout=600)
        got = ran.values[-1]
        if got != [w, h] and bed.platform in ("macos", "windows") and w > 1000:
            bed.note(f"{w}x{h} does not fit this runner's screen; the window is {got[0]}x{got[1]}")
            clean(ran)
            continue
        if w == 640:
            bed.note(f"the window's minimum size is {ran.values[0][1]}x{ran.values[0][2]}")
        if got != [w, h]:
            problems.append(f"asked for {w}x{h}, the window is {got[0]}x{got[1]}")
        for v in ran.values[1:-1]:
            if not (isinstance(v, list) and len(v) == 4):
                continue
            name, past, cut, over = v
            if past:
                problems.append(f"{w}x{h} {name}: past the window's edge {past[:4]}")
            if over:
                problems.append(f"{w}x{h} {name}: words drawn over words {over[:4]}")
            # A show's title cut to its card is by design; the app's own words cut are not
            wide = [c for c in cut if (c[4] == "over" or c[3] > 140) and own_words("en", c[0])]
            if cut:
                bed.note(f"{w}x{h} {name}: {len(cut)} cut, such as {[c[0] for c in cut[:3]]}")
            if wide and w >= 1280:
                problems.append(f"{w}x{h} {name}: words cut {[(c[0], c[3], c[4]) for c in wide[:4]]}")
        clean(ran)
    expect(not problems, "\n".join(problems[:40]))


# The scroll position of the list under the point the wheel turns at
FLICK = ("(function(x, y) { var last = null;"
         " function walk(it) { if (!it || !it.visible || it.opacity === 0) return;"
         "  var p = it.mapFromItem(null, x, y), inside = p.x >= 0 && p.y >= 0 && p.x < it.width && p.y < it.height;"
         "  if (inside && it.contentY !== undefined && it.flicking !== undefined && it.contentHeight > it.height + 1) last = it;"
         "  if (!inside && it.clip) return;"
         "  for (var i = 0; i < it.children.length; i++) walk(it.children[i]) }"
         " walk(window.contentItem);"
         " return last ? [Math.round(last.contentY), Math.round(last.contentHeight - last.height)] : null })(%d, %d)")


@check("frame.scroll", parts=["frame.scroll"], timeout=900)
def scroll(bed):
    """On every page that scrolls one wheel notch moves 100 px, and five quick notches move 500 px with none lost"""
    many = {f"Example Show {n:03d}": 1 for n in range(1, 161)}
    lib = bed.work / "many"
    for show in many:
        media.clip(lib / show / f"{show} - 01.mkv", cache=bed.clips, seconds=1, size="160x90")
    root = seeded(bed, lib)
    places = [("library", {}), ("home", {}), ("watching", {}), ("metadata", {}), ("stats", {}), ("airing", {}), ("downloads", {})]
    places += [("settings", {"tab": tab}) for tab in TABS]
    x, y = 820, 520
    pos = FLICK % (x, y)
    s = []
    for page, props in places:
        name = page + ("-" + props["tab"] if props else "")
        s += [{"page": page, "props": props}, on_page(page, 30), {"wait": 800},
              {"eval": f"[{json.dumps(name)}, {pos}]"},
              {"wheel": [x, y, -120]}, {"wait": 500}, {"eval": f"['one', {pos}]"}]
        s += [{"wheel": [x, y, -120]} for _ in range(5)]
        s += [{"wait": 700}, {"eval": f"['five', {pos}]"}, {"shot": f"scrolled-{name}"},
              {"wheel": [x, y, 120]}, {"wait": 500}, {"eval": f"['up', {pos}]"}]
    ran = bed.drive(s, root=root, name="wheel", size=(1280, 800), timeout=700)
    rows, problems, cur = {}, [], None
    for v in ran.values:
        if isinstance(v, list) and len(v) == 2 and v[0] not in ("one", "five", "up"):
            cur = v[0]
            rows[cur] = {"start": v[1]}
        elif isinstance(v, list) and len(v) == 2 and cur:
            rows[cur][v[0]] = v[1]
    (bed.out / "wheel.json").write_text(json.dumps(rows, indent=1), encoding="utf-8")
    scrolled = 0
    for name, r in rows.items():
        if not r["start"]:
            bed.note(f"{name}: nothing to scroll under the pointer")
            continue
        scrolled += 1
        (y0, most), one, five, up = r["start"], r["one"][0], r["five"][0], r["up"][0]
        bed.note(f"{name}: {y0} -> {one} -> {five} -> {up} of {most}")
        if one - y0 != min(100, most - y0):
            problems.append(f"{name}: one notch moved {one - y0} px")
        if five - one != min(500, most - one):
            problems.append(f"{name}: five quick notches moved {five - one} px of {min(500, most - one)}")
        if five - up != min(100, five):
            problems.append(f"{name}: a notch up moved {five - up} px")
    expect(scrolled >= 5, f"only {scrolled} pages had anything to scroll")
    expect(not problems, "\n".join(problems))
    clean(ran)


# Every LazyTile a person can see now, as [in view, of them with no card in them]
BLANKS = ("(function() { var seen = 0, blank = 0;"
          " function walk(it) { if (!it || !it.visible) return;"
          "  if (it.sourceComponent !== undefined && it.seen !== undefined && it.spends) {"
          "   var p = it.mapToItem(null, 0, 0);"
          "   if (it.width > 0 && it.height > 0 && p.y + it.height > 140 && p.y < window.height - 20) { seen++; if (!it.item) blank++ } }"
          "  for (var i = 0; i < it.children.length; i++) walk(it.children[i]) }"
          " walk(window.contentItem); return [seen, blank] })()")


@check("frame.scroll.far", on="linux", parts=["frame.scroll"], timeout=1500)
def far(bed):
    """Jumping far down a long library in sections, and down a long Downloads page, leaves no card in view blank"""
    lib = bed.work / "long"
    for n in range(1, 321):
        show = f"Example Show {n:03d}"
        media.clip(lib / show / f"{show} - 01.mkv", cache=bed.clips, seconds=1, size="160x90")
    root = seeded(bed, lib)
    mark = ("(function() { Door.call('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: false})"
            ".reply.series.forEach(function(c, i) { if (i % 2) Door.call('MarkEpisode', {series: c.id, episode: 1}) }); return true })()")
    bed.drive([{"eval": mark, "expect": True}, {"wait": 1500}], root=root, name="mark", timeout=300)
    x, y = 820, 520
    pos = FLICK % (x, y)
    s = []
    for page, props in (("library", {"arrange": "WatchState"}), ("downloads", {})):
        s += [{"page": page, "props": props}, on_page(page, 30), {"wait": 1000}, {"hover": [x, y]}]
        for stop, notches in (("near", 25), ("end", 400), ("back", -200)):
            s += [{"wheel": [x, y, -120 * notches]}, {"wait": 1500}, {"eval": f"['{page}-{stop}', {pos}, {BLANKS}]"},
                  {"shot": f"{page}-{stop}"}]
    ran = bed.drive(s, root=root, name="far", size=(1280, 800), timeout=400)
    rows = [v for v in ran.values if isinstance(v, list) and len(v) == 3]
    expect(len(rows) == 6, f"only {len(rows)} of 6 stops were reached")
    for name, at, (seen, blank) in rows:
        bed.note(f"{name}: at {at}, {seen} cards in view, {blank} blank")
    expect(all(at and seen for _, at, (seen, _) in rows), f"a stop had nothing to scroll or no card: {rows}")
    expect(any(at[0] > 5000 for _, at, _ in rows), f"no stop was far down: {rows}")
    left = [f"{name}: {blank} of {seen} cards in view are blank" for name, _, (seen, blank) in rows if blank]
    expect(not left, "\n".join(left))
    clean(ran)
