"""One drive run that stops at marks so the check can change the world around the open window:
pull a drive, copy a file, rename a folder. Works on every desktop, Windows included, since it
needs no `anibeam ctl`.

    steps = [..., *hook("pull"), until(...), ...]
    ran = live.drive(bed, steps, root=root, name="away", hooks={"pull": unplug})

At `hook("pull")` the window waits until `unplug()` has returned. A hook that raises ends the
run and the check with its error. `keep("name", js)` saves a value under a name: `ran.kept`.
"""

import json
import pathlib
import queue
import re
import subprocess
import threading
import time

from .app import Drive
from .checks import Blocked, Failed

MARK = re.compile(r'"log":"HOOK ([A-Za-z0-9_.-]+)"')


def hook(name: str, timeout: float = 300) -> list:
    """The steps that hand over to the check's hook `name` and wait until it is done."""
    return [{"log": f"HOOK {name}"},
            {"until": f"vars.hookDone({json.dumps(name)})", "timeout": int(timeout * 1000)}]


def keep(name: str, js: str) -> dict:
    """An eval whose value is kept under `name` in the run's `kept`."""
    return {"eval": f"({{keep: {json.dumps(name)}, v: ({js})}})"}


def _prelude(flags: pathlib.Path) -> dict:
    # A hook's flag file is read with XMLHttpRequest, which QML allows on file: URLs only with
    # QML_XHR_ALLOW_FILE_READ. Asynchronous, so each poll asks once and a later poll sees it.
    url = flags.resolve().as_uri() + "/"
    js = (
        f"vars.hookUrl = {json.dumps(url)}; vars.hookSeen = {{}}; vars.hookBusy = {{}};"
        "vars.hookDone = function(n) {"
        " if (vars.hookSeen[n]) return true;"
        " if (vars.hookBusy[n]) return false;"
        " vars.hookBusy[n] = true;"
        " var x = new XMLHttpRequest();"
        " x.onreadystatechange = function() { if (x.readyState === 4) { vars.hookBusy[n] = false;"
        "  if (String(x.responseText).indexOf('ok') === 0) vars.hookSeen[n] = true } };"
        " x.open('GET', vars.hookUrl + n + '?' + Date.now()); x.send(); return false };"
        "true"
    )
    return {"eval": js}


class Ran(Drive):
    @property
    def kept(self) -> dict:
        return {v["keep"]: v.get("v") for v in self.values if isinstance(v, dict) and "keep" in v}


def drive(bed, steps, *, root, name="live", hooks=None, timeout: float = 900, env=None,
          size=(1600, 1000), check=True) -> Ran:
    hooks = dict(hooks or {})
    out = bed.out
    out.mkdir(parents=True, exist_ok=True)
    flags = bed.work / f"flags-{name}"
    flags.mkdir(parents=True, exist_ok=True)
    script = out / f"{name}.json"
    script.write_text(json.dumps([_prelude(flags), *steps], ensure_ascii=False, indent=1), encoding="utf-8")
    args = [str(bed.app.exe), "--root", str(root), "--drive", str(script), "--out", str(out),
            "--width", str(size[0]), "--height", str(size[1])]
    started = time.monotonic()
    proc = subprocess.Popen(
        args, env=bed.app.env({"QML_XHR_ALLOW_FILE_READ": "1", **(env or {})}),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
        text=True, encoding="utf-8", errors="replace",
    )
    lines, asked = [], queue.Queue()

    def read():
        for line in proc.stdout:
            lines.append(line)
            m = MARK.search(line)
            if m and "DRIVE STEP" in line:
                asked.put(m.group(1))
        asked.put(None)

    reader = threading.Thread(target=read, daemon=True)
    reader.start()
    error = None
    end = started + timeout
    while True:
        try:
            got = asked.get(timeout=max(0.1, min(5, end - time.monotonic())))
        except queue.Empty:
            if time.monotonic() > end:
                proc.kill()
                error = Failed(f"{name}: still running after {timeout:.0f} s")
                break
            continue
        if got is None:
            break
        fn = hooks.get(got)
        if fn is None:
            proc.kill()
            error = Failed(f"{name}: the script reached hook {got!r}, which the check has not got")
            break
        try:
            fn()
            (flags / got).write_text("ok", encoding="utf-8")
        except (Failed, Blocked) as e:
            proc.kill()
            error = e
            break
        except Exception as e:  # the hook itself broke
            proc.kill()
            error = Failed(f"{name}: hook {got} broke: {type(e).__name__}: {e}")
            break
    try:
        proc.wait(60)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    reader.join(10)
    log = "".join(lines)
    (out / f"{name}.log").write_text(log, encoding="utf-8")
    result = Ran(proc.returncode, log, time.monotonic() - started, out)
    if error is not None:
        raise type(error)(f"{error}\n--- log tail ---\n{log[-1500:]}")
    if check and not result.ok:
        raise Failed(f"{name}: {result.failure or f'exit code {proc.returncode}'}\n{log[-2000:]}")
    return result
