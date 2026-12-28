"""2.6.0 as people have it, updating itself to this build through its own update notice, with
its data kept; and which track hears of which release. GitHub's release list comes from the
stand-in in kit/github.py, so the build offered is exactly the one under test."""

import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import time

from kit import App, Blocked, Failed, check, expect
from kit import fill, github, old

FROM = "v2.6.0"

# The update notice, found by its objectName, and the shell's answers kept as they come
NOTICE = ("(function f(it){ if (!it) return null; if (it.objectName === 'update-notice') return it;"
          " var k = it.children || []; for (var i = 0; i < k.length; i++) { var r = f(k[i]); if (r) return r } return null })(window.contentItem)")
LISTEN = ("(function(){ vars.n = " + NOTICE + "; vars.heard = [];"
          " Shell.updateAvailable.connect(function(v, title, url, track, how){ vars.heard.push({offer: v, track: track, how: how}) });"
          " Shell.updateCurrent.connect(function(track, error){ vars.heard.push({current: track, error: String(error)}) });"
          " return !!vars.n })()")
VERSION = "Door.call('About', {}).reply.about.version"


class Script:
    """Drive steps with places to jump to: `driver.item.at` is the next step the driver runs."""

    def __init__(self):
        self.steps, self.labels = [], {}

    def add(self, *steps):
        self.steps += steps
        return self

    def label(self, name):
        self.labels[name] = len(self.steps)
        return self

    def jump_if(self, cond: str, label: str):
        return self.add({"eval": f"({cond}) ? (driver.item.at = __L_{label}__, 'to {label}') : 'on'"})

    def done(self) -> list:
        text = json.dumps(self.steps)
        for k, v in self.labels.items():
            text = text.replace(f"__L_{k}__", str(v))
        return json.loads(text)


def update_script(target: str) -> list:
    """One script for both runs: 2.6.0 takes the update and restarts, and the restart, which
    gets the same arguments, finds itself new and only looks."""
    s = Script()
    s.jump_if(f"{VERSION} !== {json.dumps(FROM.lstrip('v'))}", "after")
    s.add(
        {"eval": LISTEN, "expect": True},
        {"eval": "vars.n.setTrack('nightly'); vars.n.track"},
        {"until": "vars.n.pending || vars.heard.length > 0", "timeout": 60000},
        {"eval": "JSON.stringify(vars.heard)"},
        {"eval": "vars.n.version", "expect": target},
        {"wait": 600},
        {"shot": "1-offer"},
    )
    s.jump_if("!vars.n.visible", "covered")
    s.add({"click": "update-install"})
    s.jump_if("true", "wait")
    s.label("covered").add({"eval": "vars.n.install(); 'the notice was covered: ' + vars.n.covered"})
    s.label("wait").add(
        {"until": "vars.n.phase === 'downloading' && vars.n.got > 0 || vars.n.phase !== 'downloading'", "timeout": 120000},
        {"shot": "2-downloading"},
        {"until": "vars.n.phase === 'ready' || vars.n.phase === 'failed'", "timeout": 900000},
        {"eval": "vars.n.phase === 'ready' ? (vars.n.restart(), 'restarting') : 'failed: ' + vars.n.failure"},
        {"wait": 5000},
        {"eval": "'still open after the restart: ' + vars.n.phase + ' ' + vars.n.failure", "expect": "restarted"},
    )
    s.label("after").add(
        *fill.settle("v9", 300),
        {"eval": VERSION},
        {"page": "library", "shot": "3-after-library"},
        {"page": "settings", "shot": "4-after-settings"},
        {"eval": "'after'"},
    )
    return s.done()


def running(root: pathlib.Path) -> bool:
    """Whether the updated app still runs: it was reopened with the update's own arguments."""
    script = "update.json"
    if platform.system() == "Windows":
        done = subprocess.run(["powershell", "-NoProfile", "-Command",
                               f"@(Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like '*{script}*' -and $_.Name -like 'anibeam*' }}).Count"],
                              capture_output=True, text=True)
        return done.stdout.strip() not in ("", "0")
    done = subprocess.run(["pgrep", "-f", "--", f"--root {root} --drive .*{script}"], capture_output=True, text=True)
    return done.returncode == 0


def hung(bed, root: pathlib.Path) -> str:
    """What still runs on `root`, its threads and where they wait, written to hang.txt, and
    then ended."""
    if platform.system() == "Windows":
        said = subprocess.run(["powershell", "-NoProfile", "-Command",
                               f"Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like '*{root.name}*' }}"
                               " | Format-List ProcessId,ParentProcessId,CommandLine"], capture_output=True, text=True).stdout
        subprocess.run(["powershell", "-NoProfile", "-Command",
                        f"Get-CimInstance Win32_Process | Where-Object {{ $_.CommandLine -like '*{root.name}*' -and $_.Name -like 'anibeam*' }}"
                        " | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"], capture_output=True)
    else:
        said = subprocess.run(["pgrep", "-af", "--", f"--root {root}"], capture_output=True, text=True).stdout
        for line in said.splitlines():
            pid = line.split()[0]
            tasks = pathlib.Path(f"/proc/{pid}/task")
            for t in sorted(tasks.glob("*")) if tasks.exists() else []:
                try:
                    said += f"  {t.name} {(t / 'comm').read_text().strip()} waits in {(t / 'wchan').read_text().strip()}\n"
                except OSError:
                    pass
            if shutil.which("gdb"):
                said += subprocess.run(["sudo", "gdb", "-p", pid, "-batch", "-ex", "thread apply all bt 12"],
                                       capture_output=True, text=True, timeout=120).stdout[-20000:]
            subprocess.run(["kill", "-9", pid], capture_output=True)
    (bed.out / "hang.txt").write_text(said, encoding="utf-8")
    return said[:1500]


def wait_for(test, seconds: float, what: str):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if test():
            return
        time.sleep(0.5)
    raise Failed(f"{what} within {seconds:.0f} s")


def newer_than_from(bed):
    """2.6.0 is only offered what is newer than itself."""
    under_test = re.search(r"(\d+)\.(\d+)\.(\d+)", bed.build)
    if under_test and tuple(map(int, under_test.groups())) <= tuple(map(int, FROM.lstrip("v").split("."))):
        raise Blocked(f"the build under test is {bed.build}, which is not newer than {FROM}, the version this check updates from")


def take_update(bed, exe: pathlib.Path, root: pathlib.Path, env=None):
    """2.6.0 at `exe` on a filled `root` takes the update; returns what it read before."""
    newer_than_from(bed)
    app = App(exe, bed.platform)
    expect(FROM.lstrip("v") in app.version(), f"{exe} is not {FROM}: {app.version()!r}")
    lib = fill.library(bed.work / "library", bed.clips)
    ran = app.drive(fill.fill(FROM, lib), out=bed.out, root=root, name="0-fill", timeout=1200, env=env)
    no, _ = fill.refused(ran.values)
    expect(not no, "2.6.0 refused the fill:\n" + "\n".join(no))
    before = fill.the_read(app.drive(fill.read(FROM, "0-old"), out=bed.out, root=root, name="0-read", env=env).values)
    snap = fill.snapshot(root / "data", bed.work / "snap")
    listed = github.releases([bed.build, FROM])
    target = bed.build.lstrip("v")
    with github.StandIn(bed, listed) as stand:
        ran = app.drive(update_script(target), out=bed.out, root=root, name="update", timeout=1500, env=env, check=False)
        bed.note(f"2.6.0 asked GitHub for {stand.asked}")
        heard = [v for v in ran.values if isinstance(v, str) and v.startswith("[")]
        bed.note(f"the shell said {heard[:2]}")
        expect(ran.failure is None, f"2.6.0's update stopped: {ran.failure}\n{ran.log[-2500:]}")
        wait_for(lambda: (bed.out / "4-after-settings.png").exists(), 300,
                 "the new version did not open after the update and draw its pages")
        try:
            wait_for(lambda: not running(root), 120, "the new version did not finish")
        except Failed as e:
            raise Failed(f"{e}\n{hung(bed, root)}")
    new = App(exe, bed.platform)
    said = new.version()
    expect(target in said, f"after the update, {exe} says {said!r}, not {target}")
    bed.note(f"after the update: {said}")
    ran = new.drive(fill.read("", "5-new"), out=bed.out, root=root, name="5-read", timeout=600, env=env)
    after = fill.the_read(ran.values)
    found, _ = fill.compare_reads(before, after)
    rows, counts = fill.compare_rows(snap, root / "data")
    bed.note(f"{sum(k for _, k in counts.values())} of {sum(n for n, _ in counts.values())} rows found as they were")
    ours, theirs = fill.verdict(bed.out, found, rows)
    if theirs:
        bed.note(f"{len(theirs)} differences in what providers gave, in provided.txt")
    expect(not ours, f"{len(ours)} differences in the person's data after the update:\n" + "\n".join(ours[:30]))


def releases_cache(bed):
    return bed.work.parent / "releases"


@check("update.app.linux", on="linux", parts=["update.app.linux"], timeout=2400)
def appimage(bed):
    """The 2.6.0 AppImage updates itself to this build from its update notice, restarts into it, and keeps everything"""
    subprocess.run(["sudo", "apt-get", "install", "-y", "-qq", "libfuse2t64"], capture_output=True)
    image = old.fetch(FROM, "*x86_64.AppImage", releases_cache(bed))
    apps = bed.work / "Apps"
    apps.mkdir()
    mine = apps / "Anibeam.AppImage"
    shutil.copyfile(image, mine)
    mine.chmod(0o755)
    take_update(bed, mine, bed.root())
    bed.note(f"the AppImage is {mine.stat().st_size // 1048576} MB after the update, in the same place")


def win_app() -> pathlib.Path:
    return pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs" / "Anibeam" / "anibeam.exe"


def silent(setup: pathlib.Path, log: pathlib.Path):
    done = subprocess.run([str(setup), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", f"/LOG={log}"], timeout=600)
    expect(done.returncode == 0, f"{setup.name} exited {done.returncode}")


@check("update.app.windows.setup", on="windows", parts=["update.app.windows"], timeout=2400)
def windows_setup(bed):
    """Anibeam 2.6.0 installed with its setup updates itself to this build, restarts into it, and keeps everything"""
    setup = old.fetch(FROM, "*windows-x64-setup.exe", releases_cache(bed))
    try:
        silent(setup, bed.out / "setup-2.6.0.log")
        take_update(bed, win_app(), bed.root())
        reg = subprocess.run(["powershell", "-NoProfile", "-Command",
                              r"(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F3B2A51-5E0C-4C7B-9A0E-2B7D3E4A1C90}_is1').DisplayVersion"],
                             capture_output=True, text=True).stdout.strip()
        bed.note(f"Apps and features says {reg}")
        expect(bed.build.lstrip("v").split("-")[0] in reg, f"Apps and features still says {reg}")
    finally:
        mine = sorted(bed.files.glob("*-setup.exe"))
        if mine:
            silent(mine[0], bed.out / "setup-again.log")


@check("update.app.windows.portable", on="windows", parts=["update.app.windows"], timeout=2400)
def windows_portable(bed):
    """The 2.6.0 portable zip updates itself in its folder to this build, restarts into it, and keeps everything"""
    exe = old.unpack_zip(old.fetch(FROM, "*windows-x64.zip", releases_cache(bed)))
    folder = bed.work / "Portable Anibeam"
    shutil.copytree(exe.parent, folder)
    take_update(bed, folder / exe.name, bed.root())
    left = sorted(p.name for p in folder.rglob("*.stale-*"))
    bed.note(f"files left aside in the folder: {left[:10]}")


@check("update.app.macos", on="macos", parts=["update.app.macos"], timeout=2400)
def mac(bed):
    """The 2.6.0 Mac app updates itself to this build, swaps itself in place, reopens, and keeps everything"""
    exe = old.unpack_dmg(old.fetch(FROM, "*macos-arm64.dmg", releases_cache(bed)))
    bundle = exe.parents[2]
    apps = bed.work / "Applications"
    apps.mkdir()
    subprocess.run(["ditto", str(bundle), str(apps / bundle.name)], check=True)
    take_update(bed, apps / bundle.name / "Contents" / "MacOS" / exe.name, bed.root())
    left = sorted(p.name for p in apps.iterdir())
    expect(left == [bundle.name], f"beside the app after the update: {left}")


# ---- tracks


def ask(track: str) -> list:
    """Steps that ask one track and keep what the shell answered in vars.said."""
    return [
        {"eval": f"vars.heard = []; vars.n.setTrack({json.dumps(track)}); vars.n.track", "expect": track},
        {"until": f"vars.heard.some(function(h){{ return h.track === {json.dumps(track)} || h.current === {json.dumps(track)} }})", "timeout": 60000},
        {"wait": 500},
        {"eval": f"JSON.stringify(vars.heard.filter(function(h){{ return h.track === {json.dumps(track)} || h.current === {json.dumps(track)} }}))"},
        {"shot": f"track-{track}"},
    ]


def heard(ran, n) -> list:
    said = [json.loads(v) for v in ran.values if isinstance(v, str) and v.startswith("[")]
    return said[n] if n < len(said) else []


def offer(answer: list):
    for h in answer:
        if h.get("offer"):
            return h["offer"]
        if h.get("error") and h["error"] not in ("", "undefined", "null"):
            raise Failed(f"the update check failed: {h['error']}")
    return None


@check("update.tracks", parts=["update.tracks"], timeout=1800)
def tracks(bed):
    """Stable hears of stable releases only and Nightly of both, in 2.6.0 and in this build"""
    newer_than_from(bed)
    real = github.releases([bed.build, FROM])
    nightly, stable = real
    # The next minor version after this build's own, whatever that is by now
    major, minor = re.search(r"(\d+)\.(\d+)\.\d+", bed.app.version()).groups()
    later = f"{major}.{int(minor) + 1}.0"
    later_nightly = github.made_up(f"v{later}-nightly.20291231.999", nightly)
    later_stable = github.made_up(f"v{later}", stable)
    target = bed.build.lstrip("v")
    old_app = old.app(FROM, bed.platform, releases_cache(bed))
    # The .deb asks the apt repo, not GitHub; the AppImage is this build as it updates itself
    new_app = bed.app
    if bed.platform == "linux":
        image = sorted(bed.files.glob("*-x86_64.AppImage"))
        if not image:
            raise Blocked("the release's AppImage is not on this runner")
        here = bed.work / "new"
        here.mkdir(exist_ok=True)
        shutil.copyfile(image[0], here / image[0].name)
        new_app = App(old.unpack_appimage(here / image[0].name), "linux")
    script = [{"eval": LISTEN, "expect": True}, *ask("stable"), *ask("nightly")]
    with github.StandIn(bed, real) as stand:
        ran = old_app.drive(script, out=bed.out, root=bed.root("old"), name="old-2.6.0", timeout=300)
        # A stable release under test is for both tracks, a nightly for Nightly only
        on_stable = None if "-nightly." in target else target
        expect(offer(heard(ran, 0)) == on_stable, f"2.6.0 on Stable was offered {offer(heard(ran, 0))}, not {on_stable}")
        expect(offer(heard(ran, 1)) == target, f"2.6.0 on Nightly was offered {offer(heard(ran, 1))}, not {target}")
        bed.note(f"2.6.0: stable {heard(ran, 0)}, nightly {heard(ran, 1)}")

        stand.listed = [later_nightly, stable, nightly]
        ran = new_app.drive(script, out=bed.out, root=bed.root("a"), name="new-later-nightly", timeout=300)
        expect(offer(heard(ran, 0)) is None, f"this build on Stable was offered {offer(heard(ran, 0))} with only a newer nightly out")
        expect(offer(heard(ran, 1)) == f"{later}-nightly.20291231.999", f"this build on Nightly was offered {offer(heard(ran, 1))}")

        stand.listed = [later_stable, later_nightly, stable, nightly]
        ran = new_app.drive(script, out=bed.out, root=bed.root("b"), name="new-later-stable", timeout=300)
        expect(offer(heard(ran, 0)) == later, f"this build on Stable was offered {offer(heard(ran, 0))}, not the stable {later}")
        expect(offer(heard(ran, 1)) == later, f"this build on Nightly was offered {offer(heard(ran, 1))}, not {later}, the newest of both")
        bed.note(f"asked: {len(stand.asked)} times")
