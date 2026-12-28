"""The Android app in every language, and staying put through what the system does to it:
killed in the background, offline, turned while it plays."""

import re
import time

from kit import Failed, check, expect
from kit.android import PKG, Phone, words
from suites.android import PAGES, dump, fresh, go, no_trouble, seam_trouble, through_intro
from suites.android_play import local_library, open_show, playing

W = words()
LANGS = ["en", "da", "de", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt-BR", "ru", "zh-CN"]


def english_left(labels, lang, mine):
    """Words on screen that are English lines the language's catalog has no line for."""
    if lang == "en":
        return []
    theirs = set(mine.values())
    gone = {v for k, v in W.items() if k not in mine}
    return sorted({x for x in labels if x in gone and x not in theirs})


@check("android.languages", on="android", parts=["android.languages"], timeout=1500)
def languages(bed):
    """Every language of the catalog shows on Android in its own words, folded and unfolded, none off the screen"""
    phone = Phone.get(bed)
    fresh(phone, bed)
    phone.hold("open")
    phone.start(wait_for=W["onboarding-continue"], timeout=90)
    through_intro(phone)
    problems = []
    english = {W[PAGES[p]] for p in PAGES}
    for lang in LANGS:
        mine = words(lang)
        phone.sh(f"cmd locale set-app-locales com.marcusrosado.anibeam --locales {lang}")
        time.sleep(2)
        for how in ("open", "fold"):
            phone.hold(how)
            want = [mine.get(PAGES[p], W[PAGES[p]]) for p in PAGES]
            try:
                phone.tap(mine.get("nav-menu", W["nav-menu"]), timeout=20)
                s = phone.settle()
            except Exception as e:  # noqa: BLE001 - one language's failure must not hide the others
                problems.append(f"{lang}/{how}: {e}")
                continue
            dump(bed, f"{lang}-{how}-menu", s)
            phone.shot(bed.out / f"{lang}-{how}-menu.png")
            shown = s.labels()
            missing = [w for w in want if w not in shown]
            if missing:
                problems.append(f"{lang}/{how}: the menu lacks {missing}; it shows {shown[:20]}")
            if lang != "en":
                left = [w for w in shown if w in english and w not in want]
                if left:
                    problems.append(f"{lang}/{how}: still English: {left}")
            problems += [f"{lang}/{how}: {p}" for p in seam_trouble(phone, s)]
            phone.back()
            phone.tap(mine.get("nav-menu", W["nav-menu"]))
            phone.tap(mine.get(PAGES["settings"], W[PAGES["settings"]]))
            time.sleep(1.5)
            s = phone.settle()
            dump(bed, f"{lang}-{how}-settings", s)
            phone.shot(bed.out / f"{lang}-{how}-settings.png")
            problems += [f"{lang}/{how}/settings: {p}" for p in seam_trouble(phone, s)]
            left = english_left(s.labels(), lang, mine)
            if left:
                problems.append(f"{lang}/{how}/settings: English with no {lang} line: {left}")
            phone.back()
    phone.sh("cmd locale set-app-locales com.marcusrosado.anibeam --locales en")
    phone.hold("open")
    expect(not problems, f"{len(problems)} problems:\n" + "\n".join(problems[:30]))
    no_trouble(phone, bed)


def killed_and_back(phone, bed, name):
    """Home, the system ends the process to free memory, and the app is opened again."""
    before = phone.pid()
    phone.key("HOME")
    time.sleep(2)

    def ended():
        # `am kill` leaves an app alone until the system counts it as in the background,
        # which on a slow emulator comes later than Home does.
        phone.sh(f"am kill {PKG}")
        return phone.pid() != before

    try:
        phone.wait(ended, 60, "the process to end", every=2)
    except Failed:
        states = phone.sh(f"dumpsys activity processes {PKG}", check=False)
        bed.note(f"{name}, still running: " + " / ".join(
            line.strip() for line in states.splitlines() if re.search(r"procstate|oom.adj|curadj|foregroundservices", line, re.I))[:600])
        raise
    phone.start()
    time.sleep(3)
    s = phone.settle()
    dump(bed, f"{name}-back", s)
    phone.shot(bed.out / f"{name}-back.png")
    return s


@check("android.stays", on="android", parts=["android.stays"], timeout=1500)
def stays(bed):
    """The app comes back where it was after the system ends it in the background, and works offline and back online"""
    phone = Phone.get(bed)
    fresh(phone, bed)
    phone.hold("open")
    phone.start(wait_for=W["onboarding-continue"], timeout=90)
    through_intro(phone)
    phone.stop()
    local_library(phone, bed)
    phone.start()
    problems = []

    open_show(phone, "Frieren")
    phone.shot(bed.out / "show-before.png")
    s = killed_and_back(phone, bed, "show")
    if not s.has("Play episode", exact=False):
        problems.append(f"after the system ended it on a show page, the app opened on {s.labels()[:15]}")

    go(phone, "settings")
    section = W["more-appearance"]
    phone.tap(section)
    time.sleep(1.5)
    inside = phone.settle().labels()[:6]
    s = killed_and_back(phone, bed, "settings")
    if s.labels()[:6] != inside:
        problems.append(f"after the system ended it in Settings > {section}, it showed {s.labels()[:10]}, not {inside}")
    phone.back()

    open_show(phone, "Frieren")
    phone.tap("Play episode 1", timeout=30, exact=False)
    time.sleep(6)
    s = killed_and_back(phone, bed, "player")
    stats = playing(phone, bed, "player-back")
    bed.note(f"the player after the system ended it: {stats}, {s.labels()[:8]}")
    if not (stats["psnr"] < 60 and stats["colour"] > 8) and not s.has("Play episode", exact=False):
        problems.append(f"after the system ended it in the player, it neither plays nor shows the show: {s.labels()[:15]}")
    phone.back()
    phone.back()

    phone.offline(True)
    try:
        for page in ("home", "schedule", "library", "discover", "downloads", "settings"):
            try:
                s = go(phone, page)
                phone.shot(bed.out / f"offline-{page}.png")
                dump(bed, f"offline-{page}", s)
            except Exception as e:  # noqa: BLE001 - one page's failure must not hide the others
                problems.append(f"offline {page}: {e}")
        open_show(phone, "Mushishi")
        phone.tap("Play episode 1", timeout=30, exact=False)
        time.sleep(6)
        stats = playing(phone, bed, "offline-player")
        bed.note(f"offline, an episode on the phone: {stats}")
        if not (stats["psnr"] < 60 and stats["colour"] > 8):
            problems.append(f"offline, an episode on the phone does not play: {stats}")
        phone.back()
    finally:
        phone.offline(False)
    time.sleep(5)
    s = go(phone, "home")
    phone.shot(bed.out / "online-again.png")
    if phone.top() != PKG:
        problems.append("the app was not in front after going back online")
    expect(not problems, "\n".join(problems))
    no_trouble(phone, bed)
