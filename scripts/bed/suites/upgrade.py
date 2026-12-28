"""2.6.0 replaced by this build from the outside: the .deb and .rpm upgraded by apt and dnf
over a filled library, and a host service of 2.6.0 still running when this build's window
opens (#2042)."""

import json
import os
import pathlib
import shutil
import socket
import subprocess
import time

from kit import App, Blocked, Drive, Failed, check, expect
from kit import fill, old
from suites.install import PREP, container, read

FROM = "v2.6.0"


def drive_line(json_file, out_dir, log, root=""):
    r = f"--root {root} " if root else ""
    return (f"su alex -c 'cd ~ && export XDG_RUNTIME_DIR=$HOME/.run QT_FORCE_STDERR_LOGGING=1 ANIBEAM_SILENT=1; mkdir -p $XDG_RUNTIME_DIR;"
            f" chmod 700 $XDG_RUNTIME_DIR; xvfb-run -a -s \"-screen 0 1920x1200x24\" anibeam {r}--drive {json_file} --out {out_dir}"
            f" --width 1600 --height 1000' > {log} 2>&1; echo $? > {log}.code")


def package_script(family, old_file, new_glob) -> str:
    if family == "ubuntu":
        put_old = f"apt-get install -y -qq /old/{old_file} > /out/install-old.log 2>&1"
        put_new = f"apt-get install -y -qq {new_glob} > /out/upgrade.log 2>&1; echo $? > /out/upgrade.code"
        fonts = "fonts-dejavu-core"
    else:
        put_old = f"dnf install -y -q --nogpgcheck /old/{old_file} > /out/install-old.log 2>&1"
        put_new = f"dnf upgrade -y -q --nogpgcheck {new_glob} > /out/upgrade.log 2>&1; echo $? > /out/upgrade.code"
        fonts = "dejavu-sans-fonts"
    return f"""set -u
{PREP[family].format(extra=fonts)}
{put_old}
anibeam --version > /out/version-old.txt 2>&1
useradd -m -d /srv/alex alex 2>/dev/null || true
chmod -R a+rwX /shows
chown -R alex /out
{drive_line('/out/fill.json', '/out/shots', '/out/old-fill.log')}
{drive_line('/out/read-old.json', '/out/shots', '/out/old-read.log')}
su alex -c 'cp -a ~/.local/share/anibeam /out/data-old'
{put_new}
anibeam --version > /out/version-new.txt 2>&1
{drive_line('/out/read-new.json', '/out/shots', '/out/new-read.log')}
su alex -c 'cp -a ~/.local/share/anibeam /out/data-new'
chown -R alex /out
"""


def drive_of(out: pathlib.Path, name: str) -> Drive:
    log = read(out, name)
    code = read(out, name + ".code")
    return Drive(int(code or 1), log, 0, out)


def package_check(kind, image, family, pattern_old, pattern_new):
    def run(bed):
        old.newer(bed)
        new = sorted(bed.files.glob(pattern_new)) if bed.files else []
        if not new:
            raise Blocked(f"the release's {pattern_new} is not on this runner")
        old_file = old.fetch(FROM, pattern_old, bed.work.parent / "releases")
        lib = fill.library(bed.work / "library", bed.clips)
        out = bed.out / kind
        out.mkdir(parents=True, exist_ok=True)
        for name, steps in (("fill", fill.fill(FROM, pathlib.Path("/shows"))), ("read-old", fill.read(FROM, "old")),
                            ("read-new", fill.read("", "new"))):
            (out / f"{name}.json").write_text(json.dumps(steps), encoding="utf-8")
        script = package_script(family, old_file.name, f"/files/{new[0].name}")
        extra = ["-v", f"{old_file.parent}:/old:ro", "-v", f"{lib}:/shows"]
        done = container(bed, image, script, kind, mounts=extra)
        expect("2.6.0" in read(done, "version-old.txt"), f"2.6.0's {kind} did not install: {read(done, 'install-old.log')[-800:]}")
        filled = drive_of(done, "old-fill.log")
        expect(filled.ok, f"2.6.0 could not be filled: {filled.failure}\n{filled.log[-1500:]}")
        no, _ = fill.refused(filled.values)
        expect(not no, "2.6.0 refused the fill:\n" + "\n".join(no))
        before = fill.the_read(drive_of(done, "old-read.log").values)
        expect(read(done, "upgrade.code") == "0", f"the upgrade failed:\n{read(done, 'upgrade.log')[-2000:]}")
        said = read(done, "version-new.txt")
        expect(bed.build.isdigit() or bed.build.lstrip("v") in said, f"after the upgrade anibeam says {said!r}")
        new_read = drive_of(done, "new-read.log")
        expect(new_read.ok, f"this build did not open the upgraded library: {new_read.failure}\n{new_read.log[-1500:]}")
        after = fill.the_read(new_read.values)
        expect(not new_read.warnings, "errors in the new build's log:\n" + "\n".join(new_read.warnings[:10]))
        found, _ = fill.compare_reads(before, after)
        snap = fill.snapshot(done / "data-old", bed.work / "snap")
        rows, counts = fill.compare_rows(snap, done / "data-new")
        bed.note(f"{said}; {sum(k for _, k in counts.values())} of {sum(n for n, _ in counts.values())} rows found as they were")
        ours, theirs = fill.verdict(out, found, rows)
        if theirs:
            bed.note(f"{len(theirs)} differences in what providers gave, in {kind}/provided.txt")
        expect(not ours, f"{len(ours)} differences in the person's data:\n" + "\n".join(ours[:30]))

    run.__doc__ = f"2.6.0's .{kind} upgraded to this build's by the package manager keeps the person's whole library"
    check(f"update.package.{kind}", on="linux", parts=["update.package"], timeout=2400)(run)


package_check("deb", "ubuntu:24.04", "ubuntu", "anibeam_*_amd64.deb", "anibeam_*_amd64.deb")
package_check("rpm", "fedora:41", "fedora", "anibeam-*.x86_64.rpm", "anibeam-*.x86_64.rpm")


# ---- the host service


UNIT = """[Unit]
Description=Anibeam host service for other devices
StartLimitIntervalSec=120
StartLimitBurst=5

[Service]
Type=simple
ExecStart={exe} serve
Restart=on-failure
RestartSec=10
RestartPreventExitStatus=3

[Install]
WantedBy=default.target
"""


def ask(sock: pathlib.Path, question: str, wait=5.0):
    """One line to the service, one line back; None when it hangs up or says nothing."""
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.settimeout(wait)
            s.connect(str(sock))
            s.sendall(question.encode() + b"\n")
            got = b""
            while not got.endswith(b"\n"):
                part = s.recv(256)
                if not part:
                    break
                got += part
            return got.decode().strip() or None
    except OSError:
        return None


def until(test, seconds, what):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        v = test()
        if v:
            return v
        time.sleep(0.25)
    raise Failed(f"{what} within {seconds} s")


@check("update.host", on="linux", parts=["update.host"], timeout=2400)
def host(bed):
    """A host service of 2.6.0 left running through the update is restarted on this build by its first window, and keeps the library"""
    old.newer(bed)
    uid = os.getuid()
    subprocess.run(["sudo", "loginctl", "enable-linger", str(os.environ.get("USER") or uid)], capture_output=True)
    run_dir = pathlib.Path(f"/run/user/{uid}")
    try:
        until(lambda: (run_dir / "bus").exists(), 30, "no user manager came up")
    except Failed as e:
        raise Blocked(str(e))
    env = {"XDG_RUNTIME_DIR": run_dir, "DBUS_SESSION_BUS_ADDRESS": f"unix:path={run_dir}/bus"}
    full = {**os.environ, **{k: str(v) for k, v in env.items()}}
    ctl = lambda *a: subprocess.run(["systemctl", "--user", *a], capture_output=True, text=True, env=full)
    if ctl("show-environment").returncode:
        raise Blocked("systemctl --user cannot reach a user manager here")
    subprocess.run(["sudo", "apt-get", "install", "-y", "-qq", "libfuse2t64"], capture_output=True)

    home = pathlib.Path.home()
    exe = home / ".local" / "bin" / "anibeam"
    exe.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(old.fetch(FROM, "*x86_64.AppImage", bed.work.parent / "releases"), exe)
    exe.chmod(0o755)
    app = App(exe, "linux")
    lib = fill.library(bed.work / "library", bed.clips)
    ran = app.drive(fill.fill(FROM, lib), out=bed.out, root=None, name="old-fill", timeout=1200, env=env)
    no, _ = fill.refused(ran.values)
    expect(not no, "2.6.0 refused the fill:\n" + "\n".join(no))
    before = fill.the_read(app.drive(fill.read(FROM, "old"), out=bed.out, root=None, name="old-read", env=env).values)

    unit = home / ".config" / "systemd" / "user" / "anibeam-host.service"
    unit.parent.mkdir(parents=True, exist_ok=True)
    unit.write_text(UNIT.format(exe=exe), encoding="utf-8")
    sock = run_dir / "anibeam-host.sock"
    try:
        ctl("daemon-reload")
        started = ctl("enable", "--now", "anibeam-host")
        expect(started.returncode == 0, f"2.6.0's host service did not start: {started.stderr}")
        until(lambda: ask(sock, "status") == "serving", 60, "2.6.0's service never said it was serving")
        pid_old = ctl("show", "anibeam-host", "-p", "MainPID", "--value").stdout.strip()
        bed.note(f"2.6.0's service, pid {pid_old}, answers version with {ask(sock, 'version')!r}")

        # The update, the way the AppImage's own updater does it: the new file renamed over the old
        part = exe.with_name("anibeam.part")
        shutil.copyfile(sorted(bed.files.glob("*-x86_64.AppImage"))[0], part)
        part.chmod(0o755)
        part.replace(exe)

        ran = App(exe, "linux").drive(fill.read("", "new"), out=bed.out, root=None, name="new-read", timeout=600, env=env)
        after = fill.the_read(ran.values)
        answer = until(lambda: ask(sock, "version"), 30, "the service did not answer which build it runs after the window opened")
        pid_new = ctl("show", "anibeam-host", "-p", "MainPID", "--value").stdout.strip()
        state = ctl("show", "anibeam-host", "-p", "ActiveState", "--value").stdout.strip()
        bed.note(f"after this build's window: service pid {pid_new}, {state}, runs {answer}")
        expect(answer == bed.build.lstrip("v").split("+")[0] or bed.build.lstrip("v") in answer,
               f"the host service still runs {answer!r} after this build's window opened")
        expect(pid_new != pid_old, "the host service was not restarted")
        until(lambda: ask(sock, "status") == "serving", 60, "the restarted service did not take the library back")
        data = home / ".local" / "share" / "anibeam"
        expect((data / "library.db").exists(), "no library.db after the window and the service")
        ours, theirs = fill.verdict(bed.out, *fill.compare_reads(before, after)[:1], [])
        expect(not ours, "the library differs after the update:\n" + "\n".join(ours[:30]))
        journal = subprocess.run(["journalctl", "--user", "-u", "anibeam-host", "--no-pager", "-n", "60"],
                                 capture_output=True, text=True, env=full).stdout
        (bed.out / "service.log").write_text(journal, encoding="utf-8")
    finally:
        ctl("disable", "--now", "anibeam-host")
        unit.unlink(missing_ok=True)
        ctl("daemon-reload")
