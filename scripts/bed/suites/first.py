"""The first run: onboarding by real clicks, the tour, and What's new."""

import json
import time

from kit import check, expect
from kit.older import release
from kit.scene import KIT, skip_onboarding, tap

OB = "frame.item.onboardingPanel"
# Skip setup is drawn a moment after onboarding shows
SKIP_READY = {"until": "(driver.item || control.running).findItem('onboarding-skip-all') !== null", "timeout": 15000}
TOUR = "frame.item.tourPanel"
WINDOWS = ("linux", "macos")
SHOWS = {"Alex Example Adventures": 2, "Example Street Stories": 2}


def step_key(w):
    return w.eval(f"{OB}.steps[{OB}.step].key")


def click_to(w, target, key, timeout=15):
    """Clicks and waits for the walkthrough to stand on the step called `key`."""
    w.run([{"click": target}, {"until": f"{OB}.steps[{OB}.step].key === {json.dumps(key)}", "timeout": timeout * 1000}])


def frame_up(w, timeout=60):
    w.until("frame.item && frame.item.notesStarted && frame.item.firstPagePainted", timeout)


def stays(w, js, seconds=4.0):
    """True when the JS holds every quarter second for `seconds`: proof that something did not
    open, which no single look can give."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if not w.eval(f"!!({js})"):
            return False
        time.sleep(0.25)
    return True


@check("first.onboarding", on=WINDOWS, parts=["first.onboarding"], timeout=900)
def onboarding(bed):
    """A plain first start opens onboarding by itself, every step works by clicks, it comes back at the step it was closed on, and stays closed once done"""
    root = bed.root()
    lib = bed.library(shows=SHOWS)
    with bed.window(root=root, name="first-start") as w:
        w.until(f"!!{OB} && {OB}.visible", 60)
        expect(w.eval(f"{OB}.step") == 0, "onboarding did not open on its first step")
        w.shot("01-welcome")

        # The language picker on the first step switches the words at once, and back
        english = w.eval("(driver.item || control.running).findItem('onboarding-title').text")
        w.run([{"eval": "words.pick('de'); true"}, {"until": f"(driver.item || control.running).findItem('onboarding-title').text !== {json.dumps(english)}"}])
        german = w.eval("(driver.item || control.running).findItem('onboarding-title').text")
        w.shot("02-welcome-german")
        w.run([{"eval": "words.pick('en'); true"}, {"until": f"(driver.item || control.running).findItem('onboarding-title').text === {json.dumps(english)}"}])
        bed.note(f"title in English {english!r}, in German {german!r}")

        click_to(w, "onboarding-continue", "library")
        expect(w.eval("(driver.item || control.running).findItem('onboarding-continue').enabled") is False,
               "Continue on the library step is enabled with no folder added")
        w.shot("03-library-empty")
        click_to(w, "onboarding-back", "welcome")
        click_to(w, "onboarding-continue", "library")
        # The folder picker is the system's own dialog, which no script can click; the button
        # behind it hands the chosen path to addFolder, as here
        expect(w.eval(f"{OB}.addFolder({json.dumps(str(lib))})") is True, "the folder was refused")
        w.until(f"{OB}.seriesCount >= {len(SHOWS)} && {OB}.scanJob === null", 120)
        w.shot("04-library-found")
        click_to(w, "onboarding-continue", "lists")
        w.shot("05-lists")
        click_to(w, "onboarding-skip", "downloads")
        w.shot("06-downloads")
        w.run([{"click": "onboarding-mode-Existing"}, {"until": f"{OB}.torrentMode === 'Existing'"}])
        w.run([{"click": "onboarding-mode-Auto"}, {"until": f"{OB}.torrentMode === 'Auto'"},
               {"until": "Door.call('GetDownloads', {}).reply.status.settings.torrent_mode", "expect": "Auto"}])
        # Escape steps back and never throws the walkthrough away
        w.run([{"key": "Escape", "focus": True}, {"until": f"{OB}.steps[{OB}.step].key === 'lists'"}])
        expect(w.eval(f"{OB}.visible") is True, "Escape closed onboarding instead of stepping back")
        click_to(w, "onboarding-continue", "downloads")
        # Closed half way, as a person closes the window
    with bed.window(root=root, name="opened-again") as w:
        w.until(f"!!{OB} && {OB}.visible", 60)
        at = step_key(w)
        w.shot("07-opened-again")
        expect(at == "downloads", f"opened again on the {at!r} step, closed on downloads")
        click_to(w, "onboarding-continue", "together")
        w.run([{"click": "onboarding-room-name-field"}, {"key": "Ctrl+A", "focus": True}, {"type": "Alex Example", "focus": True}])
        w.shot("08-together")
        click_to(w, "onboarding-continue", "host")
        name = w.eval("Door.preferences.room_name")
        expect(name == "Alex Example", f"the room name typed on the step was kept as {name!r}")
        w.shot("09-host")
        click_to(w, "onboarding-skip", "devices")
        w.shot("10-devices")
        click_to(w, "onboarding-continue", "ready")
        w.shot("11-ready")
        w.run([{"click": "onboarding-continue"}, {"until": f"!{OB}.visible"}])
        page = w.eval("frame.item.nav.current.page")
        expect(page == "home", f"Open the app landed on {page}")
        w.shot("12-after")
    with bed.window(root=root, name="third-start") as w:
        frame_up(w)
        expect(stays(w, f"!{OB} || !{OB}.visible"), "onboarding opened again after it was finished")
        # By hand from Settings, Advanced
        w.run([{"page": "settings", "props": {"tab": "advanced"}}, {"until": "(driver.item || control.running).findItem('about-run-setup') !== null", "timeout": 15000},
               *tap("about-run-setup"), {"until": f"!!{OB} && {OB}.visible && {OB}.step === 0"}])
        w.shot("13-from-settings")
        w.run([SKIP_READY, {"click": "onboarding-skip-all"}, {"until": f"!{OB}.visible"}])


@check("first.onboarding.skip", on=WINDOWS, parts=["first.onboarding"], timeout=600)
def onboarding_skip(bed):
    """Skip setup on the first step closes onboarding for good"""
    root = bed.root()
    with bed.window(root=root, name="first-start") as w:
        w.until(f"!!{OB} && {OB}.visible", 60)
        w.run([SKIP_READY, {"click": "onboarding-skip-all"}, {"until": f"!{OB}.visible"}])
        page = w.eval("frame.item.nav.current.page")
        expect(page == "home", f"Skip setup landed on {page}")
        w.shot("skipped")
    with bed.window(root=root, name="again") as w:
        frame_up(w)
        expect(stays(w, f"!{OB} || !{OB}.visible"), "onboarding opened again after Skip setup")
        w.shot("second-start")


@check("first.onboarding.steps", parts=["first.onboarding"], timeout=600)
def onboarding_steps(bed):
    """Every onboarding step answers its clicks, from Settings, on every desktop"""
    lib = bed.library(shows=SHOWS)
    ob = OB
    steps = [
        {"page": "settings", "props": {"tab": "advanced"}},
        {"until": "(driver.item || control.running).findItem('about-run-setup') !== null", "timeout": 15000},
        *tap("about-run-setup"),
        {"until": f"!!{ob} && {ob}.visible && {ob}.step === 0", "timeout": 15000},
        {"wait": 400}, {"shot": "01-welcome"},
        {"click": "onboarding-continue"}, {"until": f"{ob}.step === 1"},
        {"eval": "(driver.item || control.running).findItem('onboarding-continue').enabled", "expect": False},
        {"eval": f"{ob}.addFolder({json.dumps(str(lib))})", "expect": True},
        {"until": f"{ob}.seriesCount >= {len(SHOWS)} && {ob}.scanJob === null", "timeout": 120000},
        {"shot": "02-library"},
        {"click": "onboarding-continue"}, {"until": f"{ob}.step === 2"},
        {"click": "onboarding-back"}, {"until": f"{ob}.step === 1"},
        {"click": "onboarding-continue"}, {"until": f"{ob}.step === 2"},
        {"click": "onboarding-skip"}, {"until": f"{ob}.step === 3"},
        {"click": "onboarding-mode-Existing"}, {"until": f"{ob}.torrentMode === 'Existing'"},
        {"click": "onboarding-mode-Auto"}, {"until": f"{ob}.torrentMode === 'Auto'"},
        {"shot": "03-downloads"},
        {"click": "onboarding-continue"}, {"until": f"{ob}.step === 4"},
        {"click": "onboarding-room-name-field"}, {"key": "Ctrl+A"}, {"type": "Alex Example"},
        {"click": "onboarding-continue"}, {"until": f"{ob}.step === 5"},
        {"eval": "Door.preferences.room_name", "expect": "Alex Example"},
        {"click": "onboarding-skip"}, {"until": f"{ob}.step === 6"},
        {"click": "onboarding-continue"}, {"until": f"{ob}.step === 7"},
        {"wait": 300}, {"shot": "04-ready"},
        {"click": "onboarding-continue"}, {"until": f"!{ob}.visible"},
        {"eval": "frame.item.nav.current.page", "expect": "home"},
    ]
    ran = bed.drive(steps, root=bed.root(), name="steps", timeout=400)
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


def rest(target):
    """The card and spotlight have come to rest, and on this stop's target: they are
    aimed anew a moment after a page opens, so resting alone can still be the last stop's place."""
    return (f"(function() {{ var t = {TOUR}, it = (driver.item || control.running).findItem({json.dumps(target)});"
            " if (Math.abs(t.cardX - t.toCardX) >= 1 || Math.abs(t.cardY - t.toCardY) >= 1 || Math.abs(t.spotY - t.toSpotY) >= 1) return false;"
            " if (!it) return true;"
            " var c = it.mapToItem(t, it.width / 2, it.height / 2);"
            " return c.x >= t.toSpotX && c.x <= t.toSpotX + t.toSpotW && c.y >= t.toSpotY && c.y <= t.toSpotY + t.toSpotH })()")


@check("first.tour", on=WINDOWS, parts=["first.tour"], timeout=600)
def tour(bed):
    """The tour follows onboarding, visits every stop, stays done, and runs again from Settings"""
    root = bed.root()
    with bed.window(root=root, name="tour") as w:
        w.until(f"!!{OB} && {OB}.visible", 60)
        w.run([{"until": "(driver.item || control.running).findItem('onboarding-skip-all') !== null", "timeout": 15000},
               {"click": "onboarding-skip-all"}, {"until": f"!{OB}.visible"}])
        w.until(f"!!{TOUR} && {TOUR}.active", 20)
        stops = w.eval(f"{TOUR}.stops.map(function(s) {{ return [s.page, s.tab, s.target] }})")
        bed.note(f"{len(stops)} stops")
        seen, covered = [], []
        for i, (page, tab, target) in enumerate(stops):
            w.until(f"{TOUR}.step === {i} && frame.item.nav.current.page === {json.dumps(page)}", 15)
            # The spotlight lands on its target, not the whole-screen fallback
            spot = w.until(f"{TOUR}.hasSpot ? [{TOUR}.spotX, {TOUR}.spotY, {TOUR}.spotW, {TOUR}.spotH] : false", 10)
            seen.append(f"{i + 1} {page}{'/' + tab if tab else ''} {target} at {[round(v) for v in spot]}")
            # The picture and the click wait for the card and the spotlight to come to rest
            w.until(rest(target), 10)
            box = w.eval(f"(function() {{ var c = (driver.item || control.running).findItem('tour-card'), t = {TOUR};"
                         f" return [t.cardX, t.cardY, c.width, c.height, t.spotX, t.spotY, t.spotW, t.spotH] }})()")
            cx, cy, cw, ch, sx, sy, sw, sh = box
            over_w, over_h = min(cx + cw, sx + sw) - max(cx, sx), min(cy + ch, sy + sh) - max(cy, sy)
            if over_w > 4 and over_h > 4:
                covered.append(f"stop {i + 1} ({target}): the card covers {round(over_w)}x{round(over_h)} px of its spotlight")
            w.shot(f"stop-{i + 1:02d}-{page}{'-' + tab if tab else ''}")
            if i == 2:
                # The card's own Back, then on again
                back = ("(function() { var c = (driver.item || control.running).findItem('tour-card');"
                        " function walk(it) { if (it.msg === 'action-back') return it;"
                        "  for (var i = 0; i < it.children.length; i++) { var r = walk(it.children[i]); if (r) return r } return null }"
                        " return vars.press(walk(c)) })()")
                w.run([{"eval": KIT}, {"eval": back, "expect": True}, {"wait": 40}, {"eval": "vars.release(); true"}, {"until": f"{TOUR}.step === 1"}])
                w.until(f"frame.item.nav.current.page === {json.dumps(stops[1][0])} && {rest(stops[1][2])}", 10)
                w.shot("after-back")
                state = ("(function() { var b = (driver.item || control.running).findItem('tour-next'), p = b.mapToItem(null, b.width / 2, b.height / 2),"
                         " h = window.contentItem.childAt(p.x, p.y); return [" + TOUR + ".step, " + TOUR + ".active, frame.item.nav.current.page,"
                         " Math.round(p.x), Math.round(p.y), b.visible, b.enabled, String(h), String(window.activeFocusItem)] })()")
                bed.note(f"after Back (step, active, page, Next at, visible, enabled, item there, focus): {w.eval(state)}")
                w.run([{"click": "tour-next"}, {"wait": 500}])
                bed.note(f"after Next: {w.eval(state)}")
                w.run([{"until": f"{TOUR}.step === 2"}])
            w.run([{"click": "tour-next"}])
            moved = w.until(f"{TOUR}.step !== {i} || !{TOUR}.active ? [{TOUR}.step, {TOUR}.active, frame.item.nav.current.page] : false", 10)
            expect(moved[0] == i + 1 or (i == len(stops) - 1 and not moved[1]), f"Next on stop {i + 1} led to {moved}")
        w.until(f"!{TOUR}.active && frame.item.nav.current.page === 'home'", 15)
        bed.note("; ".join(seen))
        # Its keys: Right and Left move it, as the card says nothing of the mouse
        w.run([{"eval": "frame.item.startTour(true); true"}, {"until": f"{TOUR}.active && {TOUR}.step === 0"}])
        keys = []
        for key, want in (("Right", 1), ("Right", 2), ("Left", 1), ("Left", 0)):
            w.run([{"key": key, "focus": True}, {"wait": 600}])
            keys.append((key, want, w.eval(f"{TOUR}.step")))
        w.run([{"key": "Escape", "focus": True}, {"until": f"!{TOUR}.active"}])
        bed.note(f"keys (pressed, wanted step, got step): {keys}")
    with bed.window(root=root, name="again") as w:
        frame_up(w)
        expect(stays(w, f"(!{TOUR} || !{TOUR}.active) && (!{OB} || !{OB}.visible)"), "the tour or onboarding came back on the next start")
        w.run([{"page": "settings", "props": {"tab": "advanced"}}, {"until": "(driver.item || control.running).findItem('about-run-tour') !== null", "timeout": 15000},
               *tap("about-run-tour"), {"until": f"{TOUR}.active && {TOUR}.step === 0", "timeout": 15000}])
        w.shot("from-settings")
        w.run([{"key": "Escape", "focus": True}, {"until": f"!{TOUR}.active"}])
    expect(not covered, "\n".join(covered))
    wrong = [k for k in keys if k[1] != k[2]]
    expect(not wrong, f"the tour's arrow keys missed: {wrong} (key, step wanted, step it stood on)")


def notes_open(w):
    return w.eval("!!frame.item.notesPanel && frame.item.notesPanel.visible === true")


@check("first.whatsnew", on=WINDOWS, parts=["first.whatsnew"], timeout=900)
def whatsnew(bed):
    """After an update from 2.6.0 What's new opens once by itself, and again by hand from Settings"""
    root = bed.root()
    old = release(bed, "v2.6.0")
    # 2.6.0 used for a while on this root: a library and a start or two
    lib = bed.library(shows=SHOWS)
    bed.note(f"before: {old.version()}")
    with old.window(out=bed.out, root=root, name="on-2.6.0") as w:
        w.until("frame.item && frame.item.nav && frame.item.nav.current", 90)
        skip_onboarding(w)
        w.call("AddSource", {"path": str(lib)})
        w.shot("on-2.6.0")
    with bed.window(root=root, name="updated") as w:
        frame_up(w)
        opened = False
        end = time.monotonic() + 15
        while time.monotonic() < end and not opened:
            opened = notes_open(w)
            time.sleep(0.25)
        state = w.eval("JSON.stringify(Shell.whatsNew('', ''))")
        bed.note(f"Shell.whatsNew on the updated root: {str(state)[:600]}")
        w.shot("first-start-after-update")
        # By hand, wherever the automatic one stands
        if opened:
            w.run([{"click": "whats-new-got-it"}, {"until": "!frame.item.notesPanel.visible"}])
        w.run([{"page": "settings", "props": {"tab": "about"}}, {"until": "(driver.item || control.running).findItem('data-whats-new') !== null", "timeout": 15000},
               *tap("data-whats-new"), {"until": "frame.item.notesPanel && frame.item.notesPanel.visible"}])
        versions = w.eval("frame.item.notesPanel.view.versions.map(function(v) { return v.version })")
        w.shot("by-hand")
        bed.note(f"by hand it lists {versions}")
        expect(versions, "What's new opened by hand with no versions in it")
        w.run([{"click": "whats-new-got-it"}, {"until": "!frame.item.notesPanel.visible"}])
    with bed.window(root=root, name="third-start") as w:
        frame_up(w)
        expect(stays(w, "!frame.item.notesPanel || !frame.item.notesPanel.visible"), "What's new opened again on the start after it was read")
    expect(opened, "What's new did not open by itself on the first start after updating from 2.6.0. "
                   "apps/desktop/CHANGELOG.md has no lines under this version, and the shell opens it only for a version with lines")


@check("first.whatsnew.hand", parts=["first.whatsnew"], timeout=300)
def whatsnew_hand(bed):
    """What's new opens from Settings, About and lists the newest notes, on every desktop"""
    ran = bed.drive([
        {"page": "settings", "props": {"tab": "about"}},
        {"until": "(driver.item || control.running).findItem('data-whats-new') !== null", "timeout": 15000},
        *tap("data-whats-new"),
        {"until": "frame.item.notesPanel && frame.item.notesPanel.visible"},
        {"wait": 600}, {"shot": "whats-new"},
        {"eval": "frame.item.notesPanel.view.versions.map(function(v) { return [v.version, (v.blocks || v.lines || []).length] })"},
        {"click": "whats-new-got-it"},
        {"until": "!frame.item.notesPanel.visible"},
    ], root=bed.root(), name="whats-new")
    versions = ran.values[-1] if ran.values else []
    bed.note(f"versions and their blocks: {json.dumps(versions)[:500]}")
    expect(versions, "What's new lists no versions")
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
