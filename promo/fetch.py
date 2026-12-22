#!/usr/bin/env python3
"""Fetch the full-size originals of the website's posters, and the open film the player shows.

The site ships 640 x 960 crops. The app draws wide backdrops and stills too, so this goes to the
source page each credits.json entry names and takes the uncropped work, under the same licence.
Everything lands in build/art/, which git ignores.
"""
import json, pathlib, re, shutil, subprocess, urllib.request, zipfile

here = pathlib.Path(__file__).resolve().parent
site = here.parent / "site/img"
out = here / "build/art"
AGENT = {"User-Agent": "promo-video-fetch/1.0"}

FILM = "https://download.blender.org/durian/movies/Sintel.2010.1080p.mkv.zip"


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=120) as r:
        return r.read()


def original(url):
    """The uncropped image behind a Pepper&Carrot source page."""
    name = re.search(r"artworks__(.+)\.html", url)[1]
    return f"https://www.peppercarrot.com/0_sources/0ther/artworks/hi-res/{name}.jpg"


def main():
    out.mkdir(parents=True, exist_ok=True)
    film = out / "sintel.mkv"
    if not film.exists():
        print("film", flush=True)
        zipped = out / "sintel.zip"
        subprocess.run(["curl", "-fsSL", "-C", "-", "-o", str(zipped), FILM], check=True)
        with zipfile.ZipFile(zipped) as z:
            name = next(n for n in z.namelist() if n.endswith(".mkv"))
            with z.open(name) as src, open(film, "wb") as dst:
                shutil.copyfileobj(src, dst)
        zipped.unlink()
    credits = json.loads((site / "posters/credits.json").read_text())["artists"]
    for key, c in credits.items():
        # The Sintel, Spring and Morevna pieces only ever show as the site's own crops
        if "peppercarrot.com" not in c["url"] or (out / f"{key}.jpg").exists():
            continue
        raw = out / f"{key}.src"
        raw.write_bytes(get(original(c["url"])))
        subprocess.run(["magick", f"{raw}[0]", "-auto-orient", "-background", "white", "-flatten",
                        "-resize", "3200x3200>", "-quality", "92", str(out / f"{key}.jpg")], check=True)
        raw.unlink()
        print("art ", key, flush=True)


if __name__ == "__main__":
    main()
