"""Drive steps that suites use over and over. A step is a dict, as in the header of
apps/desktop/qml/dev/Driver.qml, and runs the same through App.drive and Window.run."""

import json


def call(name: str, args: dict | None = None, as_: str | None = None) -> dict:
    """Any core Call, through the app's own door. The value is `{"reply": ...}` or
    `{"error": ...}`."""
    step = {"eval": f"Door.call({json.dumps(name)}, {json.dumps(args or {})})"}
    if as_:
        step["as"] = as_
    return step


def until(js: str, timeout: float = 30, **more) -> dict:
    """Waits until the JS is truthy, `timeout` in seconds."""
    return {"until": js, "timeout": int(timeout * 1000), **more}


def jobs_done(timeout: float = 180) -> dict:
    """Waits until the core has had no running job for a second and a half. One job often
    starts the next, so a single empty moment is not the end."""
    js = (
        "(function(){ var n = Door.call('ListJobs', {}).reply.jobs.length;"
        " if (n > 0) { vars.quiet = 0; return false }"
        " if (!vars.quiet) { vars.quiet = Date.now(); return false }"
        " return Date.now() - vars.quiet > 1500 })()"
    )
    return until(js, timeout)


def seen(words: str, timeout: float = 15) -> dict:
    """Waits until the words are on screen."""
    return until(f"driver.item.findWords({json.dumps(words)}).length > 0", timeout)
