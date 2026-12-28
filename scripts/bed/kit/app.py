"""The installed app, used the way a person or a script uses it: --drive and --shoot on every
desktop, and `anibeam ctl` against an open window where there is a Unix socket."""

import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time

from .checks import Blocked, Failed

LINE = re.compile(r"DRIVE ([A-Z]+)(?::| ) ?(.*)")
# What a healthy run never prints. The first is Qt refusing a page, the rest are Rust.
BAD = re.compile(
    r"(?:is not a type|is not installed|Cannot assign|ReferenceError:|TypeError:"
    r"|panicked at|the core panicked|QQmlApplicationEngine failed)"
)
# A value that was missing for a moment. Worth an issue, but nobody sees it.
SMALL = re.compile(r"Unable to assign")


def value(text: str):
    try:
        return json.loads(text)
    except ValueError:
        return text


class Drive:
    """What one --drive run printed: the values of its evals, in order, its shots, its log."""

    def __init__(self, code: int, log: str, seconds: float, out: pathlib.Path):
        self.code, self.log, self.seconds, self.out = code, log, seconds, out
        self.values, self.shots, self.texts, self.failure = [], [], {}, None
        for line in log.splitlines():
            m = LINE.search(line)
            if not m:
                continue
            kind, rest = m.groups()
            if kind == "EVAL":
                self.values.append(value(rest))
            elif kind == "SHOT":
                self.shots.append(rest)
            elif kind == "TEXTS":
                name, _, body = rest.partition(" ")
                self.texts[name] = value(body)
            elif kind == "FAIL":
                self.failure = rest

    @property
    def ok(self):
        return self.code == 0 and self.failure is None

    @property
    def small(self):
        return sorted({line for line in self.log.splitlines() if SMALL.search(line)})

    @property
    def warnings(self):
        """QML errors and Rust panics in the log. A page can draw and still have these."""
        return [line for line in self.log.splitlines() if BAD.search(line)]


class App:
    def __init__(self, exe, platform: str):
        self.exe, self.platform = pathlib.Path(exe), platform

    def env(self, extra: dict | None = None) -> dict:
        env = dict(os.environ)
        # The runner's own Qt must not stand in for one the package forgot
        for name in ("QT_PLUGIN_PATH", "QML2_IMPORT_PATH", "QT_ROOT_DIR", "LD_LIBRARY_PATH", "QMAKE"):
            env.pop(name, None)
        env["QT_FORCE_STDERR_LOGGING"] = "1"
        env["ANIBEAM_SILENT"] = "1"
        for k, v in (extra or {}).items():
            if v is None:
                env.pop(k, None)
            else:
                env[k] = str(v)
        return env

    def run(self, *args, timeout: float = 120, env=None, check=True, input=None):
        """The app with these arguments, to its end. Returns the CompletedProcess."""
        line = f"anibeam {' '.join(map(str, args))[:120]}"
        # Into files, not pipes: a pipe stays open as long as any process the app left behind,
        # and on Windows its torrent client outlives it
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
            def said(f):
                f.seek(0)
                return f.read().decode("utf-8", "replace").replace("\r\n", "\n")

            process = subprocess.Popen(
                [str(self.exe), *map(str, args)], env=self.env(env), stdout=out, stderr=err,
                stdin=subprocess.PIPE if input is not None else subprocess.DEVNULL,
            )
            if input is not None:
                try:
                    process.stdin.write(input.encode("utf-8"))
                    process.stdin.close()
                except OSError:  # it ended without reading
                    pass
            try:
                process.wait(timeout)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
                raise Failed(f"{line} ran past {timeout:.0f} s\n{said(err)[-1500:]}")
            done = subprocess.CompletedProcess(args, process.returncode, said(out), said(err))
        if check and done.returncode:
            raise Failed(
                f"{line} exited {done.returncode}\n"
                f"{(done.stdout + done.stderr)[-2000:]}"
            )
        return done

    def version(self) -> str:
        return self.run("--version").stdout.strip()

    def drive(self, steps, *, out: pathlib.Path, root=None, name="drive", timeout: float = 300,
              size=(1600, 1000), env=None, check=True, args=()) -> Drive:
        """Runs drive steps in an offscreen window of its own. Without `root` it is the user's
        real folders, which on a runner are the runner's own. `args` go on the command line
        too, such as a link the app is started with."""
        out.mkdir(parents=True, exist_ok=True)
        script = out / f"{name}.json"
        script.write_text(json.dumps(steps, ensure_ascii=False, indent=1), encoding="utf-8")
        argv = ["--drive", script, "--out", out, "--width", size[0], "--height", size[1], *args]
        if root is not None:
            argv = ["--root", root, *argv]
        started = time.monotonic()
        done = self.run(*argv, timeout=timeout, env=env, check=False)
        log = done.stderr + done.stdout
        (out / f"{name}.log").write_text(log, encoding="utf-8")
        result = Drive(done.returncode, log, time.monotonic() - started, out)
        if check and not result.ok:
            why = result.failure or f"exit code {done.returncode}\n{log[-2000:]}"
            raise Failed(f"{name}: {why}")
        return result

    def window(self, *, out: pathlib.Path, root=None, name="window", env=None, size=(1600, 1000)):
        """A window that stays open, for a check with two of them or one that restarts things
        around it. `with app.window(...) as w:`. Linux and macOS only (#1205)."""
        if self.platform == "windows":
            raise Blocked("a window that stays open needs `anibeam ctl`, which Windows has not got")
        return Window(self, out, root, name, env, size)


class Window:
    def __init__(self, app: App, out: pathlib.Path, root, name, env, size):
        self.app, self.out, self.root, self.name = app, out, root, name
        self.extra, self.size, self.process = env, size, None

    def __enter__(self):
        try:
            self.start()
        except BaseException:
            # `with` never reaches __exit__ when __enter__ raises
            if self.process is not None:
                self.kill()
            raise
        return self

    def __exit__(self, *exc):
        self.stop()

    def start(self, timeout: float = 60, wait: bool = True):
        """Starts the window and waits until it answers `where`. `wait=False` waits only until
        its control socket answers at all, for a window that is not meant to reach its pages."""
        self.out.mkdir(parents=True, exist_ok=True)
        self.logfile = open(self.out / f"{self.name}.log", "ab")
        args = ["--width", self.size[0], "--height", self.size[1]]
        if self.root is not None:
            args = ["--root", self.root, *args]
        self.process = subprocess.Popen(
            [str(self.app.exe), *map(str, args)], env=self.app.env(self.extra),
            stdout=self.logfile, stderr=self.logfile, stdin=subprocess.DEVNULL,
        )
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if self.process.poll() is not None:
                raise Failed(f"{self.name} closed at once, exit code {self.process.returncode}\n{self.log()[-2000:]}")
            # 3: no window answers on the socket yet
            if wait and self.ctl("where", check=False).returncode == 0:
                return
            if not wait and self.ctl("eval", "true", check=False).returncode != 3:
                return
            time.sleep(0.5)
        raise Failed(f"{self.name} did not open in {timeout:.0f} s\n{self.log()[-2000:]}")

    def stop(self, timeout: float = 30):
        """Closes the window as a person would. One that has to be killed fails the check."""
        if self.process is None:
            return
        if self.process.poll() is None:
            self.ctl("quit", check=False)
        try:
            self.process.wait(timeout)
            code = self.process.returncode
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            code = "killed: it did not close"
        self.process = None
        self.logfile.close()
        if code and sys.exc_info()[0] is None:
            raise Failed(f"{self.name} ended with {code}\n{self.log()[-1500:]}")

    def kill(self):
        """Ends it with no warning, as a power cut or a crash would."""
        self.process.kill()
        self.process.wait()
        self.process = None
        self.logfile.close()

    def log(self) -> str:
        return (self.out / f"{self.name}.log").read_text("utf-8", "replace")

    def ctl(self, *args, timeout: float = 60, check=True, input=None):
        base = ["ctl"] + (["--root", self.root] if self.root is not None else [])
        return self.app.run(*base, *args, timeout=timeout, env=self.extra, check=check, input=input)

    def run(self, steps, timeout: float = 120):
        """Drive steps in this window. Returns the value of the last eval."""
        done = self.ctl(
            "run", "-", "--json", "--timeout", int(timeout * 1000),
            input=json.dumps(steps), timeout=timeout + 15, check=False,
        )
        reply = value(done.stdout.strip() or "null")
        if done.returncode or not isinstance(reply, dict) or not reply.get("ok"):
            why = reply.get("error") if isinstance(reply, dict) else (done.stderr or done.stdout)[-1500:]
            raise Failed(f"{self.name}: {why}")
        return reply.get("result")

    def eval(self, js: str, timeout: float = 60):
        return self.run([{"eval": js}], timeout)

    def call(self, name: str, args: dict | None = None, timeout: float = 60):
        """A core call. Returns its reply and fails the check on an error."""
        said = self.eval(f"Door.call({json.dumps(name)}, {json.dumps(args or {})})", timeout)
        if not isinstance(said, dict) or said.get("error"):
            raise Failed(f"{self.name}: {name} answered {json.dumps(said)[:800]}")
        return said.get("reply")

    def until(self, js: str, timeout: float = 30):
        return self.run([{"until": js, "timeout": int(timeout * 1000), "as": "v"}, {"eval": "vars.v"}], timeout + 5)

    def shot(self, name: str) -> pathlib.Path:
        file = (self.out / f"{name}.png").resolve()
        self.ctl("shot", file)
        return file
