"""Drive steps that suites use over and over. A step is a dict, as in the header of
apps/desktop/qml/dev/Driver.qml, and runs the same through App.drive and Window.run."""

import itertools
import json

_turn = itertools.count(1)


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
    quiet = f"vars.quiet{next(_turn)}"  # its own clock: vars outlive a step
    js = (
        "(function(){ var n = Door.call('ListJobs', {}).reply.jobs.length;"
        f" if (n > 0) {{ {quiet} = 0; return false }}"
        f" if (!{quiet}) {{ {quiet} = Date.now(); return false }}"
        f" return Date.now() - {quiet} > 1500 }})()"
    )
    return until(js, timeout)


def series(words: str, as_: str = "series") -> dict:
    """Puts the id of the first show in the library whose title holds the words in vars, for a
    page step after it: `{"eval": "frame.item.go('series', {id: vars.series})"}`."""
    args = {"tab": "All", "query": words, "sort": "Alpha", "direction": "Asc", "reveal_hidden": False}
    return {"eval": f"Door.call('ListSeries', {json.dumps(args)}).reply.series[0].id", "as": as_}


def seen(words: str, timeout: float = 15) -> dict:
    """Waits until the words are on screen."""
    return until(f"driver.item.findWords({json.dumps(words)}).length > 0", timeout)
