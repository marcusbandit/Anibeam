"""Every page of the desktop app, empty and with a library."""

import json

from kit import call, check, expect, jobs_done, series, until
from kit.media import SHOWS

PAGES = ["home", "library", "airing", "feed", "watching", "stats", "metadata", "downloads", "recommended", "settings", "cast"]


def shots(prefix, pages=PAGES):
    return [{"pages": [{"page": p, "shot": f"{prefix}-{p}", "timeout": 30000} for p in pages]}]


def seed(folder):
    """Adds the folder, matches it, and waits until the core is quiet."""
    return [
        call("AddSource", {"path": str(folder)}, "added"),
        {"eval": "vars.added.error === undefined || vars.added.error === null", "expect": True},
        jobs_done(),
        call("AutoMatch"),
        jobs_done(300),
    ]


@check("pages.version", parts=["install.start"], timeout=180)
def version(bed):
    """The installed app says its version, and it is the one the release names"""
    said = bed.app.version()
    bed.note(said)
    if bed.build.startswith("v"):
        expect(bed.build[1:] in said, f"the release is {bed.build} and the app says {said!r}")


@check("pages.empty", parts=["pages.open"])
def empty(bed):
    """Every page opens on a fresh install with nothing in it"""
    ran = bed.drive(shots("empty"), root=bed.root(), name="empty")
    expect(len(ran.shots) == len(PAGES), f"{len(ran.shots)} pictures of {len(PAGES)}")
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


@check("pages.library", parts=["pages.open", "library.scan", "library.match"], timeout=1500)
def with_library(bed):
    """A folder of shows is scanned and matched, and every page draws with them"""
    root = bed.root()
    bed.drive(seed(bed.library()), root=root, name="seed", timeout=600)
    ran = bed.drive(
        [
            call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc", "reveal_hidden": False}),
            *shots("full"),
            series("frieren"),
            {"eval": "frame.item.go('series', {id: vars.series}); true"},
            until("driver.item.pageReady('series')"),
            {"wait": 1500},
            {"shot": "full-series"},
        ],
        root=root, name="full", timeout=600,
    )
    shows = ran.values[0]["reply"]["series"]
    (bed.out / "library.json").write_text(json.dumps(shows, indent=1, ensure_ascii=False), encoding="utf-8")
    expect(len(shows) == len(SHOWS), f"{len(shows)} shows of {len(SHOWS)} folders")
    for line in ran.small:
        bed.note(line)
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
    unmatched = [s["title"] for s in shows if not s.get("match_info") or not s.get("poster")]
    bed.note(f"{len(shows) - len(unmatched)} of {len(shows)} matched with a poster")
    expect(not unmatched, f"never matched: {unmatched}")
