"""Downloading on Android, with nothing outside the runner: a feed of invented releases added
in the introduction, a tracker and a seeder on the runner, clips made by ffmpeg."""

import time

from kit import Failed, check, expect
from kit import media
from kit.android import FILES, Phone, words
from kit.swarm import Swarm
from suites.android import dump, fresh, go, no_trouble, through_intro

W = words()
RELEASES = [f"[Example] Sousou no Frieren - {n:02d} (1080p) [{n:02d}ABCDEF].mkv" for n in (1, 2)]


@check("android.downloads", on="android", parts=["android.downloads"], timeout=1500)
def downloads(bed):
    """A feed added in the introduction is searched from Downloads, Get fetches its releases from a seeder, and they land in the library"""
    phone = Phone.get(bed)
    clips = {name: media.clip(bed.work / "clips" / f"{i}.mkv", cache=bed.clips, seconds=30 + i, tone=300 + 40 * i)
             for i, name in enumerate(RELEASES)}
    with Swarm(bed.work / "swarm", clips) as swarm:
        fresh(phone, bed)
        phone.hold("open")
        phone.start(wait_for=W["onboarding-continue"], timeout=90)
        for _ in range(8):
            s = phone.screen()
            if s.has("https://example.com/rss?q={query}"):
                break
            phone.tap([W["onboarding-continue"], W["onboarding-skip-step"]])
            time.sleep(0.8)
        phone.wait_for("https://example.com/rss?q={query}")
        _, top, hidden = phone.typed_in(["https://example.com/rss?q={query}", W["common-add"]], swarm.feed_url() + "?q={query}")
        if top == -1:
            bed.note("the keyboard was up, but its top could not be read from dumpsys")
        if hidden:
            phone.shot(bed.out / "keyboard-over-field.png")
            bed.note(f"typing the feed, the keyboard (from y {top}) hid {hidden}")
        phone.tap(W["common-add"])
        added = phone.wait_for(W["onboarding-continue"], 30)
        s = phone.settle()
        dump(bed, "source-added", s)
        phone.shot(bed.out / "source-added.png")
        expect(added, "the feed was not taken")
        through_intro(phone)
        go(phone, "downloads")
        box = phone.wait_for(W["dl-search-placeholder"], 20)
        phone.tap_at(*box.middle)
        phone.type("Sousou no Frieren")
        phone.key("ENTER")
        try:
            phone.wait_for("Get all", 60, exact=False)
        except Failed:
            s = phone.settle()
            phone.shot(bed.out / "search.png")
            dump(bed, "search", s)
            raise Failed(f"no releases to get; the feed was asked {swarm.asked}; the screen: {s.labels()[:25]}")
        s = phone.settle()
        dump(bed, "found", s)
        phone.shot(bed.out / "found.png")
        rows = [r for r in RELEASES if s.has(r[:30], exact=False)]
        bed.note(f"the feed was asked {swarm.asked[:5]}; {len(rows)} releases shown")
        phone.tap("Get all", exact=False)
        time.sleep(2)
        s = phone.settle()
        phone.shot(bed.out / "getting.png")
        dump(bed, "getting", s)
        end = time.monotonic() + 300
        names = []
        while time.monotonic() < end:
            names = phone.sh(f"find {FILES}/Anime -name '*.mkv' -size +1k", check=False).split()
            if len(names) >= len(RELEASES) and not phone.sh(f"find {FILES}/Anime -name '*.part' -o -name '*.tmp'", check=False).strip():
                break
            time.sleep(3)
        phone.shot(bed.out / "after.png")
        bed.note(f"announced by {sorted(set(swarm.announced))}; files: {names}")
        expect(len(names) >= len(RELEASES), f"{len(names)} of {len(RELEASES)} releases landed in 300 s: {names}; tracker heard {swarm.announced[:5]}")
        sizes = phone.sh(f"find {FILES}/Anime -name '*.mkv' -exec stat -c %s {{}} +").split()
        want = sorted(str(p.stat().st_size) for p in clips.values())
        expect(sorted(sizes) == want, f"the files are {sorted(sizes)} bytes, the releases {want}")
        go(phone, "library")
        try:
            phone.wait_for("Frieren", 120, exact=False)
        finally:
            lib = phone.settle()
            dump(bed, "library", lib)
            phone.shot(bed.out / "library.png")
    no_trouble(phone, bed)
