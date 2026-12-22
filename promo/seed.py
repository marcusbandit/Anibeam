#!/usr/bin/env python3
"""Fill an Anibeam sandbox root with the demo library: files on disk, records, art and history.

usage: seed.py <root>      the root must have been opened by the app once, so its tables exist

Everything a provider would answer is written straight into the root's own database, with ids no
provider has. The capture then runs with no network at all, so nothing real can get in.
"""
import datetime, hashlib, json, os, pathlib, sqlite3, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

from library import SHOWS, episode_name, file_name

here = pathlib.Path(__file__).resolve().parent
posters = here.parent / "site/img/posters"
art = here / "build/art"
thumbs = here / "build/thumbs"
root = pathlib.Path(sys.argv[1]).resolve()
library = root / "Anime"
images = root / "cache/images"
FILM = art / "sintel.mkv"
FILM_AT = [33, 298, 216, 322, 136, 580, 690]  # one still per Sintel "episode", in seconds
DAY, NOW = 86400, int(time.time())


def magick(src, dest, *args):
    if not dest.exists():
        dest.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["magick", str(src), *args, "-quality", "90", str(dest)], check=True)
    return dest


def wide(key):
    """A 16:9 backdrop: the uncropped work where we have it."""
    src = art / f"{key}.jpg"
    if key == "sintel-s1":
        return film_frame(340, "backdrop")
    return magick(src, thumbs / f"{key}-wide.jpg", "-resize", "2560x2560>") if src.exists() else None


def film_frame(at, name):
    dest = thumbs / f"sintel-{name}.jpg"
    if not dest.exists():
        dest.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["ffmpeg", "-v", "error", "-ss", str(at), "-i", str(FILM), "-frames:v", "1",
                        "-q:v", "2", str(dest)], check=True)
    return dest


def still(key, n):
    """An episode still: another part of the same work, so a row of them does not repeat."""
    if key == "sintel-s1":
        return film_frame(FILM_AT[n - 1], f"ep{n}")
    src = art / f"{key}.jpg"
    if not src.exists():
        return None
    w, h = map(int, subprocess.check_output(["identify", "-format", "%w %h", str(src)]).split())
    zoom = [1.0, .62, .5, .72, .55, .8][n % 6]
    cw = min(w, h * 16 / 9) * zoom
    ch = cw * 9 / 16
    x = (w - cw) * [.5, .1, .9, .35, .7, .2, .8][n % 7]
    y = (h - ch) * [.35, .5, .2, .45, .3][n % 5]
    return magick(src, thumbs / f"{key}-ep{n}.jpg", "-crop", f"{cw:.0f}x{ch:.0f}+{x:.0f}+{y:.0f}",
                  "+repage", "-resize", "960x540!")


def stills(s):
    """The episodes of a show that get a picture: a page the film opens, and what Continue shows."""
    if s["status"] == "M":
        return []
    if s["key"] in ("sintel-s1", "winter-fairies"):
        return range(1, s["disk"] + 1)
    return [n for n in (s["watched"], s["watched"] + 1) if 1 <= n <= s["disk"]]


def main():
    with ThreadPoolExecutor(4) as pool:     # the slow part, once: every picture cut to size
        jobs = [pool.submit(wide, s["key"]) for s in SHOWS]
        jobs += [pool.submit(still, s["key"], n) for s in SHOWS for n in stills(s)]
        for j in jobs:
            j.result()
    db = sqlite3.connect(root / "data/anibeam.db")
    db.execute("PRAGMA foreign_keys = OFF")

    def put(table, **row):
        db.execute(f"INSERT OR REPLACE INTO {table} ({','.join(row)}) VALUES ({','.join('?' * len(row))})",
                   list(row.values()))

    def image(path, name):
        """Hand a picture to the image cache under a url nobody serves."""
        if path is None:
            return None
        url = f"https://demo.invalid/{name}{path.suffix}"
        digest = hashlib.sha256(url.encode()).hexdigest()
        rel = f"{digest[:2]}/{digest}{path.suffix}"
        dest = images / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(path.read_bytes())
        put("images", url=url, path=rel, bytes=dest.stat().st_size, fetched_at=NOW, used_at=NOW)
        return url

    put("sources", id=1, path=str(library), available=1, added_at=NOW - 90 * DAY, scanned_at=NOW)
    put("tracker_accounts", tracker="anilist", user_id=1, username="demo", connected_at=NOW - 60 * DAY,
        synced_at=NOW - 300, progress_fetched_at=NOW + DAY, secret_store="file")
    today = datetime.datetime.now().replace(hour=0, minute=0, second=0, microsecond=0)

    for i, s in enumerate(SHOWS, 1):
        key, mid, film = s["key"], 990_000_000 + i, s["status"] == "M"
        airing = isinstance(s["status"], int)
        cover = image(posters / f"{key}.webp", f"{key}-cover")
        banner = image(wide(key), f"{key}-banner")
        put("anilist_media", id=mid, media_type="ANIME", title_romaji=s["title"], title_english=s["title"],
            format="MOVIE" if film else "TV", status="RELEASING" if airing else "FINISHED",
            season=s["season"], year=s["year"], start_date=f"{s['year']}-10-04", episodes=s["total"],
            duration=96 if film else 24, description=s["synopsis"], average_score=s["score"],
            genres=json.dumps(s["genres"]), studios="[]", tags="[]", characters="[]", cover_url=cover,
            banner_url=banner, fetched_at=NOW, airing_refreshed_at=NOW, relations_fetched_at=NOW)
        put("anizip_shows", anilist_id=mid, found=1, fetched_at=NOW)
        # The next episode lands at 17:30 local on its day; everything before it, weekly
        nxt = int((today + datetime.timedelta(days=s["status"], hours=23 if s["status"] == 0 else 17,
                                              minutes=30)).timestamp()) if airing else 0
        for n in range(1, s["total"] + 1):
            at = nxt + (n - s["disk"] - 1) * 7 * DAY if airing else NOW - (400 - n * 7) * DAY
            put("anilist_episodes", anilist_id=mid, number=n, title=episode_name(key, n), aired_at=at)
            if not film and n <= s["disk"]:
                shot = still(key, n) if n in stills(s) else None
                put("anizip_episodes", anilist_id=mid, key=str(n), number=n, season=1, episode=n,
                    title=episode_name(key, n), still_url=image(shot, f"{key}-ep{n}"), runtime=24, aired_at=at)

        # A film is one loose file in a folder called Movies, which is how the scan tells it is one
        folder = library / ("Movies" if film else s["title"].replace("'", ""))
        names = [folder / file_name(s, n) for n in range(1, s["disk"] + 1)]
        added = NOW - (i + 3) * DAY
        for n, path in enumerate(names, 1):
            path.parent.mkdir(parents=True, exist_ok=True)
            if key == "sintel-s1":
                path.unlink(missing_ok=True)
                os.link(FILM, path)
            else:
                with open(path, "wb") as f:
                    f.truncate(420_000_000 + (n * 7919 + i * 104729) % 90 * 1_000_000)
                os.utime(path, (added, added))
        put("series", id=i, source_id=1, kind="movie" if film else "show",
            path=str(names[0] if film else folder), folder_name=s["title"], added_at=added,
            provider="anilist", anilist_id=mid, confirmed=1, matched_at=NOW)
        if s["watched"]:
            done = s["watched"] >= s["total"]
            put("tracker_entries", tracker="anilist", media_id=mid, status="completed" if done else "watching",
                progress=s["watched"], score=None, updated_at=NOW - i * 3600, fetched_at=NOW)
            put("views", series_id=i, episode_key=str(s["watched"]), at=NOW - i * 5400)
            for n in range(1, s["watched"] + 1):
                at = NOW - i * 5400 - (s["watched"] - n) * DAY
                put("completed", series_id=i, episode_key=str(n), at=at)
                put("watch_log", series_id=i, episode_key=str(n), at=at, how="played")
        if 0 < s["watched"] < s["disk"] and i <= 12:
            put("resume_points", series_id=i, episode_key=str(s["watched"] + 1), duration=1440 if key != "sintel-s1" else 888,
                position=(.38 + i * 7 % 5 * .11) * 1440 if key != "sintel-s1" else 317, at=NOW - i * 5400)

    db.commit()
    print(f"{len(SHOWS)} shows in {root}")


if __name__ == "__main__":
    main()
