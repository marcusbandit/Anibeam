"""The published Android app on a foldable emulator: install, the introduction, every page in
every way the phone is held, and Back."""

import json
import time

from kit import Failed, check, expect
from kit.android import PKG, Phone, abis, apk, words

W = words()
# Every place the side menu opens, by the word it shows
PAGES = {
    "home": "nav-home", "schedule": "nav-schedule", "library": "nav-library", "discover": "nav-discover",
    "downloads": "nav-downloads", "info": "nav-metadata", "stats": "nav-stats", "activity": "more-activity",
    "settings": "more-settings",
}
HELD = ("open", "fold", "half", "side", "fold-side")


def nightly(bed):
    return apk(bed.files, "Anibeam-*.apk")


def fresh(phone, bed):
    """The app as a new phone gets it."""
    phone.uninstall()
    phone.install(nightly(bed))


def dump(bed, name, screen):
    rows = [{"label": n.label, "box": n.box, "click": n.clickable} for n in screen if n.label and n.pkg == PKG]
    (bed.out / f"{name}.json").write_text(json.dumps(rows, ensure_ascii=False, indent=0), encoding="utf-8")


def no_trouble(phone, bed):
    phone.save_log(bed.out / "logcat.txt")
    bad = phone.trouble()
    expect(not bad, f"{len(bad)} crash or ANR lines in logcat:\n" + "\n---\n".join(bad[:4]))


def through_intro(phone):
    """Skips every step of the introduction, as somebody in a hurry does."""
    for _ in range(12):
        s = phone.screen()
        if s.has(W["onboarding-get-started"]):
            phone.tap(W["onboarding-get-started"])
            return
        for word in ("onboarding-continue", "onboarding-skip-step"):
            if s.has(W[word]):
                phone.tap(W[word])
                break
        else:
            return
        time.sleep(0.8)


def go(phone, page):
    """Opens a page from the side menu."""
    phone.tap(W["nav-menu"])
    phone.tap(W[PAGES[page]])
    time.sleep(1.2)
    return phone.settle()


def seam_trouble(phone, screen):
    """Text that lies across the hinge while the phone is bent, and text off the screen."""
    w, h = phone.size()
    found = []
    hinge = phone.hinge()
    for n in screen:
        if n.pkg != PKG or not n.text:
            continue
        x1, y1, x2, y2 = n.box
        if x1 < -2 or y1 < -2 or x2 > w + 2 or y2 > h + 2:
            found.append(f"off the screen ({w}x{h}): {n}")
        if hinge and phone.posture() == "HALF_OPENED":
            hx1, hy1, hx2, hy2 = hinge
            # The bend runs along the hinge's long side
            if hy2 - hy1 > hx2 - hx1:
                across = x1 < hx1 and x2 > hx2
            else:
                across = y1 < hy1 and y2 > hy2
            if across:
                found.append(f"across the hinge {hinge}: {n}")
    return found


@check("android.install", on="android", parts=["install.android"], timeout=1200)
def install(bed):
    """The APK installs, opens on its introduction, and uninstalls leaving nothing behind"""
    phone = Phone.get(bed)
    file = nightly(bed)
    have = abis(file)
    bed.note(f"{file.name}: {', '.join(have)}")
    expect("arm64-v8a" in have, f"the APK carries no arm64-v8a, which every phone needs: {have}")
    phone.uninstall()
    started = time.monotonic()
    phone.install(file)
    bed.note(f"installed in {time.monotonic() - started:.0f} s")
    name, code = phone.version()
    bed.note(f"versionName {name}, versionCode {code}")
    expect(name == bed.build.removeprefix("android-v"), f"the release is {bed.build} and the app says {name}")
    started = time.monotonic()
    phone.start()
    phone.wait_for(W["onboarding-continue"], 90)
    bed.note(f"the introduction showed {time.monotonic() - started:.1f} s after the tap on the icon")
    dump(bed, "first-start", phone.screen())
    phone.shot(bed.out / "first-start.png")
    no_trouble(phone, bed)
    phone.uninstall()
    expect(not phone.installed(), "the app is still installed after adb uninstall")
    left = phone.sh(f"ls /data/data/{PKG} 2>&1", check=False)
    expect("No such file" in left, f"its folder outlived it: {left[:300]}")


@check("android.onboarding", on="android", parts=["android.onboarding"], timeout=1200)
def onboarding(bed):
    """The introduction walks every step on a first start, finishes on Home, and stays closed after"""
    phone = Phone.get(bed)
    fresh(phone, bed)
    phone.hold("open")
    phone.start(wait_for=W["onboarding-continue"], timeout=90)
    seen = []
    for i in range(12):
        s = phone.settle()
        dump(bed, f"step-{i}", s)
        phone.shot(bed.out / f"step-{i}-open.png")
        bad = seam_trouble(phone, s)
        expect(not bad, f"step {i}: " + "; ".join(bad))
        seen.append(s.labels()[:12])
        if s.has(W["onboarding-get-started"]):
            phone.hold("fold")
            phone.shot(bed.out / f"step-{i}-fold.png")
            phone.hold("open")
            phone.tap(W["onboarding-get-started"])
            break
        word = next((W[k] for k in ("onboarding-continue", "onboarding-skip-step") if s.has(W[k])), None)
        expect(word, f"step {i} offers neither Continue nor Skip: {s.labels()[:30]}")
        if i == 1:
            phone.hold("half")
            phone.shot(bed.out / f"step-{i}-half.png")
            phone.hold("open")
        phone.tap(word)
        time.sleep(0.8)
    else:
        raise Failed("the introduction never reached Get started")
    bed.note(f"{len(seen)} steps")
    phone.wait_for(W["onboarding-get-started"], 20, gone=True)
    home = phone.settle()
    dump(bed, "after", home)
    phone.shot(bed.out / "after.png")
    expect(home.has(W["nav-menu"]), f"after the introduction there is no menu: {home.labels()[:30]}")
    phone.stop()
    phone.start()
    again = phone.settle()
    phone.shot(bed.out / "second-start.png")
    expect(not again.has(W["onboarding-continue"]), "the introduction came back at the second start")
    state = phone.files()
    bed.note(f"files: {' '.join(state)}")
    no_trouble(phone, bed)


@check("android.pages", on="android", parts=["android.pages"], timeout=1500)
def pages(bed):
    """Every page opens on a fresh install, folded, unfolded, half open and sideways, with nothing across the hinge"""
    phone = Phone.get(bed)
    fresh(phone, bed)
    phone.hold("open")
    phone.start(wait_for=W["onboarding-continue"], timeout=90)
    through_intro(phone)
    problems = []
    for how in HELD:
        got = phone.hold(how)
        bed.note(f"{how}: posture {got}, {phone.size()}")
        for page in PAGES:
            try:
                s = go(phone, page)
            except Exception as e:  # noqa: BLE001 - one page's failure must not hide the others
                problems.append(f"{how}/{page}: {e}")
                phone.shot(bed.out / f"{how}-{page}-failed.png")
                phone.back()
                continue
            dump(bed, f"{how}-{page}", s)
            phone.shot(bed.out / f"{how}-{page}.png")
            problems += [f"{how}/{page}: {p}" for p in seam_trouble(phone, s)]
    phone.hold("open")
    expect(not problems, f"{len(problems)} problems:\n" + "\n".join(problems[:30]))
    no_trouble(phone, bed)
