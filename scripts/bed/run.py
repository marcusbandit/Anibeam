#!/usr/bin/env python3
"""Runs the testbed's suites on this machine, against one installed Anibeam.

    run.py --app /usr/bin/anibeam --suite library --out out     one suite
    run.py --list                                               every check there is
    run.py --matrix "library player" --on "linux windows"       the workflow's jobs, as JSON
    run.py --merge <dir of outs>                                one report from many jobs

It needs Python 3.11 and nothing else. Suites run on a machine that is thrown away after: some
of them empty Anibeam's own folders, write to the hosts file or install and remove the app. So
--suite refuses anywhere but a GitHub runner, unless ANIBEAM_TESTBED_THROWAWAY=1 says that
nothing on this machine matters. An out folder holds report.json and one folder a check, with its pictures, logs and
the scripts it ran.
"""

import argparse
import importlib
import json
import os
import pathlib
import platform
import shutil
import sys
import tempfile
import threading
import time
import traceback

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from kit import CHECKS, App, Blocked, Failed  # noqa: E402
from kit import media  # noqa: E402

RUNNERS = {
    "linux": "ubuntu-24.04",
    "windows": "windows-2025",
    "macos": "macos-15",
    "android": "ubuntu-24.04",
    "iphone": "macos-26",
}
# Suites whose Linux checks need anibeam-cli or anibeam-relay, which take minutes to build
TOOLS = {"rooms", "roomsmore", "host", "cli"}


def load():
    for file in sorted((HERE / "suites").glob("*.py")):
        if file.stem != "__init__":
            importlib.import_module(f"suites.{file.stem}")
    return CHECKS


def here() -> str:
    return {"Linux": "linux", "Windows": "windows", "Darwin": "macos"}[platform.system()]


class Bed:
    """What a check is handed: the app, a folder of its own, and places to put things."""

    def __init__(self, app, on, out, work, args):
        self.app, self.platform, self.out, self.work = app, on, out, work
        self.build, self.files, self.tools = args.build, args.files, args.tools
        self.repo = HERE.parent.parent
        self.notes = []

    def note(self, text):
        """A line for the report: what was measured, how many, how fast."""
        self.notes.append(str(text))

    def root(self, name="root") -> pathlib.Path:
        """A fresh sandbox folder for --root, or the same one again by the same name."""
        folder = self.work / name
        folder.mkdir(parents=True, exist_ok=True)
        return folder

    def library(self, name="library", shows=None) -> pathlib.Path:
        folder = self.work / name
        return media.library(folder, cache=self.clips, shows=shows)

    @property
    def clips(self) -> pathlib.Path:
        return self.work.parent / "clips"

    def clip(self, target, **more) -> pathlib.Path:
        return media.clip(pathlib.Path(target), cache=self.clips, **more)

    def drive(self, steps, **more):
        return self.app.drive(steps, out=self.out, **more)

    def window(self, **more):
        return self.app.window(out=self.out, **more)


def run_one(check, bed):
    """The check in a thread, so one that hangs ends as a failure and not as a lost job."""
    end = {}

    def body():
        try:
            check.run(bed)
            end.update(status="pass")
        except Blocked as e:
            end.update(status="blocked", why=str(e))
        except Failed as e:
            end.update(status="fail", why=str(e))
        except Exception:
            end.update(status="fail", why="the check itself broke:\n" + traceback.format_exc()[-3000:])

    started = time.monotonic()
    thread = threading.Thread(target=body, daemon=True)
    thread.start()
    thread.join(check.timeout)
    if thread.is_alive():
        end = {"status": "fail", "why": f"still running after {check.timeout} s", "hung": True}
    return {**end, "seconds": round(time.monotonic() - started, 1)}


def thrown_away() -> bool:
    return "true" == os.environ.get("GITHUB_ACTIONS") or os.environ.get("ANIBEAM_TESTBED_THROWAWAY") == "1"


def run(args):
    if not thrown_away():
        sys.exit("the suites empty Anibeam's own folders on the machine they run on. Use scripts/testbed run, which "
                 "runs them on GitHub's, or set ANIBEAM_TESTBED_THROWAWAY=1 in a machine nobody needs")
    on = args.platform or here()
    wanted = set(args.suite.replace(",", " ").split())
    only = set((args.only or "").replace(",", " ").split())
    checks = [c for c in load() if on in c.on and (c.suite in wanted or c.id in wanted) and (not only or c.id in only)]
    if not checks:
        sys.exit(f"no check of {args.suite} runs on {on}")
    out = pathlib.Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    # Short: a socket's path takes 104 characters on a Mac, and the control socket is under --root
    work = pathlib.Path(tempfile.mkdtemp(prefix="tb-", dir=None if on == "windows" else "/tmp")).resolve()
    app = App(args.app, on) if args.app else None
    results = []
    hung = ""
    for c in checks:
        print(f"::group::{c.id}  {c.title}" if os.environ.get("CI") else f"== {c.id}  {c.title}", flush=True)
        folder = out / c.id
        folder.mkdir(parents=True, exist_ok=True)
        mine = work / str(len(results))
        mine.mkdir()
        bed = Bed(app, on, folder, mine, args)
        # A check that hangs keeps its windows, servers and hosts lines, and the next ones would
        # meet them. The machine is spent then.
        if hung:
            end = {"status": "blocked", "why": f"not run: {hung} never ended", "seconds": 0}
        else:
            end = run_one(c, bed)
        if end.pop("hung", False):
            hung = c.id
        shutil.rmtree(mine, ignore_errors=True)
        results.append({
            "id": c.id, "title": c.title, "suite": c.suite, "on": args.name or on, "parts": c.parts, **end,
            "notes": bed.notes,
            "shots": sorted(str(p.relative_to(out).as_posix()) for p in folder.rglob("*.png")),
        })
        if os.environ.get("CI"):
            print("::endgroup::")
        mark = {"pass": "ok     ", "fail": "FAILED ", "blocked": "blocked"}[end["status"]]
        print(f"{mark} {c.id} ({end['seconds']} s)" + (f"\n{end['why']}" if end.get("why") else ""), flush=True)
        (out / "report.json").write_text(json.dumps({"build": args.build, "on": args.name or on, "checks": results},
                                                    ensure_ascii=False, indent=1), encoding="utf-8")
    shutil.rmtree(work, ignore_errors=True)
    failed = sum(r["status"] == "fail" for r in results)
    # A thread left hanging must not hold the job
    sys.stdout.flush()
    os._exit(1 if failed else 0)


def matrix(args):
    """One job for each suite on each platform it has a check for."""
    suites = set(args.matrix.replace(",", " ").split())
    places = set((args.on or "").replace(",", " ").split()) or set(RUNNERS)
    known = {c.suite for c in load()} | {c.id for c in CHECKS}
    unknown = suites - known - {"all"}
    if unknown:
        sys.exit(f"no suite or check called {', '.join(sorted(unknown))}. There are: {', '.join(sorted({c.suite for c in CHECKS}))}")
    jobs = {}
    for c in CHECKS:
        if ("all" in suites and c.suite != "drive") or c.suite in suites or c.id in suites:
            for on in c.on:
                if on in places:
                    jobs.setdefault((on, c.suite), []).append(c.id)
    rows = [{"on": on, "suite": s, "runner": RUNNERS[on], "only": "" if {"all", s} & suites else " ".join(ids),
             "tools": on == "linux" and s in TOOLS}
            for (on, s), ids in sorted(jobs.items())]
    if not rows:
        sys.exit("nothing to run there")
    print(json.dumps({"include": rows}))


def merge(args):
    from kit.report import merged

    sys.exit(merged(pathlib.Path(args.merge), HERE / "parts.toml", whole=args.whole, checks=load()))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--app", help="the installed anibeam to test")
    p.add_argument("--suite", help="a suite, or checks by id")
    p.add_argument("--only", help="of that suite, only these checks")
    p.add_argument("--out", default="testbed-out")
    p.add_argument("--build", default="", help="the release tag, for the report and the update checks")
    p.add_argument("--files", type=lambda s: pathlib.Path(s).resolve(), help="the folder with the release's files")
    p.add_argument("--tools", type=lambda s: pathlib.Path(s).resolve(), help="the folder with anibeam-cli and anibeam-relay")
    p.add_argument("--platform", choices=sorted(RUNNERS))
    p.add_argument("--name", help="what the report calls this machine, such as fedora")
    p.add_argument("--matrix", metavar="SUITES")
    p.add_argument("--on", metavar="PLATFORMS")
    p.add_argument("--merge", metavar="DIR")
    p.add_argument("--whole", action="store_true", help="every part has to be covered (a run of all)")
    p.add_argument("--list", action="store_true")
    args = p.parse_args()
    if args.list:
        for c in sorted(load(), key=lambda c: (c.suite, c.id)):
            print(f"{c.suite:12} {c.id:34} {','.join(c.on):24} {c.title}")
    elif args.matrix:
        matrix(args)
    elif args.merge:
        merge(args)
    elif args.suite:
        run(args)
    else:
        p.error("name a suite, or --list")


if __name__ == "__main__":
    main()
