"""Another release beside the one under test, for a check that updates from it or compares
with it on the same runner. Fetched once a job, unpacked where a person would not install it."""

import os
import pathlib
import shutil
import subprocess

from .app import App
from .checks import Blocked


def _fetch(tag: str, patterns, into: pathlib.Path):
    into.mkdir(parents=True, exist_ok=True)
    repo = os.environ.get("GITHUB_REPOSITORY") or "marcusbandit/Anibeam"
    args = ["gh", "release", "download", tag, "-R", repo, "-D", str(into), "--clobber"]
    for p in patterns:
        args += ["-p", p]
    try:
        done = subprocess.run(args, capture_output=True, text=True, timeout=900)
    except (OSError, subprocess.TimeoutExpired) as e:
        raise Blocked(f"could not fetch {tag}: {e}")
    if done.returncode:
        raise Blocked(f"could not fetch {tag}: {done.stderr.strip()[-600:]}")


def unpack_appimage(file: pathlib.Path, into: pathlib.Path) -> pathlib.Path:
    """An AppImage's files in a folder, run through its AppRun: no FUSE needed."""
    run = into / "squashfs-root" / "AppRun"
    if run.exists():
        return run
    into.mkdir(parents=True, exist_ok=True)
    file.chmod(0o755)
    done = subprocess.run([str(file), "--appimage-extract"], cwd=into, capture_output=True, text=True, timeout=600)
    if done.returncode or not run.exists():
        raise Blocked(f"could not unpack {file.name}: {(done.stdout + done.stderr)[-600:]}")
    return run


def release(bed, tag: str) -> App:
    """The release `tag`, ready to run on this runner."""
    folder = bed.work.parent / f"release-{tag}"
    if bed.platform == "linux":
        found = sorted(folder.glob("*.AppImage"))
        if not found:
            _fetch(tag, ["*.AppImage"], folder)
            found = sorted(folder.glob("*.AppImage"))
        if not found:
            raise Blocked(f"{tag} has no AppImage")
        return App(unpack_appimage(found[0], folder), "linux")
    if bed.platform == "macos":
        exe = folder / "Anibeam.app" / "Contents" / "MacOS" / "anibeam"
        if not exe.exists():
            _fetch(tag, ["*.dmg"], folder)
            dmg = sorted(folder.glob("*.dmg"))[0]
            mount = folder / "mnt"
            subprocess.run(["hdiutil", "attach", "-nobrowse", "-quiet", "-mountpoint", str(mount), str(dmg)], check=True, timeout=300)
            try:
                subprocess.run(["ditto", str(mount / "Anibeam.app"), str(folder / "Anibeam.app")], check=True, timeout=300)
            finally:
                subprocess.run(["hdiutil", "detach", "-quiet", str(mount)], timeout=120)
            subprocess.run(["xattr", "-dr", "com.apple.quarantine", str(folder / "Anibeam.app")], capture_output=True)
        return App(exe, "macos")
    exe = next(iter(folder.rglob("anibeam.exe")), None)
    if exe is None:
        _fetch(tag, ["*.zip"], folder)
        shutil.unpack_archive(str(sorted(folder.glob("*.zip"))[0]), str(folder / "app"))
        exe = next(iter(folder.rglob("anibeam.exe")), None)
    if exe is None:
        raise Blocked(f"{tag}'s zip has no anibeam.exe")
    return App(exe, "windows")


def this_appimage(bed) -> App:
    """The build under test from its own AppImage, so a comparison with an older AppImage
    starts both the same way. Linux only."""
    found = sorted(pathlib.Path(bed.files).glob("*.AppImage")) if bed.files else []
    if not found:
        raise Blocked("the release's AppImage is not among its files here")
    return App(unpack_appimage(found[0], bed.work.parent / "release-this"), "linux")
