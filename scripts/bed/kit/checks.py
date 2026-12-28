"""One check: a function that uses Anibeam and raises when something is wrong."""

import dataclasses
from typing import Callable

DESKTOPS = ("linux", "windows", "macos")


class Failed(Exception):
    """Anibeam did something wrong."""


class Blocked(Exception):
    """The check could not run here, and that says nothing about Anibeam: a provider that is
    down, a runner without what the check needs. It never counts as a pass."""


@dataclasses.dataclass
class Check:
    id: str
    title: str
    suite: str
    on: tuple
    parts: tuple
    run: Callable
    timeout: int


CHECKS: list[Check] = []


def check(id: str, *, on=DESKTOPS, parts=(), timeout: int = 900):
    """Registers a check. The function's docstring is its title, in one plain sentence that
    says what works when it passes. `parts` names the lines of parts.toml it covers."""

    def register(run):
        if any(c.id == id for c in CHECKS):
            raise ValueError(f"two checks are called {id}")
        title = " ".join((run.__doc__ or "").split())
        if not title:
            raise ValueError(f"{id} has no docstring to use as its title")
        where = (on,) if isinstance(on, str) else tuple(on)
        CHECKS.append(Check(id, title, run.__module__.split(".")[-1], where, tuple(parts), run, timeout))
        return run

    return register


def expect(ok, message: str):
    """Fails the check with `message` unless `ok`."""
    if not ok:
        raise Failed(message)
