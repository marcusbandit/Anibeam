"""The Android app updated over the released ones a person has, with their history in it.

The old app makes its own library from episodes in its folder, then invented history goes into
its database the way the old core writes it: where each episode stopped, what was watched, the
list kept on the phone, notes. The nightly goes over it, and every row has to be in its three
databases (#2026) after."""

import json
import pathlib
import sqlite3
import time

from kit import Blocked, Failed, check, expect
from kit import media
from kit.android import FILES, PKG, Phone, apk, words
from suites.android import dump, no_trouble, nightly, through_intro

W = words()
SHOWS = {"Sousou no Frieren": 3, "Mushishi": 2}
# What a person made, as against what the app fetched and can fetch again
THEIRS = {
    "sources", "series", "files", "views", "completed", "resume_points", "watch_log", "settings",
    "local_entries", "schedule_notes", "follows", "not_interested", "file_fixes", "file_origins",
    "endpoint_repos", "installed_endpoints", "profiles", "tracker_accounts", "tracker_entries",
}
NOW = int(time.time())


def tables(db: pathlib.Path) -> dict:
    """Every table's rows, as dicts."""
    con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    con.row_factory = sqlite3.Row
    out = {}
    for (name,) in con.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'").fetchall():
        out[name] = [dict(r) for r in con.execute(f'SELECT * FROM "{name}"')]
    con.close()
    return out


def checkpoint(folder: pathlib.Path):
    for db in folder.rglob("*.db"):
        con = sqlite3.connect(db)
        con.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        con.close()


def seed(db: pathlib.Path) -> dict:
    """Invented history for every show the old app found, in the columns that version has."""
    con = sqlite3.connect(db)
    cols = {t: [r[1] for r in con.execute(f'PRAGMA table_info("{t}")')]
            for (t,) in con.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    shows = [r[0] for r in con.execute("SELECT id FROM series ORDER BY id")]
    made = {}

    def put(table, row):
        if table not in cols:
            return
        row = {k: v for k, v in row.items() if k in cols[table]}
        con.execute(f'INSERT OR REPLACE INTO "{table}" ({", ".join(row)}) VALUES ({", ".join("?" * len(row))})',
                    list(row.values()))
        made[table] = made.get(table, 0) + 1

    for i, s in enumerate(shows):
        put("completed", {"profile_id": 1, "series_id": s, "episode_key": "1", "at": NOW - 86400 * (i + 2)})
        put("resume_points", {"profile_id": 1, "series_id": s, "episode_key": "2", "position": 7.5 + i,
                              "duration": 15.0, "at": NOW - 3600 * (i + 1)})
        put("views", {"profile_id": 1, "series_id": s, "episode_key": "2", "at": NOW - 3600 * (i + 1)})
        put("watch_log", {"profile_id": 1, "series_id": s, "episode_key": "1", "at": NOW - 86400 * (i + 2), "how": "played"})
        put("local_entries", {"series_id": s, "status": "CURRENT", "score": 8.5 - i, "updated_at": NOW - 600})
        put("schedule_notes", {"series_id": s, "season": 1, "first": 1, "last": 12, "at": None, "year": 2027,
                               "month": 4, "set_at": NOW - 500})
    put("settings", {"key": "bed.invented", "value": json.dumps({"by": "Alex Example", "at": NOW})})
    con.commit()
    con.close()
    return made


def lost(old: dict, new: dict) -> tuple:
    """Rows of the old database the new ones do not have, by table, compared on the columns
    both have. Returns (their data lost, cache lost, tables gone)."""
    theirs, cache, gone = [], [], []
    for table, rows in old.items():
        if not rows:
            continue
        home = next((d[table] for d in new.values() if table in d), None)
        if home is None:
            (gone if table in THEIRS else cache).append(f"{table} ({len(rows)} rows)")
            continue
        shared = [c for c in rows[0] if home and c in home[0]] if home else list(rows[0])
        have = {tuple(r.get(c) for c in shared) for r in home}
        missing = [r for r in rows if tuple(r.get(c) for c in shared) not in have]
        if missing:
            line = f"{table}: {len(missing)} of {len(rows)} rows, such as {json.dumps({c: missing[0].get(c) for c in shared}, default=str)[:400]}"
            (theirs if table in THEIRS else cache).append(line)
    return theirs, cache, gone


def episodes(bed):
    lib = bed.work / "Anime"
    for show, n in SHOWS.items():
        for e in range(1, n + 1):
            media.clip(lib / show / f"{show} - {e:02d}.mkv", cache=bed.clips)
    return lib


def wait_db(phone, bed, name, test, timeout, what):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        got = phone.pull_files(bed.work / "pull", "core/data")
        db = got / name
        if db.exists():
            try:
                checkpoint(got)
                rows = tables(db)
                if test(rows):
                    return got, rows
            except sqlite3.Error:
                pass
        time.sleep(4)
    if name == "anibeam.db":
        raise Blocked(f"the old app never got to {what} in {timeout} s")
    raise Failed(f"{what} did not happen in {timeout} s")


def update_from(bed, tag):
    phone = Phone.get(bed)
    old_apk = apk(bed.files / tag, "*.apk")
    bed.note(f"from {old_apk.name}")
    phone.uninstall()
    phone.install(old_apk)
    old_version = phone.version()
    phone.start()
    files = wait_db(phone, bed, "anibeam.db", lambda t: "series" in t, 120, "its database")[0]
    phone.shot(bed.out / "old-first.png")
    phone.stop()
    phone.push_files(episodes(bed), "")
    phone.start()
    count = sum(SHOWS.values())
    _, rows = wait_db(phone, bed, "anibeam.db", lambda t: len(t.get("files", [])) >= count, 180,
                      f"{count} episodes in its library")
    time.sleep(3)
    phone.stop()
    files = phone.pull_files(bed.work / "old", "core/data")
    checkpoint(files)
    made = seed(files / "anibeam.db")
    bed.note(f"invented: {made}")
    phone.sh(f"rm -f {FILES}/core/data/anibeam.db-wal {FILES}/core/data/anibeam.db-shm")
    phone.push_files(files / "anibeam.db", "core/data")
    phone.start()
    time.sleep(8)
    phone.shot(bed.out / "old-with-history.png")
    phone.stop()
    before_dir = phone.pull_files(bed.work / "before", "core/data")
    checkpoint(before_dir)
    before = tables(before_dir / "anibeam.db")
    kept_files = sorted(phone.sh(f"cd {FILES}/Anime && find . -type f -exec stat -c '%n %s' {{}} +").split("\n"))
    (bed.out / "before.json").write_text(json.dumps({k: len(v) for k, v in before.items()}, indent=1), encoding="utf-8")
    expect(len(before.get("files", [])) >= count, f"the old app kept {len(before.get('files', []))} files")

    phone.mark()
    phone.install(nightly(bed), replace=True)
    new_version = phone.version()
    bed.note(f"{old_version} -> {new_version}")
    phone.start()
    time.sleep(3)
    s = phone.settle()
    dump(bed, "new-first", s)
    phone.shot(bed.out / "new-first.png")
    through_intro(phone)
    after_dir, _ = wait_db(phone, bed, "library.db", lambda t: len(t.get("files", [])) >= count, 120,
                           "the library in library.db")
    phone.tap(W["nav-menu"])
    phone.tap(W["nav-library"])
    time.sleep(2)
    lib = phone.settle()
    dump(bed, "new-library", lib)
    phone.shot(bed.out / "new-library.png")
    phone.stop()
    after_dir = phone.pull_files(bed.work / "after", "core/data")
    checkpoint(after_dir)
    after = {db.name: tables(db) for db in after_dir.glob("*.db") if db.name != "anibeam.db"}
    bed.note(f"databases after: {sorted(p.name for p in after_dir.iterdir())}")
    (bed.out / "after.json").write_text(json.dumps({d: {k: len(v) for k, v in t.items()} for d, t in after.items()}, indent=1),
                                       encoding="utf-8")
    for name in ("library.db", "stats.db", "settings.db"):
        expect(name in after, f"no {name} after the update: {sorted(after)}")
    theirs, cache, gone = lost(before, after)
    for line in cache:
        bed.note(f"cache not carried: {line}")
    now_files = sorted(phone.sh(f"cd {FILES}/Anime && find . -type f -exec stat -c '%n %s' {{}} +").split("\n"))
    expect(now_files == kept_files, f"the episodes on the phone changed: {kept_files} -> {now_files}")
    expect(not gone and not theirs, "lost in the update:\n" + "\n".join(gone + theirs))
    for show in SHOWS:
        expect(lib.has(show, exact=False), f"{show} is not on the Library page after the update: {lib.labels()[:30]}")
    no_trouble(phone, bed)


@check("android.update.251", on="android", parts=["update.android"], timeout=1500)
def from_251(bed):
    """The nightly installs over 2.5.1 and keeps every show, episode, resume point, watched mark and list entry"""
    update_from(bed, "android-v2.5.1")


@check("android.update.211", on="android", parts=["update.android"], timeout=1500)
def from_211(bed):
    """The nightly installs over 2.1.1 and keeps every show, episode, resume point, watched mark and list entry"""
    update_from(bed, "android-v2.1.1")
