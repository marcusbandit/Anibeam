"""Invented libraries: generated clips in folders, no real show's video anywhere. Folder names
are real titles only where a check matches against a provider."""

import functools
import pathlib
import shutil
import subprocess

from .checks import Blocked

# Enough for a page of every kind: a long show, a film, a sequel, a special.
SHOWS = {
    "Sousou no Frieren": 3,
    "Mushishi": 2,
    "Cowboy Bebop": 3,
    "Dungeon Meshi": 2,
}


def ffmpeg(*args, timeout=300):
    if not shutil.which("ffmpeg"):
        raise Blocked("this runner has no ffmpeg to make a clip with")
    done = subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", *map(str, args)],
                          capture_output=True, text=True, timeout=timeout)
    if done.returncode:
        raise Blocked(f"ffmpeg could not make a clip: {done.stderr[-800:]}")


@functools.lru_cache(maxsize=None)
def _clip(folder: str, seconds: int, size: str, pattern: str, tone: int) -> pathlib.Path:
    file = pathlib.Path(folder) / f"clip-{seconds}-{size}-{pattern}-{tone}.mkv"
    file.parent.mkdir(parents=True, exist_ok=True)
    ffmpeg("-f", "lavfi", "-i", f"{pattern}=size={size}:rate=24", "-f", "lavfi", "-i",
           f"sine=frequency={tone}", "-t", seconds, "-c:v", "libx264", "-preset", "ultrafast",
           "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", file)
    return file


def clip(target: pathlib.Path, *, cache: pathlib.Path, seconds=15, size="640x360", pattern="testsrc2", tone=330):
    """A playable clip at `target`. The same clip is made once and copied after that."""
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(_clip(str(cache), seconds, size, pattern, tone), target)
    return target


def rich_clip(target: pathlib.Path, *, seconds=60, size="640x360"):
    """A clip with what the player's menus need: two audio tracks (Japanese and English), two
    subtitle tracks and three chapters, an Opening among them."""
    target.parent.mkdir(parents=True, exist_ok=True)
    work = target.parent / f".{target.stem}"
    work.mkdir(exist_ok=True)
    for lang, words in (("eng", "The lamp is lit"), ("dan", "Lampen er tændt")):
        lines = "".join(
            f"{i + 1}\n00:00:{i * 5:02d},000 --> 00:00:{i * 5 + 4:02d},000\n{words} {i + 1}\n\n"
            for i in range(min(seconds, 60) // 5)
        )
        (work / f"{lang}.srt").write_text(lines, encoding="utf-8")
    third = seconds * 1000 // 3
    chapters = ";FFMETADATA1\n" + "".join(
        f"[CHAPTER]\nTIMEBASE=1/1000\nSTART={i * third}\nEND={(i + 1) * third}\ntitle={t}\n"
        for i, t in enumerate(("Opening", "Part A", "Ending"))
    )
    (work / "chapters.txt").write_text(chapters, encoding="utf-8")
    ffmpeg("-f", "lavfi", "-i", f"testsrc2=size={size}:rate=24", "-f", "lavfi", "-i", "sine=frequency=330",
           "-f", "lavfi", "-i", "sine=frequency=550", "-i", work / "eng.srt", "-i", work / "dan.srt",
           "-i", work / "chapters.txt", "-map", "0:v", "-map", "1:a", "-map", "2:a", "-map", "3", "-map", "4",
           "-map_metadata", "5", "-t", seconds, "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
           "-c:a", "aac", "-c:s", "srt", "-metadata:s:a:0", "language=jpn", "-metadata:s:a:1", "language=eng",
           "-metadata:s:s:0", "language=eng", "-metadata:s:s:1", "language=dan", target)
    shutil.rmtree(work)
    return target


def library(folder: pathlib.Path, *, cache: pathlib.Path, shows: dict | None = None) -> pathlib.Path:
    """`<folder>/<Show>/<Show> - 01.mkv` and so on, every file a real clip."""
    for show, count in (shows or SHOWS).items():
        for n in range(1, count + 1):
            clip(folder / show / f"{show} - {n:02d}.mkv", cache=cache)
    return folder
