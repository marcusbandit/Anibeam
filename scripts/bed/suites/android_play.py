"""Watching on Android: an episode on the phone itself, and one a computer on the same runner
streams to it. The computer is the desktop app of the same nightly."""

import json
import os
import pathlib
import re
import sqlite3
import time

from kit import App, Blocked, Failed, call, check, expect, jobs_done
from kit import media
from kit.android import PKG, Phone, alike, picture, words
from suites.android import HELD, at_home, dump, fresh, go, no_trouble, seam_trouble, through_intro

W = words()
SHOWS = {"Sousou no Frieren": 3, "Mushishi": 2}
DESKTOP = pathlib.Path(os.environ.get("ANIBEAM_DESKTOP", "/usr/bin/anibeam"))
PORT = 8790


def local_library(phone, bed):
    """Episodes in the app's own folder, where its downloads land."""
    lib = bed.work / "Anime"
    for show, n in SHOWS.items():
        for e in range(1, n + 1):
            media.clip(lib / show / f"{show} - {e:02d}.mkv", cache=bed.clips, seconds=60)
    phone.push_files(lib, "")


def first_word(title):
    return re.split(r"[\s:]", title)[0] if title else title


def open_show(phone, show, timeout=180):
    """Library, then the show's tile."""
    go(phone, "library")
    node = phone.wait_for(show.split()[-1], timeout, exact=False)
    phone.tap_at(*node.middle)
    time.sleep(2)
    return phone.settle()


def playing(phone, bed, name):
    """Two pictures of the player a few seconds apart: colourful (the test picture, not black)
    and different (moving). Returns what was measured."""
    a = phone.shot(bed.out / f"{name}-a.png")
    time.sleep(3)
    b = phone.shot(bed.out / f"{name}-b.png")
    pa = picture(a)
    same = alike(a, b)
    return {"colour": round(pa["colour"], 1), "bright": round(pa["bright"], 1), "psnr": same}


def watched(phone, bed, series_words):
    """What library.db recorded for the show: resume points, views and the watch log."""
    got = phone.pull_files(bed.work / "db", "core/data")
    for db in got.glob("*.db"):
        con = sqlite3.connect(db)
        con.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        con.close()
    out = {}
    con = sqlite3.connect(got / "library.db")
    con.execute(f"ATTACH '{got / 'stats.db'}' AS stats")
    ids = [r[0] for r in con.execute("SELECT id FROM series WHERE folder_name LIKE ?", (f"%{series_words}%",))]
    for table in ("resume_points", "views", "completed", "watch_log"):
        try:
            out[table] = con.execute(f"SELECT COUNT(*) FROM {table} WHERE series_id IN ({','.join(map(str, ids)) or '0'})").fetchone()[0]
        except sqlite3.Error as e:
            out[table] = str(e)
    con.close()
    return out


def play_and_turn(phone, bed, prefix):
    """Plays, turns the phone while it plays, and comes back with Back."""
    stats = playing(phone, bed, f"{prefix}-playing")
    bed.note(f"{prefix} playing: {stats}")
    expect(stats["colour"] > 8 and stats["bright"] > 20, f"the player shows no picture: {stats}")
    expect(stats["psnr"] < 60, f"the picture did not move in 3 s: {stats}")
    phone.hold("side")
    turned = playing(phone, bed, f"{prefix}-sideways")
    bed.note(f"{prefix} sideways: {turned}")
    expect(turned["psnr"] < 60 and turned["colour"] > 8, f"after turning the phone it no longer plays: {turned}")
    phone.hold("open")
    phone.back()
    time.sleep(1.5)
    expect(phone.top() == PKG, "Back in the player left the app")
    return phone.settle()


@check("android.play.phone", on="android", parts=["android.play", "android.back", "android.pages"], timeout=1500)
def on_phone(bed):
    """An episode on the phone plays with a moving picture, keeps playing when the phone turns, and Back goes from the player to the show, the library and Home"""
    phone = Phone.get(bed)
    fresh(phone, bed)
    phone.hold("open")
    phone.start(wait_for=W["onboarding-continue"], timeout=90)
    through_intro(phone)
    phone.stop()
    local_library(phone, bed)
    phone.start()
    problems = []
    for how in HELD:
        phone.hold(how)
        if how == "half":
            bed.note(f"half, the library pages: {phone.hinge_seen(bed.out / 'sensors-half-pages.txt')}")
        for page in ("home", "library"):
            s = go(phone, page)
            dump(bed, f"full-{how}-{page}", s)
            phone.shot(bed.out / f"full-{how}-{page}.png")
            problems += [f"{how}/{page}: {p}" for p in seam_trouble(phone, s)]
    phone.hold("open")
    show = open_show(phone, "Frieren")
    dump(bed, "show", show)
    phone.shot(bed.out / "show.png")
    for how in ("fold", "half", "side"):
        phone.hold(how)
        if how == "half":
            bed.note(f"half, the show: {phone.hinge_seen(bed.out / 'sensors-half-show.txt')}")
        s = phone.settle()
        phone.shot(bed.out / f"show-{how}.png")
        problems += [f"show/{how}: {p}" for p in seam_trouble(phone, s)]
    phone.hold("open")
    # phone-play-episode, "Play episode { $n }"
    phone.tap("Play episode 1", timeout=30, exact=False)
    time.sleep(5)
    after = play_and_turn(phone, bed, "phone")
    expect(after.has("Frieren", exact=False), f"Back from the player did not return to the show: {after.labels()[:15]}")
    phone.back()
    s = phone.settle()
    expect(phone.top() == PKG and s.has("Mushishi", exact=False), f"Back from the show did not return to the library: {s.labels()[:15]}")
    phone.back()
    ok, s = at_home(phone)
    expect(ok, f"Back from the library did not go Home: {s.labels()[:15]}")
    phone.shot(bed.out / "home-after.png")
    kept = watched(phone, bed, "Frieren")
    bed.note(f"recorded: {kept}")
    expect(isinstance(kept.get("views"), int) and kept["views"] + (kept.get("resume_points") or 0) > 0,
           f"the core recorded nothing of the episode played: {kept}")
    expect(not problems, "\n".join(problems[:30]))
    no_trouble(phone, bed)


def desktop(bed):
    if not DESKTOP.exists():
        raise Blocked("the desktop app did not install on this runner")
    return App(DESKTOP, "linux")


def host_on(w, bed):
    w.call("AddSource", {"path": str(bed.library(shows={"Cowboy Bebop": 2, "Dungeon Meshi": 2}))})
    w.run([jobs_done(), call("AutoMatch"), jobs_done(300)], timeout=420)
    prefs = w.call("GetPreferences")
    p = prefs.get("preferences", prefs)
    p["share_over_tailscale"] = True
    p["share_on_home_network"] = True
    w.call("SetPreferences", {"preferences": p})
    status = w.until(f"(function(){{ var h = Door.call('GetHost', {{}}).reply; return JSON.stringify(h).indexOf('{PORT}') >= 0 ? h : null }})()", 60)
    bed.note(f"the computer serves: {json.dumps(status)[:300]}")
    shows = w.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc", "reveal_hidden": False})["series"]
    return [s["title"] for s in shows]


@check("android.host", on="android", parts=["android.host", "android.play"], timeout=1800)
def from_computer(bed):
    """The phone links to a computer from the introduction, shows its library, and plays one of its episodes streamed"""
    phone = Phone.get(bed)
    problems = []
    env = {"ANIBEAM_HOST_BIND": f"0.0.0.0:{PORT}"}
    with desktop(bed).window(out=bed.out, root=bed.root("computer"), name="computer", env=env) as w:
        titles = host_on(w, bed)
        bed.note(f"the computer holds {titles}")
        w.shot("computer-library")
        fresh(phone, bed)
        phone.hold("open")
        phone.start(wait_for=W["onboarding-continue"], timeout=90)
        phone.tap(W["onboarding-continue"])
        phone.tap(W["onboarding-continue"])
        phone.wait_for("my-computer:8790", 20)
        _, top, hidden = phone.typed_in(["my-computer:8790", W["pair-start"]], f"10.0.2.2:{PORT}")
        if top == -1:
            bed.note("the keyboard was up, but its top could not be read from dumpsys")
        if hidden:
            problems.append(f"typing the computer's address, the keyboard (from y {top}) hides {hidden}")
            phone.shot(bed.out / "keyboard-over-field.png")
        phone.tap(W["pair-start"])
        end, state = time.monotonic() + 60, None
        while time.monotonic() < end:
            s = phone.screen()
            if s.has(W["pair-trust"]):
                req = w.call("GetPairRequest").get("request")
                bed.note(f"the computer was asked to pair: {json.dumps(req)[:200]}")
                if req:
                    w.call("AnswerPairRequest", {"id": req["id"], "trust": True})
                phone.tap(W["pair-trust"])
                state = "paired with a code"
            if s.has(W["onboarding-continue"]) and not s.has(W["pair-start"]):
                state = state or "linked without a code"
                break
            time.sleep(1)
        s = phone.screen()
        dump(bed, "computer-step", s)
        phone.shot(bed.out / "computer-step.png")
        expect(state, f"the phone never linked to the computer: {s.labels()[:20]}")
        bed.note(state)
        through_intro(phone)
        go(phone, "library")
        want = [first_word(t) for t in titles]
        try:
            phone.wait_for(want, 120, exact=False)
        except Failed:
            pass
        lib = phone.settle()
        dump(bed, "library", lib)
        phone.shot(bed.out / "library.png")
        missing = [t for t, f in zip(titles, want) if not lib.has(f, exact=False)]
        expect(not missing, f"the phone's Library lacks the computer's {missing}: {lib.labels()[:25]}")
        node = lib.find(want[0], exact=False)
        phone.tap_at(*node.middle)
        time.sleep(2)
        show = phone.settle()
        phone.shot(bed.out / "show.png")
        play = show.find("Play", exact=False)
        expect(play is not None, f"the computer's show has no Play: {show.labels()[:20]}")
        phone.tap_at(*play.middle)
        time.sleep(8)
        play_and_turn(phone, bed, "streamed")
        expect(phone.top() == PKG, "the app left the screen")
        w.shot("computer-after")
    expect(not problems, "\n".join(problems))
    no_trouble(phone, bed)
