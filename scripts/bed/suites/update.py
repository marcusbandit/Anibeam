"""Data from every released version opened in this build: filled through the old version's own
calls, read back from it and from its file, then read again through this build and row by row
from the three files it makes (#2026)."""

import json
import shutil

from kit import Blocked, check, expect
from kit import fill, old

WINDOWS_AND_MAC = ("v2.6.0", "v2.5.1", "v2.4.0", "v2.3.1")


def releases(bed):
    return bed.work.parent / "releases"


def filled(bed, tag, root, name="old"):
    """`tag` started on `root`, filled, closed, and started again to read it all back."""
    old.newer(bed)
    app = old.app(tag, bed.platform, releases(bed))
    said = app.version() if tag != "v2.0.0" else tag
    bed.note(f"{tag} says {said.strip()[:80]}")
    lib = fill.library(bed.work / "library", bed.clips)
    ran = app.drive(fill.fill(tag, lib), out=bed.out, root=root, name=f"{name}-fill", timeout=1200)
    no, account = fill.refused(ran.values)
    expect(not no, f"{tag} refused writes the fill makes, so the check is wrong for it:\n" + "\n".join(no))
    if account:
        bed.note(f"{tag} keeps these only on a tracker, and none is signed in: {', '.join(account)}")
    back = app.drive(fill.read(tag, name), out=bed.out, root=root, name=f"{name}-read", timeout=600)
    before = fill.the_read(back.values)
    (bed.out / f"{name}-read.json").write_text(json.dumps(before, indent=1, ensure_ascii=False), encoding="utf-8")
    return app, before


def opened(bed, root, name="new"):
    ran = bed.drive(fill.read("", name), root=root, name=f"{name}-read", timeout=600)
    after = fill.the_read(ran.values)
    (bed.out / f"{name}-read.json").write_text(json.dumps(after, indent=1, ensure_ascii=False), encoding="utf-8")
    expect(not ran.warnings, "errors in the new build's log:\n" + "\n".join(ran.warnings[:10]))
    return after


def same(bed, before, after, snap, data):
    """Fails with every difference between what the old version had and what this build has."""
    found, unread = fill.compare_reads(before, after)
    if unread:
        bed.note(f"the old version has no {', '.join(unread)}")
    rows, counts = fill.compare_rows(snap, data)
    kept = sum(k for _, k in counts.values())
    total = sum(n for n, _ in counts.values())
    bed.note(f"{kept} of {total} rows in {len(counts)} tables found as they were")
    shows = len(before["ListSeries"]["reply"]["series"])
    bed.note(f"{shows} shows, {len(after['ListSeries']['reply']['series'])} after")
    ours, theirs = fill.verdict(bed.out, found, rows)
    if ours:
        # The files themselves, to look into what differs
        keep = bed.out / "db"
        keep.mkdir(exist_ok=True)
        shutil.copyfile(snap, keep / "old-anibeam.db")
        for f in data.glob("*.db*"):
            shutil.copyfile(f, keep / f.name)
    if theirs:
        bed.note(f"{len(theirs)} differences in what providers gave, in provided.txt")
    expect(not ours, f"{len(ours)} differences in the person's data:\n" + "\n".join(ours[:40]))


def data_check(tag):
    places = ("linux",) + (("windows", "macos") if tag in WINDOWS_AND_MAC else ())
    if tag == "v2.2.0":
        places = ("linux", "macos")

    def run(bed):
        root = bed.root()
        data = root / "data"
        app, before = filled(bed, tag, root)
        expect((data / "anibeam.db").exists(), f"{tag} left no anibeam.db in {data}")
        expect(not (data / "library.db").exists(), f"{tag} already made a library.db")
        snap = fill.snapshot(data, bed.work / "snap")
        print_before = fill.digest(data)
        after = opened(bed, root)
        expect((data / "library.db").exists(), "the new build made no library.db")
        expect(fill.digest(data) == print_before, "the new build changed anibeam.db, which it must only read")
        same(bed, before, after, snap, data)

    run.__doc__ = f"Everything filled in through {tag} is in this build as it was, read by read and row by row"
    check(f"update.data.{tag.lstrip('v')}", on=places, parts=["update.data"], timeout=2400)(run)


for _tag in old.STABLES:
    data_check(_tag)
