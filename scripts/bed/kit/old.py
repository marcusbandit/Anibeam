"""Released versions of Anibeam, fetched from their GitHub releases and started the way each
was shipped, for the update checks. Every one keeps its data under `--root` like this build."""

import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import zipfile

from .app import App
from .checks import Blocked

# Every stable release whose data people may still have. 2.1.0, 2.2.1 and 2.3.0 came out with
# a release right after them and the same database.
STABLES = ["v2.0.0", "v2.2.0", "v2.3.1", "v2.4.0", "v2.5.0", "v2.5.1", "v2.6.0"]
REPO = os.environ.get("GITHUB_REPOSITORY", "marcusbandit/Anibeam")


def version(tag: str) -> tuple:
    return tuple(int(x) for x in tag.lstrip("v").split("-")[0].split("."))


def newer(bed):
    """Blocks an update check when the build under test is not newer than 2.6.0, the last
    version these checks update from and the last with its data in one file (#2026)."""
    said = re.search(r"\d+\.\d+\.\d+", bed.build)
    if said and version(said[0]) <= version(STABLES[-1]):
        raise Blocked(f"the build under test is {bed.build}, and this check updates to one newer than {STABLES[-1]}")


def sh(*args, timeout=900, check=True, **more):
    done = subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=timeout,
                          encoding="utf-8", errors="replace", **more)
    if check and done.returncode:
        raise Blocked(f"{' '.join(map(str, args))[:200]} exited {done.returncode}: {(done.stderr or done.stdout)[-1500:]}")
    return done


def fetch(tag: str, pattern: str, cache: pathlib.Path) -> pathlib.Path:
    """One file of a release, downloaded once per job."""
    folder = cache / tag
    found = sorted(folder.glob(pattern)) if folder.exists() else []
    if not found:
        folder.mkdir(parents=True, exist_ok=True)
        gh = shutil.which("gh")
        if not gh:
            raise Blocked("this runner has no gh to fetch a release with")
        sh(gh, "release", "download", tag, "-R", REPO, "-p", pattern, "-D", folder, "--clobber", timeout=1200)
        found = sorted(folder.glob(pattern))
    if not found:
        raise Blocked(f"{tag} has no file like {pattern}")
    return found[0]


def assets(tag: str) -> list:
    done = sh("gh", "release", "view", tag, "-R", REPO, "--json", "assets", "--jq", "[.assets[].name]")
    return json.loads(done.stdout)


def unpack_appimage(image: pathlib.Path) -> pathlib.Path:
    """The AppImage opened up once, so it starts with no FUSE. Its AppRun is what runs."""
    into = image.parent / "unpacked"
    if not (into / "squashfs-root" / "AppRun").exists():
        into.mkdir(exist_ok=True)
        image.chmod(0o755)
        sh(image, "--appimage-extract", cwd=into, timeout=600)
    return into / "squashfs-root" / "AppRun"


def unpack_zip(file: pathlib.Path) -> pathlib.Path:
    into = file.parent / "unpacked"
    if not into.exists():
        with zipfile.ZipFile(file) as z:
            z.extractall(into)
    # Older versions spelled the file with a capital B.
    exe = sorted(f for f in into.rglob("*.exe") if f.name.lower() == "anibeam.exe")
    if not exe:
        raise Blocked(f"no anibeam.exe in {file.name}")
    return exe[0]


def unpack_dmg(file: pathlib.Path) -> pathlib.Path:
    """The app copied out of the dmg, as a person drags it out."""
    into = file.parent / "unpacked"
    apps = sorted(into.glob("*.app")) if into.exists() else []
    if not apps:
        into.mkdir(exist_ok=True)
        mount = file.parent / "mnt"
        mount.mkdir(exist_ok=True)
        sh("hdiutil", "attach", "-nobrowse", "-quiet", "-mountpoint", mount, file)
        try:
            for app in mount.glob("*.app"):
                sh("ditto", app, into / app.name)
        finally:
            sh("hdiutil", "detach", "-quiet", mount, check=False)
        sh("xattr", "-dr", "com.apple.quarantine", into, check=False)
        apps = sorted(into.glob("*.app"))
    if not apps:
        raise Blocked(f"no app in {file.name}")
    exe = [p for p in (apps[0] / "Contents" / "MacOS").iterdir() if p.name.lower() == "anibeam"]
    return exe[0]


# 2.0.0 shipped as a bare binary linked against the system's Qt and MpvQt of its day. It runs in
# an Arch container whose packages come from the Arch Linux Archive of its release date.
ARCH_DAY = "2026/10/13"
DOCKERFILE = f"""FROM archlinux:latest
RUN echo 'Server=https://archive.archlinux.org/repos/{ARCH_DAY}/$repo/os/$arch' > /etc/pacman.d/mirrorlist \\
 && sed -i 's/^SigLevel.*/SigLevel = Never/' /etc/pacman.conf \\
 && pacman -Syyuu --noconfirm qt6-declarative qt6-svg qt6-shadertools qt6-5compat mpvqt mpv \\
      xorg-server-xvfb xorg-xauth mesa ttf-dejavu sqlite > /dev/null \\
 && pacman -Scc --noconfirm > /dev/null
COPY anibeam /opt/anibeam
RUN chmod 755 /opt/anibeam
"""
RUN_IN_DOCKER = """#!/bin/sh
# 2.0.0 in its container, with the same paths as outside and this user's ids. ANIBEAM_DOCKER_ARGS
# adds what a check needs, such as -e and --add-host
home="${TMPDIR:-/tmp}/anibeam-200-home"; mkdir -p "$home"
exec docker run --rm -i --network host -u "$(id -u):$(id -g)" -v /tmp:/tmp -v "$PWD:$PWD" -w "$PWD" \\
  -e HOME="$home" -e XDG_RUNTIME_DIR="$home" -e QT_FORCE_STDERR_LOGGING=1 -e ANIBEAM_SILENT=1 \\
  -e QT_QUICK_BACKEND=software $ANIBEAM_DOCKER_ARGS IMAGE \\
  xvfb-run -a -s "-screen 0 1920x1200x24" /opt/anibeam "$@"
"""


def docker_200(cache: pathlib.Path) -> pathlib.Path:
    if not shutil.which("docker"):
        raise Blocked("2.0.0 runs in a container, and this runner has no docker")
    binary = fetch("v2.0.0", "anibeam-2.0.0", cache)
    folder = binary.parent / "image"
    folder.mkdir(exist_ok=True)
    shutil.copyfile(binary, folder / "anibeam")
    (folder / "Dockerfile").write_text(DOCKERFILE, encoding="utf-8")
    image = "anibeam-old:2.0.0"
    if sh("docker", "image", "inspect", image, check=False).returncode:
        sh("docker", "build", "-q", "-t", image, folder, timeout=1800)
    script = binary.parent / "anibeam-200.sh"
    script.write_text(RUN_IN_DOCKER.replace("IMAGE", image), encoding="utf-8")
    script.chmod(0o755)
    return script


def app(tag: str, on: str, cache: pathlib.Path) -> App:
    """The released `tag`, ready to run here with `--root`."""
    if on == "linux":
        if tag == "v2.0.0":
            return App(docker_200(cache), on)
        return App(unpack_appimage(fetch(tag, "*x86_64.AppImage", cache)), on)
    if on == "windows":
        if version(tag) < (2, 3, 1):
            raise Blocked(f"{tag} had no Windows build")
        return App(unpack_zip(fetch(tag, "*windows-x64.zip", cache)), on)
    if on == "macos":
        if version(tag) < (2, 2, 0):
            raise Blocked(f"{tag} had no Mac build")
        if platform.machine() != "arm64":
            raise Blocked("the Mac builds are for Apple silicon")
        return App(unpack_dmg(fetch(tag, "*macos-arm64.dmg", cache)), on)
    raise Blocked(f"no {tag} for {on}")
