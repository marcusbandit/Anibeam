"""anibeam-cli and anibeam-relay of the build's own commit, which the workflow's tools job
builds for the Linux checks of the suites in run.py's TOOLS."""

import os
import pathlib
import socket
import subprocess
import time

from .checks import Blocked, Failed


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_port(port: int, host="127.0.0.1", timeout=30.0, process=None):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if process is not None and process.poll() is not None:
            raise Failed(f"the process on port {port} ended with {process.returncode} before it listened")
        try:
            with socket.create_connection((host, port), timeout=1):
                return
        except OSError:
            time.sleep(0.2)
    raise Failed(f"nothing listened on {host}:{port} after {timeout:.0f} s")


def tool(bed, name: str) -> pathlib.Path:
    if bed.tools is None:
        raise Blocked(f"this job was given no {name}: run.py's TOOLS and the workflow's tools job hand it over")
    exe = pathlib.Path(bed.tools) / name
    if not exe.exists():
        raise Blocked(f"the tools folder has no {name}")
    return exe


class Cli:
    """anibeam-cli against one --root."""

    def __init__(self, bed, root=None):
        self.exe, self.root, self.bed = tool(bed, "anibeam-cli"), root, bed

    def run(self, *args, timeout=120, check=True, env=None, input=None, root=True):
        argv = [str(self.exe)] + (["--root", str(self.root)] if root and self.root else []) + [str(a) for a in args]
        full = dict(os.environ, ANIBEAM_SILENT="1", **(env or {}))
        try:
            done = subprocess.run(argv, capture_output=True, text=True, timeout=timeout, env=full, input=input,
                                  encoding="utf-8", errors="replace")
        except subprocess.TimeoutExpired as e:
            raise Failed(f"anibeam-cli {' '.join(map(str, args))[:120]} ran past {timeout} s\n{e.stderr or ''}")
        if check and done.returncode:
            raise Failed(f"anibeam-cli {' '.join(map(str, args))[:120]} exited {done.returncode}\n"
                         f"{(done.stdout + done.stderr)[-2000:]}")
        return done


class Process:
    """A long-running command with its output in a log file, stopped at the end."""

    def __init__(self, argv, log: pathlib.Path, env=None, cwd=None, group=False):
        self.argv, self.logpath, self.env, self.cwd = [str(a) for a in argv], log, env, cwd
        # A group of its own, so it and its children can be killed without the caller
        self.group = group
        self.process = None

    def start(self):
        self.logpath.parent.mkdir(parents=True, exist_ok=True)
        self.file = open(self.logpath, "ab")
        self.process = subprocess.Popen(self.argv, stdout=self.file, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                        env=dict(os.environ, **(self.env or {})), cwd=self.cwd,
                                        start_new_session=self.group)
        return self

    def alive(self):
        return self.process is not None and self.process.poll() is None

    def log(self) -> str:
        return self.logpath.read_text("utf-8", "replace") if self.logpath.exists() else ""

    def stop(self, timeout=15):
        if self.process is None:
            return None
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        code = self.process.returncode
        self.process = None
        self.file.close()
        return code

    def kill(self):
        if self.process is not None:
            self.process.kill()
            self.process.wait()
            self.process = None
            self.file.close()

    def __enter__(self):
        return self.start()

    def __exit__(self, *exc):
        self.stop()


# A window started by hand on a fresh root opens on its first-run introduction, over
# everything; a check that is about something else puts it away as the person's Skip would
QUIET = ("(function(){ var o = frame.item.onboardingPanel; if (o && o.visible) { o.visible = false;"
         " frame.item.escapeStack.pop(o) } return true })()")


def quiet(w):
    w.eval(QUIET)
    return w
