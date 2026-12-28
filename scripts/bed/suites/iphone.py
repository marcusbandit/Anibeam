"""The iPhone app: the published IPA taken apart, and the same commit built for the simulator,
installed, every place opened, and a Mac's library shown in it."""

import json
import pathlib
import re
import time
import zipfile

from kit import App, Blocked, Failed, call, check, expect, jobs_done
from kit.android import words
from kit.iphone import Sim, info, macho

W = words()
BUNDLE = "com.marcusrosado.anibeam.nightly"
# The places in the menu, in Nav.swift's numbering, by the words the app shows
# The words of the native menu, as apps/phone/ui/app.slint hands them to UIKit
PLACES = ["phone-nav-home", "nav-schedule", "phone-nav-library", "nav-discover", "phone-nav-downloads",
          "nav-stats", "more-activity", "nav-settings"]
MAC_APP = pathlib.Path("/Applications/Anibeam.app/Contents/MacOS/anibeam")
ARM64 = 0x0100000C


def simulator_app(bed) -> pathlib.Path:
    app = bed.files / "Anibeam-simulator.app"
    if not app.exists():
        log = bed.files / "iphone-build.log"
        tail = log.read_text("utf-8", "replace")[-3000:] if log.exists() else "no log"
        raise Blocked(f"the simulator build of {bed.build} did not come out:\n{tail}")
    return app


def data_dir(sim) -> pathlib.Path:
    return sim.container(BUNDLE) / "Library/Application Support/Anibeam"


def panics(text):
    return [line for line in text.splitlines() if re.search(r"panicked at|fatal error|Terminating app|SIGABRT", line)]


def fresh(sim, bed, *, onboarded, address=""):
    """A new install; with `onboarded` as if the introduction ran, with `address` pointed at a
    computer, as Settings saves it."""
    sim.terminate(BUNDLE)
    sim.uninstall(BUNDLE)
    sim.install(simulator_app(bed))
    if onboarded or address:
        sim.launch(BUNDLE, "first")
        time.sleep(4)
        sim.terminate(BUNDLE)
        folder = data_dir(sim)
        folder.mkdir(parents=True, exist_ok=True)
        if onboarded:
            prefs = folder / "phone.json"
            have = json.loads(prefs.read_text()) if prefs.exists() else {}
            prefs.write_text(json.dumps({**have, "onboarded": True}))
        if address:
            (folder / "settings.json").write_text(json.dumps({"address": address}))


def look(sim, bed, name, want=(), timeout=20):
    """A picture, read until one of the words shows; returns what it read."""
    end = time.monotonic() + timeout
    text = ""
    while True:
        png = sim.shot(bed.out / f"{name}.png")
        text = sim.words(png)
        if not want or any(w.lower() in text.lower() for w in want) or time.monotonic() > end:
            (bed.out / f"{name}.txt").write_text(text, encoding="utf-8")
            return text
        time.sleep(2)


def go(sim, word):
    """Opens a place from the native menu: idb sees the menu's rows by name, not the tab bar's."""
    sim.tap(W["nav-menu"])
    sim.tap(W[word])


def turned_to(sim, bed, name, word, timeout=30):
    """Reads the page until its title heads it (the tab bar names places too, so only the
    top counts) and it reads the same twice running, the menu gone."""
    end, last = time.monotonic() + timeout, None
    while True:
        text = look(sim, bed, name)
        if (text == last and W[word].lower() in text[:40].lower()) or time.monotonic() > end:
            return text
        last = text
        time.sleep(1)


@check("iphone.ipa", on="iphone", parts=["install.iphone"], timeout=600)
def ipa(bed):
    """The published IPA is a whole iPhone app: Payload with an arm64 iOS executable, its version, icons and the parts 2.5.1 had"""
    found = sorted(bed.files.glob("*.ipa"))
    expect(found, "the release has no IPA")
    file = found[-1]
    old = sorted((bed.files / "android-v2.5.1").glob("*.ipa"))
    with zipfile.ZipFile(file) as z:
        names = z.namelist()
        bad = z.testzip()
        expect(bad is None, f"{file.name} is damaged at {bad}")
        apps = sorted({n.split("/")[1] for n in names if n.startswith("Payload/") and n.count("/") >= 2})
        expect(apps == ["Anibeam.app"], f"Payload holds {apps}")
        import plistlib
        plist = plistlib.loads(z.read("Payload/Anibeam.app/Info.plist"))
        exe = z.read(f"Payload/Anibeam.app/{plist['CFBundleExecutable']}")
        parts = sorted({n.split("/")[2] for n in names if n.startswith("Payload/Anibeam.app/") and n.count("/") >= 2 and n.split("/")[2]})
    bed.note(f"{file.name}: {len(names)} files, {len(exe) / 1e6:.0f} MB executable")
    want = bed.build.removeprefix("android-v")
    base, _, rest = want.partition("-")
    run = rest.rsplit(".", 1)[-1] if rest else "1"
    shown = {k: plist.get(k) for k in ("CFBundleIdentifier", "CFBundleDisplayName", "CFBundleShortVersionString",
                                       "CFBundleVersion", "MinimumOSVersion", "CFBundleSupportedPlatforms")}
    bed.note(json.dumps(shown))
    expect(plist.get("CFBundleShortVersionString") == base, f"version {plist.get('CFBundleShortVersionString')}, the release is {want}")
    expect(str(plist.get("CFBundleVersion")) == run, f"build number {plist.get('CFBundleVersion')}, the release's run is {run}")
    nightly = "nightly" in want
    expect(plist.get("CFBundleIdentifier") == (BUNDLE if nightly else "com.marcusrosado.anibeam"),
           f"bundle id {plist.get('CFBundleIdentifier')}")
    expect(plist.get("CFBundleSupportedPlatforms") == ["iPhoneOS"], f"platforms {plist.get('CFBundleSupportedPlatforms')}")
    for key in ("NSLocalNetworkUsageDescription", "CFBundleIcons", "UILaunchScreen"):
        expect(key in plist or key == "UILaunchScreen" and "UILaunchStoryboardName" in plist, f"Info.plist has no {key}")
    expect("_googlecast._tcp" in plist.get("NSBonjourServices", []), f"NSBonjourServices: {plist.get('NSBonjourServices')}")
    m = macho(exe)
    bed.note(f"executable: {m}")
    expect(not m["fat"] and m["cpus"] == [ARM64], f"the executable is not arm64 alone: {m}")
    expect(m["platform"] == 2, f"the executable is built for platform {m['platform']}, not iOS (2); 7 is the simulator")
    for part in ("Assets.car", "THIRD-PARTY-NOTICES.md", "licenses"):
        expect(part in parts, f"the app has no {part}: {parts}")
    if old:
        with zipfile.ZipFile(old[-1]) as z:
            had = sorted({n.split("/")[2] for n in z.namelist() if n.startswith("Payload/") and n.count("/") >= 2 and n.split("/")[2]})
        missing = [p for p in had if p not in parts and not p.startswith("_CodeSignature")]
        bed.note(f"2.5.1 had {len(had)} parts, this one {len(parts)}")
        expect(not missing, f"2.5.1's app had these and this one has not: {missing}")


@check("iphone.install", on="iphone", parts=["install.iphone"], timeout=1200)
def install(bed):
    """The iPhone app installs in a simulator, opens on its introduction, and uninstalls leaving nothing behind"""
    sim = Sim.get(bed)
    app = simulator_app(bed)
    plist = info(app)
    bed.note(f"{plist.get('CFBundleIdentifier')} {plist.get('CFBundleShortVersionString')} ({plist.get('CFBundleVersion')})")
    sim.uninstall(BUNDLE)
    sim.install(app)
    expect(sim.installed(BUNDLE), "simctl install left no app")
    sim.words(sim.shot(bed.out / "before.png"))  # builds the reader first, so the time below is the app's
    started = time.monotonic()
    sim.launch(BUNDLE, "install")
    text = look(sim, bed, "first-start", [W["onboarding-continue"]], 240)
    took = time.monotonic() - started
    bed.note(f"read {took:.0f} s after the start: {text[:200]}")
    expect(sim.running(BUNDLE), "the app is not running after its start:\n" + sim.output()[-1500:])
    expect(W["onboarding-continue"].lower() in text.lower(),
           f"no introduction {took:.0f} s after the start; the screen reads {text[:200]!r}")
    bad = panics(sim.output())
    expect(not bad, "\n".join(bad[:10]))
    folder = sim.container(BUNDLE)
    sim.terminate(BUNDLE)
    sim.uninstall(BUNDLE)
    expect(not sim.installed(BUNDLE), "still installed after simctl uninstall")
    expect(not folder.exists(), f"its container outlived it: {folder}")


@check("iphone.pages", on="iphone", parts=["iphone.pages"], timeout=1800)
def pages(bed):
    """Every place in the iPhone app's menu opens and draws its page"""
    sim = Sim.get(bed)
    fresh(sim, bed, onboarded=True)
    sim.words(sim.shot(bed.out / "before.png"))  # builds the reader before the clock starts
    pid = sim.launch(BUNDLE, "pages")
    started = time.monotonic()
    text = look(sim, bed, "start", [W["phone-nav-home"]], 240)
    drawn = time.monotonic() - started
    expect(W["phone-nav-home"].lower() in text.lower(), f"no Home after the start: {text[:200]!r}")
    labels = []
    while time.monotonic() - started < 300 and W["nav-menu"] not in labels:
        try:
            labels = sim.labels()
        except Failed as e:  # one slow look on a busy runner is not the app's fault
            bed.note(str(e))
        time.sleep(1)
    button = "seen" if W["nav-menu"] in labels else "still not seen"
    bed.note(f"Home read {drawn:.0f} s after the start and its menu button {button} after {time.monotonic() - started:.0f} s; "
             "labels: " + ", ".join(labels[:30]))
    try:
        before, since = sim.cpu(pid), time.monotonic()
        time.sleep(20)
        used = 100 * (sim.cpu(pid) - before) / (time.monotonic() - since)
    except Failed as e:
        raise Failed(f"{e}\n{sim.output()[-1200:]}")
    bed.note(f"on Home with nothing touched the app used {used:.0f}% of a core")
    problems, seen = [], {}
    for word in PLACES:
        name = word.rsplit("-", 1)[1]
        try:
            sim.tap(W["nav-menu"], timeout=90)
            sim.shot(bed.out / f"menu-{name}.png")
            sim.tap(W[word], timeout=90)
        except Exception as e:  # noqa: BLE001 - one place's failure must not hide the others
            problems.append(f"{name}: {e}")
            continue
        text = turned_to(sim, bed, name, word)
        seen[name] = text
        if not sim.running(BUNDLE):
            problems.append(f"{name}: the app closed\n{sim.output()[-1200:]}")
            sim.launch(BUNDLE, "pages-again")
            look(sim, bed, "again", [W["phone-nav-home"]], 40)
        elif W[word].lower() not in text[:40].lower():
            problems.append(f"{name}: the page never showed its title {W[word]!r}: {text[:200]!r}")
        elif len(text.split()) < 3:
            problems.append(f"{name}: hardly any words on the page: {text!r}")
    alike = [a for a in seen for b in seen if a < b and seen[a] == seen[b]]
    expect(not alike, f"pages that look the same as another: {alike}")
    bad = panics(sim.output())
    expect(not problems and not bad, "\n".join(problems + bad[:10]))


@check("iphone.host", on="iphone", parts=["iphone.host"], timeout=2100)
def host(bed):
    """The iPhone app shows the library of an Anibeam on the same Mac"""
    sim = Sim.get(bed)
    if not MAC_APP.exists():
        raise Blocked("the desktop app did not install on this Mac")
    mac = App(MAC_APP, "macos")
    lib = bed.library(shows={"Sousou no Frieren": 2, "Mushishi": 2})
    port = 8790
    env = {"ANIBEAM_HOST_BIND": f"127.0.0.1:{port}"}
    with mac.window(out=bed.out, root=bed.root("mac"), name="mac", env=env) as w:
        w.call("AddSource", {"path": str(lib)})
        w.run([jobs_done(), call("AutoMatch"), jobs_done(300)], timeout=400)
        prefs = w.call("GetPreferences")
        p = prefs.get("preferences", prefs)
        p["share_over_tailscale"] = True
        w.call("SetPreferences", {"preferences": p})
        status = w.until(f"(function(){{ var h = Door.call('GetHost', {{}}).reply; return JSON.stringify(h).indexOf('{port}') >= 0 ? h : null }})()", 60)
        bed.note(f"host: {json.dumps(status)[:300]}")
        shows = w.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc", "reveal_hidden": False})["series"]
        titles = [s["title"] for s in shows]
        bed.note(f"the Mac holds {titles}")
        w.shot("mac-library")
        fresh(sim, bed, onboarded=True, address=f"127.0.0.1:{port}")
        sim.launch(BUNDLE, "host")
        look(sim, bed, "home", [W["phone-nav-home"]], 40)
        go(sim, "phone-nav-library")
        text = look(sim, bed, "library", [t.split(":")[0] for t in titles], 60)
        on_phone = [t for t in titles if t.split(":")[0].split(" ")[0].lower() in text.lower()]
        bed.note(f"the iPhone read: {text[:300]}")
        expect(len(on_phone) == len(titles), f"the iPhone's Library shows {on_phone} of the Mac's {titles}")
        bad = panics(sim.output())
        expect(not bad, "\n".join(bad[:10]))
