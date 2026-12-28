"""Every package of the release installed the way a person installs it, started, and taken away
again: the AppImage, .deb and .rpm on Ubuntu, Debian, Fedora and Arch in containers, the
Windows installer, zip and install.ps1, the Mac dmg, the Homebrew cask and install.sh."""

import json
import os
import pathlib
import re
import shutil
import subprocess
import time

from kit import Blocked, Failed, check, expect

# A PNG with something drawn in it: an empty frame compresses to a few kilobytes
def picture(path: pathlib.Path) -> bool:
    return path.exists() and path.read_bytes()[1:4] == b"PNG" and path.stat().st_size > 20000


def wanted(bed) -> str:
    """The version the release says it is: 2.7.0-nightly.20261227.433 for v2.7.0-nightly...
    A branch's build has no release to compare with."""
    return "" if bed.build.isdigit() else bed.build.lstrip("v")


def release_file(bed, pattern) -> pathlib.Path:
    found = sorted(bed.files.glob(pattern)) if bed.files else []
    if not found:
        raise Blocked(f"the release's {pattern} was not fetched onto this runner")
    return found[0]


# ---- Linux, in containers

PREP = {
    "ubuntu": "export DEBIAN_FRONTEND=noninteractive; apt-get update -qq > /dev/null; apt-get install -y -qq {extra} xvfb xauth"
              " ca-certificates curl sudo desktop-file-utils xdg-utils file > /dev/null",
    "fedora": "dnf install -y -q {extra} xorg-x11-server-Xvfb xauth curl sudo desktop-file-utils xdg-utils file findutils > /dev/null",
    "arch": "pacman -Syu --noconfirm --needed {extra} xorg-server-xvfb xorg-xauth curl sudo desktop-file-utils xdg-utils file"
            " findutils > /dev/null",
}
# What the AppImage leaves to the host, as linux.yml installs it before its smoke runs
APPIMAGE_LIBS = {
    "ubuntu": "libgl1-mesa-dri libegl1 libglx-mesa0 libxkbcommon-x11-0 libxcb-cursor0 fonts-dejavu-core libfontconfig1"
              " libfreetype6 libharfbuzz0b libfribidi0 libgmp10 libexpat1 libgpg-error0 libdrm2 libgbm1 libcom-err2",
    "fedora": "mesa-dri-drivers mesa-libEGL mesa-libGL libxkbcommon-x11 xcb-util-cursor libva fontconfig freetype harfbuzz"
              " alsa-lib fribidi gmp expat libdrm mesa-libgbm libcom_err libgpg-error libuuid openssl-libs dejavu-sans-fonts",
    "arch": "mesa libxkbcommon-x11 xcb-util-cursor libva fontconfig freetype2 harfbuzz alsa-lib fribidi gmp expat libdrm ttf-dejavu",
}
# Ubuntu 22.04 names libasound2 without the t64 of the later ones
ALSA = {"ubuntu:22.04": "libasound2", "ubuntu:24.04": "libasound2t64", "debian:trixie": "libasound2t64"}

# The person, and the checks every container makes as that person. `anibeam` is what they
# start; it writes into their own folders once, which uninstalling must leave.
AS_PERSON = r"""
useradd -m -d /srv/alex alex 2>/dev/null || true
cat > /tmp/person.sh <<'EOF'
set -u
cd "$HOME"
export XDG_RUNTIME_DIR="$HOME/.run"; mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
export QT_FORCE_STDERR_LOGGING=1 ANIBEAM_SILENT=1
$APP --version > /out/version.txt 2> /out/version.log; echo $? > /out/version.code
xvfb-run -a -s "-screen 0 1920x1080x24" $APP --root "$HOME/sandbox" --shoot /out/home.png --page home --width 1600 --height 1000 \
  > /out/home.log 2>&1; echo $? > /out/home.code
# Once in the person's own folders, the way the menu starts it
xvfb-run -a -s "-screen 0 1920x1080x24" $APP --shoot /out/own.png --page library --width 1600 --height 1000 \
  > /out/own.log 2>&1; echo $? > /out/own.code
find "$HOME/.local/share/anibeam" "$HOME/.config/anibeam" -maxdepth 2 2>/dev/null | sort > /out/data-before.txt
EOF
chmod 755 /tmp/person.sh
chown -R alex /out
"""

LEFT = r"""
find / -xdev \( -path /proc -o -path /sys -o -path /out -o -path /files -o -path /var/cache -o -path /var/lib/dpkg/info -o -path /var/log \) -prune \
  -o -iname '*anibeam*' -print 2>/dev/null | sort > /out/left.txt
find /srv/alex/.local/share/anibeam /srv/alex/.config/anibeam -maxdepth 2 2>/dev/null | sort > /out/data-after.txt
"""


def container(bed, image: str, script: str, name: str, timeout=1500, mounts=()) -> pathlib.Path:
    """Runs `script` as root in a fresh `image`, with the release's files at /files and its
    own out folder at /out. Returns the out folder."""
    if not shutil.which("docker"):
        raise Blocked("this runner has no docker")
    out = bed.out / name
    out.mkdir(parents=True, exist_ok=True)
    (out / "script.sh").write_text(script, encoding="utf-8")
    try:
        done = subprocess.run(
            ["docker", "run", "--rm", "-v", f"{bed.files}:/files:ro", "-v", f"{out}:/out", *mounts, image, "bash", "/out/script.sh"],
            capture_output=True, text=True, timeout=timeout, encoding="utf-8", errors="replace",
        )
    except subprocess.TimeoutExpired:
        subprocess.run(["sudo", "chown", "-R", f"{os.getuid()}:{os.getgid()}", str(out)], capture_output=True)
        raise Failed(f"{name}: the container ran past {timeout} s")
    subprocess.run(["sudo", "chown", "-R", f"{os.getuid()}:{os.getgid()}", str(out)], capture_output=True)
    (out / "container.log").write_text(done.stdout + done.stderr, encoding="utf-8")
    if done.returncode == 125 or "pull access denied" in done.stderr or "TLS handshake timeout" in done.stderr:
        raise Blocked(f"{image} could not be had: {done.stderr[-500:]}")
    return out


def read(out: pathlib.Path, name: str) -> str:
    f = out / name
    return f.read_text("utf-8", "replace").strip() if f.exists() else ""


def started(bed, out: pathlib.Path, where: str):
    """The app said the release's version and drew its pages, in a sandbox and in the person's
    own folders."""
    said = read(out, "version.txt")
    expect(read(out, "version.code") == "0", f"{where}: anibeam --version failed\n{read(out, 'version.log')[-1500:]}\n{read(out, 'container.log')[-1500:]}")
    expect(wanted(bed) in said, f"{where}: the release is {bed.build} and the app says {said!r}")
    for page in ("home", "own"):
        expect(read(out, f"{page}.code") == "0" and picture(out / f"{page}.png"),
               f"{where}: the {page} page did not draw (exit {read(out, page + '.code')})\n{read(out, page + '.log')[-2000:]}")
    expect("library.db" in read(out, "data-before.txt"), f"{where}: the person's own folders got no library: {read(out, 'data-before.txt')}")
    bed.note(f"{where}: {said}")


DISTROS = {
    "ubuntu-24.04": ("ubuntu:24.04", "ubuntu"),
    "debian-13": ("debian:trixie", "ubuntu"),
    "fedora-41": ("fedora:41", "fedora"),
    "fedora-latest": ("fedora:latest", "fedora"),
    "arch": ("archlinux:latest", "arch"),
}


def appimage_script(image, family) -> str:
    libs = APPIMAGE_LIBS[family] + (" " + ALSA[image] if image in ALSA else "")
    return f"""set -u
{PREP[family].format(extra=libs)}
cp /files/*-x86_64.AppImage /tmp/Anibeam.AppImage; chmod 755 /tmp/Anibeam.AppImage
{AS_PERSON}
# No FUSE in a container: the README's way to start it then
su alex -c 'APP="env APPIMAGE_EXTRACT_AND_RUN=1 /tmp/Anibeam.AppImage" bash /tmp/person.sh'
"""


def appimage_check(name, image, family):
    def run(bed):
        release_file(bed, "*-x86_64.AppImage")
        out = container(bed, image, appimage_script(image, family), name)
        started(bed, out, name)

    run.__doc__ = f"The AppImage starts on {name} and draws its pages, in a sandbox and in the person's folders"
    check(f"install.appimage.{name}", on="linux", parts=["install.linux.appimage", "install.start"], timeout=1800)(run)


for _name, (_image, _family) in DISTROS.items():
    appimage_check(_name, _image, _family)


@check("install.appimage.fuse", on="linux", parts=["install.linux.appimage", "install.start"], timeout=900)
def appimage_fuse(bed):
    """The AppImage starts on this Ubuntu with FUSE, made executable and run as it was downloaded"""
    image = release_file(bed, "*-x86_64.AppImage")
    subprocess.run(["sudo", "apt-get", "install", "-y", "-qq", "libfuse2t64"], capture_output=True)
    if not shutil.which("fusermount") and not shutil.which("fusermount3"):
        raise Blocked("no fusermount on this runner")
    mine = bed.work / "Anibeam.AppImage"
    shutil.copyfile(image, mine)
    mine.chmod(0o755)
    from kit import App
    app = App(mine, "linux")
    said = app.version()
    expect(wanted(bed) in said, f"the release is {bed.build} and the AppImage says {said!r}")
    ran = app.drive([{"page": "home", "shot": "home"}, {"page": "settings", "shot": "settings"}], out=bed.out, root=bed.root(), name="fuse")
    expect(len(ran.shots) == 2, f"{len(ran.shots)} pictures of 2")
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
    def left():
        return [l for l in pathlib.Path("/proc/mounts").read_text().splitlines() if ".mount_Anibea" in l]
    end = time.monotonic() + 15
    while left() and time.monotonic() < end:
        time.sleep(0.25)
    bed.note(f"{said}; mounts it left: {left()}")
    if left():
        users = []
        for proc in pathlib.Path("/proc").glob("[0-9]*"):
            try:
                exe = os.readlink(proc / "exe")
                cmd = (proc / "cmdline").read_bytes().replace(b"\0", b" ").decode("utf-8", "replace")
            except OSError:
                continue
            if ".mount_Anibea" in exe or "Anibeam.AppImage" in cmd:
                users.append(f"{proc.name} {exe} | {cmd[:200]}")
        (bed.out / "still-running.txt").write_text("\n".join(users) + "\n", encoding="utf-8")
        raise Failed(f"the AppImage is still mounted after it ended: {left()}\nstill running:\n" + "\n".join(users))


@check("install.appimage.ubuntu-22.04", on="linux", parts=["install.linux.appimage"], timeout=1200)
def appimage_old_ubuntu(bed):
    """On Ubuntu 22.04, older than the glibc 2.39 the README asks for, the AppImage says why it cannot start"""
    release_file(bed, "*-x86_64.AppImage")
    out = container(bed, "ubuntu:22.04", appimage_script("ubuntu:22.04", "ubuntu"), "ubuntu-22.04")
    said = read(out, "version.log") + read(out, "version.txt")
    bed.note(f"exit {read(out, 'version.code')}: {said[-300:]}")
    if read(out, "version.code") == "0":
        started(bed, out, "ubuntu-22.04")
        return
    expect("GLIBC" in said, f"it fails on Ubuntu 22.04 without naming glibc:\n{said[-1500:]}")


def package_script(image, family, kind) -> str:
    if kind == "deb":
        put = "apt-get install -y -qq /files/anibeam_*_amd64.deb > /out/install.log 2>&1; echo $? > /out/install.code"
        take = "apt-get remove -y -qq anibeam > /out/remove.log 2>&1; echo $? > /out/remove.code; apt-get purge -y -qq anibeam >> /out/remove.log 2>&1"
        owns = "dpkg -L anibeam > /out/owned.txt"
    else:
        put = "dnf install -y -q --nogpgcheck /files/anibeam-*.x86_64.rpm > /out/install.log 2>&1; echo $? > /out/install.code"
        take = "dnf remove -y -q anibeam > /out/remove.log 2>&1; echo $? > /out/remove.code"
        owns = "rpm -ql anibeam > /out/owned.txt"
    fonts = "fonts-dejavu-core" if family == "ubuntu" else "dejavu-sans-fonts"
    return f"""set -u
{PREP[family].format(extra=fonts)}
{put}
{owns}
ls -la /usr/bin/anibeam /opt/anibeam > /out/installed.txt 2>&1
grep -h -E '^(Exec|MimeType|Icon)=' /usr/share/applications/com.marcusrosado.Anibeam.desktop > /out/entry.txt 2>&1
ls /usr/share/icons/hicolor/*/apps/com.marcusrosado.Anibeam.* > /out/icons.txt 2>&1
update-desktop-database /usr/share/applications 2>/dev/null
grep -h -E 'x-scheme-handler/(anibeam|magnet)' /usr/share/applications/mimeinfo.cache > /out/mimeinfo.txt 2>&1
{AS_PERSON}
su alex -c 'APP=anibeam bash /tmp/person.sh'
su alex -c 'xdg-mime query default x-scheme-handler/anibeam' > /out/handler.txt 2>&1
{take}
{LEFT}
"""


def package_check(name, image, family, kind):
    def run(bed):
        release_file(bed, "anibeam_*_amd64.deb" if kind == "deb" else "anibeam-*.x86_64.rpm")
        out = container(bed, image, package_script(image, family, kind), f"{kind}-{name}")
        expect(read(out, "install.code") == "0", f"{kind} did not install on {name}:\n{read(out, 'install.log')[-2000:]}")
        started(bed, out, f"{kind} on {name}")
        entry = read(out, "entry.txt")
        expect("x-scheme-handler/anibeam" in entry and "x-scheme-handler/magnet" in entry,
               f"the menu entry does not take anibeam and magnet links: {entry}")
        expect("Exec=anibeam %u" in entry, f"the menu entry does not start anibeam with the link: {entry}")
        expect("com.marcusrosado.Anibeam" in read(out, "icons.txt"), f"no icon: {read(out, 'icons.txt')}")
        expect("com.marcusrosado.Anibeam.desktop" in read(out, "mimeinfo.txt"),
               f"the desktop database does not know the entry takes the links: {read(out, 'mimeinfo.txt')}")
        expect(read(out, "remove.code") == "0", f"{kind} did not uninstall:\n{read(out, 'remove.log')[-1500:]}")
        left = [l for l in read(out, "left.txt").splitlines() if l and not l.startswith("/srv/alex/")]
        expect(not left, f"uninstalling left behind: {left[:20]}")
        after = read(out, "data-after.txt")
        expect("library.db" in after, f"uninstalling took the person's library: {after!r}")
        bed.note(f"left after uninstall: only the person's own data, {len(after.splitlines())} entries")

    run.__doc__ = f"The .{kind} installs on {name}, starts, takes the links, and uninstalls leaving only the library"
    check(f"install.{kind}.{name}", on="linux", parts=[f"install.linux.{kind}", "install.linux.entry", "install.start"], timeout=1800)(run)


for _name in ("ubuntu-24.04", "debian-13"):
    package_check(_name, DISTROS[_name][0], "ubuntu", "deb")
for _name in ("fedora-41", "fedora-latest"):
    package_check(_name, DISTROS[_name][0], "fedora", "rpm")


@check("install.deb.ubuntu-22.04", on="linux", parts=["install.linux.deb"], timeout=1500)
def deb_old_ubuntu(bed):
    """The .deb either runs on Ubuntu 22.04 or apt refuses it there, never installs something that cannot start"""
    release_file(bed, "anibeam_*_amd64.deb")
    out = container(bed, "ubuntu:22.04", package_script("ubuntu:22.04", "ubuntu", "deb"), "deb-ubuntu-22.04")
    if read(out, "install.code") != "0":
        bed.note(f"apt refused it: {read(out, 'install.log')[-300:]}")
        return
    said = read(out, "version.log") + read(out, "version.txt")
    expect(read(out, "version.code") == "0",
           f"apt installed the .deb on Ubuntu 22.04, and it cannot start there:\n{said[-800:]}")


# ---- install.sh


SCRIPT_AS_PERSON = r"""
useradd -m -d /srv/alex alex 2>/dev/null || true
echo 'alex ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/alex
cp /files/install.sh /tmp/install.sh; chmod 755 /tmp/install.sh
run() { su alex -c "cd ~ && $1 sh /tmp/install.sh" > "/out/install-$2.log" 2>&1; echo $? > "/out/install-$2.code"; }
version() { su alex -c 'APPIMAGE_EXTRACT_AND_RUN=1 ~/.local/bin/anibeam --version' > "/out/version-$1.txt" 2> "/out/version-$1.log"; echo $? > "/out/version-$1.code"; }
# A bare system first: the script names what is missing
run "{env} ANIBEAM_CHANNEL=stable" stable
version bare
# Then the libraries a desktop has
{libs}
version stable
run "{env} ANIBEAM_CHANNEL=nightly" nightly
version nightly
su alex -c 'ls -la ~/.local/bin/anibeam; cat ~/.local/share/applications/com.marcusrosado.Anibeam.desktop; ls -la ~/.local/share/icons/hicolor/512x512/apps/' > /out/placed.txt 2>&1
"""

PACKAGES_AS_PERSON = r"""
useradd -m -d /srv/alex alex 2>/dev/null || true
echo 'alex ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/alex
cp /files/install.sh /tmp/install.sh; chmod 755 /tmp/install.sh
su alex -c 'cd ~ && ANIBEAM_PACKAGE=1 sh /tmp/install.sh' > /out/install.log 2>&1; echo $? > /out/install.code
su alex -c '/usr/bin/anibeam --version' > /out/version.txt 2> /out/version.log; echo $? > /out/version.code
"""

INSTALL_LIBS = {
    "ubuntu": "DEBIAN_FRONTEND=noninteractive apt-get install -y -qq {libs} > /dev/null",
    "fedora": "dnf install -y -q {libs} > /dev/null",
    "arch": "pacman -S --noconfirm --needed {libs} > /dev/null",
}


def script_run(bed, image, family, name, packages=False):
    files = bed.work / "script-files"
    files.mkdir(exist_ok=True)
    shutil.copyfile(bed.repo / "site" / "install.sh", files / "install.sh")
    libs = APPIMAGE_LIBS[family] + (" " + ALSA[image] if image in ALSA else "")
    body = PACKAGES_AS_PERSON if packages else SCRIPT_AS_PERSON.replace("{env}", "").replace(
        "{libs}", INSTALL_LIBS[family].format(libs=libs))
    saved, bed.files = bed.files, files
    try:
        return container(bed, image, f"set -u\n{PREP[family].format(extra='')}\n" + body, name)
    finally:
        bed.files = saved


def newest(channel) -> str:
    """The version GitHub names newest on a channel, the way install.sh asks."""
    api = "releases/latest" if channel == "stable" else "releases?per_page=30"
    done = subprocess.run(["gh", "api", f"repos/{os.environ.get('GITHUB_REPOSITORY', 'marcusbandit/Anibeam')}/{api}",
                           "--jq", ".tag_name" if channel == "stable" else
                           "[.[] | select(.tag_name | test(\"^v[0-9.]+(-nightly\\\\.[0-9.]+)?$\"))][0].tag_name"],
                          capture_output=True, text=True)
    if done.returncode:
        raise Blocked(f"GitHub's release list could not be read: {done.stderr[-300:]}")
    return done.stdout.strip().lstrip("v")


def script_check(name, image, family):
    def run(bed):
        out = script_run(bed, image, family, name)
        said = read(out, "install-stable.log")
        expect(read(out, "install-stable.code") == "0", f"install.sh stable failed on {name}:\n{said[-2000:]}")
        if read(out, "version-bare.code") != "0":
            expect("Anibeam needs libraries this system lacks" in said and "Install them with" in said,
                   f"on a bare {name} the AppImage cannot start, and install.sh did not say which libraries to install:\n{said[-1500:]}")
        for channel in ("stable", "nightly"):
            expect(read(out, f"install-{channel}.code") == "0", f"install.sh {channel} failed on {name}:\n{read(out, f'install-{channel}.log')[-2000:]}")
            got = read(out, f"version-{channel}.txt")
            expect(read(out, f"version-{channel}.code") == "0",
                   f"{channel}: the installed app did not start:\n{read(out, f'version-{channel}.log')[-1000:]}")
            top = newest(channel)
            expect(top in got, f"{channel}: GitHub's newest is {top}, and install.sh put in {got!r}")
            if channel == "nightly" and top != wanted(bed):
                bed.note(f"a newer nightly than {bed.build} is out, {top}")
            bed.note(f"{channel}: {got}")
        placed = read(out, "placed.txt")
        expect(".local/bin/anibeam" in placed, f"no ~/.local/bin/anibeam:\n{placed[-800:]}")
        expect("MimeType=x-scheme-handler/anibeam;x-scheme-handler/magnet;" in placed,
               f"the menu entry does not take the links:\n{placed[-800:]}")
        expect("com.marcusrosado.Anibeam.png" in placed, f"no icon:\n{placed[-800:]}")

    run.__doc__ = f"install.sh puts the AppImage, its menu entry and icon in place on {name}, on the stable and the nightly track"
    check(f"install.script.{name}", on="linux", parts=["install.linux.script", "install.linux.entry"], timeout=1800)(run)


for _name in ("ubuntu-24.04", "fedora-41", "arch"):
    script_check(_name, DISTROS[_name][0], DISTROS[_name][1])


@check("install.script.packages", on="linux", parts=["install.linux.script"], timeout=1800)
def script_packages(bed):
    """install.sh with ANIBEAM_PACKAGE=1 installs the newest stable from the apt and the dnf repo"""
    top = newest("stable")
    for name, (image, family) in (("debian-13", DISTROS["debian-13"]), ("fedora-41", DISTROS["fedora-41"])):
        out = script_run(bed, image, family, f"package-{name}", packages=True)
        expect(read(out, "install.code") == "0", f"install.sh ANIBEAM_PACKAGE=1 failed on {name}:\n{read(out, 'install.log')[-2000:]}")
        said = read(out, "version.txt")
        expect(top in said, f"{name}: the newest stable is {top}, and the repo put in {said!r}\n{read(out, 'version.log')[-500:]}")
        bed.note(f"{name}: {said}")


# ---- the user's own desktop on the runner: the AppImage claims the links at its first start


@check("install.entry.links", on="linux", parts=["install.linux.entry"], timeout=900)
def entry_links(bed):
    """After install.sh and a first start, anibeam and magnet links open the AppImage it put in the person's folder"""
    home = bed.work / "home"
    home.mkdir()
    system = pathlib.Path("/usr/share/applications/com.marcusrosado.Anibeam.desktop")
    aside = bed.work / "system-entry.desktop"
    sudo = lambda *a: subprocess.run(["sudo", "-n", *map(str, a)], capture_output=True, text=True)
    subprocess.run(["sudo", "apt-get", "install", "-y", "-qq", "xdg-utils", "desktop-file-utils"], capture_output=True)
    # The runner's own .deb has an entry of the same name; this is about the person's own
    if system.exists():
        sudo("mv", system, aside)
        sudo("update-desktop-database", "/usr/share/applications")
    try:
        env = {**os.environ, "HOME": str(home), "ANIBEAM_CHANNEL": "nightly"}
        for k in ("XDG_DATA_HOME", "XDG_CONFIG_HOME"):
            env.pop(k, None)
        done = subprocess.run(["sh", str(bed.repo / "site" / "install.sh")], env=env, capture_output=True, text=True, timeout=600)
        (bed.out / "install.log").write_text(done.stdout + done.stderr, encoding="utf-8")
        expect(done.returncode == 0, f"install.sh failed:\n{(done.stdout + done.stderr)[-1500:]}")
        from kit import App
        app = App(home / ".local" / "bin" / "anibeam", "linux")
        query = lambda kind: subprocess.run(["xdg-mime", "query", "default", f"x-scheme-handler/{kind}"],
                                            capture_output=True, text=True, env=env).stdout.strip()
        before = {k: query(k) for k in ("anibeam", "magnet")}
        with app.window(out=bed.out, root=None, name="first", env={"HOME": home, "APPIMAGE_EXTRACT_AND_RUN": 1}) as w:
            w.until("frame.item !== null", 60)
            w.shot("first")
        links = {k: query(k) for k in ("anibeam", "magnet")}
        bed.note(f"before the first start: {before}; after: {links}")
        entry = home / ".local" / "share" / "applications" / "com.marcusrosado.Anibeam.desktop"
        expect(entry.exists(), "install.sh left no menu entry in the person's folder")
        text = entry.read_text("utf-8")
        expect(str(home / ".local" / "bin" / "anibeam") in text, f"the person's menu entry does not start the AppImage:\n{text}")
        for k, v in links.items():
            expect(v == entry.name, f"{k} links open with {v!r}, not Anibeam's entry")
    finally:
        if aside.exists():
            sudo("mv", aside, system)
            sudo("update-desktop-database", "/usr/share/applications")


# ---- Windows


def powershell(script: str, timeout=900) -> subprocess.CompletedProcess:
    return subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script],
                          capture_output=True, text=True, timeout=timeout, encoding="utf-8", errors="replace")


def win_paths():
    local, roaming = pathlib.Path(os.environ["LOCALAPPDATA"]), pathlib.Path(os.environ["APPDATA"])
    return {
        "app": local / "Programs" / "Anibeam",
        "menu": roaming / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "Anibeam.lnk",
        "data": local / "anibeam",
        "config": roaming / "anibeam",
    }


UNINSTALL_KEY = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F3B2A51-5E0C-4C7B-9A0E-2B7D3E4A1C90}_is1"


def win_installed() -> dict:
    done = powershell(f"Get-ItemProperty -LiteralPath '{UNINSTALL_KEY}' | ConvertTo-Json -Compress")
    return json.loads(done.stdout) if done.returncode == 0 and done.stdout.strip() else {}


def wait_for(test, seconds, what):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if test():
            return
        time.sleep(0.5)
    raise Failed(f"{what} after {seconds} s")


def setup_silently(setup: pathlib.Path, out: pathlib.Path, name: str):
    log = out / f"{name}.log"
    done = subprocess.run([str(setup), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", f"/LOG={log}"], timeout=600)
    expect(done.returncode == 0, f"the setup exited {done.returncode}; its log is {log.name}")


@check("install.windows.setup", on="windows", parts=["install.windows.setup", "install.start"], timeout=1500)
def windows_setup(bed):
    """The installer puts Anibeam in the person's own folder with a Start menu entry, and its uninstaller takes all of that and leaves the library"""
    p = win_paths()
    expect((p["app"] / "anibeam.exe").exists(), f"no {p['app']}\\anibeam.exe after the silent setup")
    expect(p["menu"].exists(), f"no Start menu entry at {p['menu']}")
    reg = win_installed()
    expect(reg.get("DisplayName") == "Anibeam", f"Apps and features does not list Anibeam: {reg}")
    from kit import App
    app = App(p["app"] / "anibeam.exe", "windows")
    said = app.version()
    expect(wanted(bed) in said, f"the release is {bed.build} and the app says {said!r}")
    expect(wanted(bed).split("-")[0] in str(reg.get("DisplayVersion")), f"Apps and features says {reg.get('DisplayVersion')}")
    # Once in the person's own folders, as the Start menu opens it
    ran = app.drive([{"page": "home", "shot": "home"}, {"page": "library", "shot": "library"}], out=bed.out, root=None, name="own")
    expect(len(ran.shots) == 2, f"{len(ran.shots)} pictures of 2")
    libs = sorted(p["data"].rglob("library.db"))
    expect(libs, f"no library.db under {p['data']} after a start")
    uninstaller = p["app"] / "unins000.exe"
    expect(uninstaller.exists(), "no uninstaller beside the app")
    subprocess.run([str(uninstaller), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"], timeout=300)
    try:
        wait_for(lambda: not p["app"].exists(), 120, f"{p['app']} is still there: {sorted(x.name for x in p['app'].rglob('*'))[:20] if p['app'].exists() else ''}")
        expect(not p["menu"].exists(), "the Start menu entry is still there")
        expect(not win_installed(), "Apps and features still lists Anibeam")
        expect(all(x.exists() for x in libs), f"uninstalling took the library: {libs}")
        bed.note(f"{said}; after uninstall the library stays at {libs[0].parent}")
    finally:
        # The rest of the job uses the installed app
        setup_silently(release_file(bed, "*-setup.exe"), bed.out, "reinstall")


@check("install.windows.zip", on="windows", parts=["install.windows.zip", "install.start"], timeout=900)
def windows_zip(bed):
    """The portable zip runs from a folder with spaces and letters beyond ASCII in its name"""
    import zipfile
    folder = bed.work / "Alex Example's Apps" / "Anibeam ü 試"
    with zipfile.ZipFile(release_file(bed, "*-windows-x64.zip")) as z:
        z.extractall(folder)
    exe = sorted(folder.rglob("anibeam.exe"))
    expect(exe, "no anibeam.exe in the zip")
    from kit import App
    app = App(exe[0], "windows")
    said = app.version()
    expect(wanted(bed) in said, f"the release is {bed.build} and the zip's app says {said!r}")
    ran = app.drive([{"page": "home", "shot": "home"}, {"page": "settings", "shot": "settings"}], out=bed.out,
                    root=bed.root("zip root ü"), name="zip")
    expect(len(ran.shots) == 2, f"{len(ran.shots)} pictures of 2")
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
    bed.note(said)


@check("install.windows.script", on="windows", parts=["install.windows.script", "install.start"], timeout=1500)
def windows_script(bed):
    """install.ps1 installs the newest stable, then the newest nightly over it, with no questions"""
    p = win_paths()
    from kit import App
    try:
        for channel in ("stable", "nightly"):
            script = bed.repo / "site" / "install.ps1"
            done = powershell(f"$env:ANIBEAM_CHANNEL = '{channel}'; & {{ . '{script}' }} *>&1 | Out-String", timeout=900)
            (bed.out / f"install-{channel}.log").write_text(done.stdout + done.stderr, encoding="utf-8")
            expect(done.returncode == 0 and "Anibeam is installed" in done.stdout,
                   f"install.ps1 {channel} failed:\n{(done.stdout + done.stderr)[-1500:]}")
            said = App(p["app"] / "anibeam.exe", "windows").version()
            top = newest(channel)
            expect(top in said, f"{channel}: GitHub's newest is {top} and install.ps1 put in {said!r}")
            bed.note(f"{channel}: {said}")
    finally:
        setup_silently(release_file(bed, "*-setup.exe"), bed.out, "reinstall")


# ---- macOS


@check("install.macos.dmg", on="macos", parts=["install.macos.dmg", "install.start"], timeout=900)
def mac_dmg(bed):
    """The app copied out of the dmg into Applications starts, says its version and draws its pages"""
    bundle = pathlib.Path("/Applications/Anibeam.app")
    expect(bundle.exists(), "no /Applications/Anibeam.app")
    said = bed.app.version()
    expect(wanted(bed) in said, f"the release is {bed.build} and the app says {said!r}")
    plist = subprocess.run(["plutil", "-convert", "json", "-o", "-", str(bundle / "Contents" / "Info.plist")],
                           capture_output=True, text=True).stdout
    info = json.loads(plist or "{}")
    # Links are registered on Linux and Android only (README, docs/safety-audit.md)
    schemes = [s for t in info.get("CFBundleURLTypes", []) for s in t.get("CFBundleURLSchemes", [])]
    expect(wanted(bed).split("-")[0] in str(info.get("CFBundleShortVersionString")), f"Info.plist says {info.get('CFBundleShortVersionString')}")
    ran = bed.drive([{"page": "home", "shot": "home"}, {"page": "settings", "shot": "settings"}], root=bed.root(), name="dmg")
    expect(len(ran.shots) == 2, f"{len(ran.shots)} pictures of 2")
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
    sign = subprocess.run(["codesign", "--verify", "--deep", "--strict", str(bundle)], capture_output=True, text=True)
    bed.note(f"{said}; links it takes: {schemes}; codesign --verify --deep --strict: {'ok' if sign.returncode == 0 else sign.stderr.strip()[-300:]}")


@check("install.macos.cask", on="macos", parts=["install.macos.cask", "install.start"], timeout=1500)
def mac_cask(bed):
    """The Homebrew cask installs the newest stable release, which starts, and uninstalls leaving the library"""
    if not shutil.which("brew"):
        raise Blocked("no Homebrew on this runner")
    apps = bed.work / "CaskApps"
    apps.mkdir()
    repo = f"https://github.com/{os.environ.get('GITHUB_REPOSITORY', 'marcusbandit/Anibeam')}"
    env = {**os.environ, "HOMEBREW_NO_AUTO_UPDATE": "1", "HOMEBREW_NO_INSTALL_CLEANUP": "1"}
    steps = [["brew", "tap", "marcusbandit/anibeam", repo],
             ["brew", "install", "--cask", f"--appdir={apps}", "marcusbandit/anibeam/anibeam"]]
    log = []
    for s in steps:
        done = subprocess.run(s, capture_output=True, text=True, env=env, timeout=900)
        log.append(f"$ {' '.join(s)}\n{done.stdout}{done.stderr}")
        expect(done.returncode == 0, f"{' '.join(s)} failed:\n{(done.stdout + done.stderr)[-1500:]}")
    (bed.out / "brew.log").write_text("\n".join(log), encoding="utf-8")
    from kit import App
    exe = apps / "Anibeam.app" / "Contents" / "MacOS" / "anibeam"
    expect(exe.exists(), f"the cask put no app in {apps}: {sorted(x.name for x in apps.iterdir())}")
    app = App(exe, "macos")
    said = app.version()
    top = newest("stable")
    expect(top in said, f"the newest stable is {top} and the cask installed {said!r}")
    ran = app.drive([{"page": "home", "shot": "home"}], out=bed.out, root=bed.root(), name="cask")
    expect(len(ran.shots) == 1, "the cask's app drew nothing")
    data = bed.root() / "data"
    done = subprocess.run(["brew", "uninstall", "--cask", "marcusbandit/anibeam/anibeam"], capture_output=True, text=True, env=env, timeout=600)
    expect(done.returncode == 0, f"brew uninstall failed:\n{(done.stdout + done.stderr)[-1000:]}")
    expect(not (apps / "Anibeam.app").exists(), "the app is still there after brew uninstall")
    expect(any(data.glob("*.db")), "brew uninstall took the library")
    subprocess.run(["brew", "untap", "marcusbandit/anibeam"], capture_output=True, env=env)
    bed.note(f"cask: {said}")


@check("install.macos.script", on="macos", parts=["install.macos.dmg"], timeout=1200)
def mac_script(bed):
    """install.sh with ANIBEAM_CHANNEL=nightly puts the newest nightly's app in Applications"""
    done = subprocess.run(["sh", str(bed.repo / "site" / "install.sh")], capture_output=True, text=True, timeout=900,
                          env={**os.environ, "ANIBEAM_CHANNEL": "nightly"})
    (bed.out / "install.log").write_text(done.stdout + done.stderr, encoding="utf-8")
    expect(done.returncode == 0, f"install.sh failed:\n{(done.stdout + done.stderr)[-1500:]}")
    said = bed.app.version()
    top = newest("nightly")
    expect(top in said, f"the newest nightly is {top} and install.sh put in {said!r}")
    quarantine = subprocess.run(["xattr", "-p", "com.apple.quarantine", "/Applications/Anibeam.app"], capture_output=True, text=True)
    expect(quarantine.returncode != 0, "the app still carries the quarantine flag, which stops its first start")
    bed.note(said)
