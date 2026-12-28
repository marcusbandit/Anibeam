"""A drive run held by the hand: started in the background, watched line by line, and ended
with no warning when the check says so, as a power cut or a crash would end it."""

import json
import pathlib
import re
import subprocess
import time

from .checks import Failed


class Live:
    def __init__(self, app, steps, *, out: pathlib.Path, root, name: str, env=None, size=(1600, 1000)):
        out.mkdir(parents=True, exist_ok=True)
        self.name, self.out = name, out
        script = out / f"{name}.json"
        script.write_text(json.dumps(steps, ensure_ascii=False, indent=1), encoding="utf-8")
        self.logfile = out / f"{name}.log"
        self.handle = open(self.logfile, "ab")
        args = ["--root", root, "--drive", script, "--out", out, "--width", size[0], "--height", size[1]]
        self.started = time.monotonic()
        self.process = subprocess.Popen([str(app.exe), *map(str, args)], env=app.env(env), stdout=self.handle,
                                        stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)

    def log(self) -> str:
        return self.logfile.read_text("utf-8", "replace")

    def wait_for(self, pattern: str, timeout: float) -> str:
        """Until a line of the log matches. Fails if the run ends first."""
        rx = re.compile(pattern)
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            for line in self.log().splitlines():
                if rx.search(line):
                    return line
            if self.process.poll() is not None:
                raise Failed(f"{self.name} ended (exit {self.process.returncode}) before {pattern!r}\n{self.log()[-2000:]}")
            time.sleep(0.05)
        raise Failed(f"{self.name}: no {pattern!r} within {timeout:.0f} s\n{self.log()[-2000:]}")

    def kill(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait()
        self.handle.close()

    def end(self, timeout: float = 300) -> int:
        try:
            code = self.process.wait(timeout)
        except subprocess.TimeoutExpired:
            self.kill()
            raise Failed(f"{self.name} ran past {timeout:.0f} s\n{self.log()[-2000:]}")
        self.handle.close()
        return code
