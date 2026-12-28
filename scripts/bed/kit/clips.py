"""Clips whose every frame says which second it is, so a picture of the player can be read
back: the second's number in eight black and white cells across the middle, and the whole
frame in one of six colours, the second modulo six. Made by ffmpeg in any codec and container,
with audio, subtitle and chapter tracks of their own. `picture.py` reads them back."""

import functools
import hashlib
import pathlib
import shutil
import struct
import subprocess

from .checks import Blocked
from .media import ffmpeg

# The second modulo six is the frame's colour
PALETTE = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0), (255, 0, 255), (0, 255, 255)]
SIZE = (320, 180)
# The cells: eight across the middle fifth, each a tenth of the width, from 10 to 90 percent
BAND = (0.40, 0.60)
# Inside a letterboxed clip the picture is this tall, between black bars
BARRED = 136


def _expr(channel: int) -> str:
    hue = "+".join(f"eq(mod(floor(T),6),{i})" for i, c in enumerate(PALETTE) if c[channel])
    cell = "floor((X-W*0.1)/(W*0.1))"
    bit = f"mod(floor(floor(T)/pow(2,{cell})),2)"
    inside = f"between(Y,H*{BAND[0]},H*{BAND[1]})*between(X,W*0.1,W*0.9-1)"
    return f"if({inside},255*{bit},255*({hue}))"


@functools.lru_cache(maxsize=None)
def encoders() -> frozenset:
    if not shutil.which("ffmpeg"):
        raise Blocked("this runner has no ffmpeg to make a clip with")
    said = subprocess.run(["ffmpeg", "-hide_banner", "-encoders"], capture_output=True, text=True).stdout
    return frozenset(line.split()[1] for line in said.splitlines()[10:] if len(line.split()) > 1)


@functools.lru_cache(maxsize=None)
def _master(folder: str, seconds: int, barred: bool) -> pathlib.Path:
    """The coded picture once, lossless, for every encode after it."""
    file = pathlib.Path(folder) / f"coded-{seconds}{'-barred' if barred else ''}.mkv"
    file.parent.mkdir(parents=True, exist_ok=True)
    w, h = SIZE
    inner = BARRED if barred else h
    geq = f"geq=r='{_expr(0)}':g='{_expr(1)}':b='{_expr(2)}'"
    chain = f"color=black:size={w}x{inner}:rate=24,format=gbrp,{geq}"
    if barred:
        chain += f",pad={w}:{h}:0:{(h - inner) // 2}:black"
    ffmpeg("-f", "lavfi", "-i", chain, "-t", seconds, "-c:v", "ffv1", "-pix_fmt", "gbrp", file, timeout=600)
    return file


VIDEO = {
    "h264": ["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-g", "48"],
    "h264-10": ["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le", "-g", "48"],
    "hevc": ["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-x265-params", "keyint=48:log-level=error"],
    "hevc-10": ["-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le", "-x265-params", "keyint=48:log-level=error"],
    "vp9": ["-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "-row-mt", "1", "-b:v", "1M", "-g", "48", "-pix_fmt", "yuv420p"],
}


def _video_args(codec: str) -> list:
    if codec in VIDEO:
        need = VIDEO[codec][1]
        if need not in encoders():
            raise Blocked(f"this runner's ffmpeg has no {need}")
        return VIDEO[codec]
    if codec in ("av1", "av1-10"):
        fmt = "yuv420p10le" if codec == "av1-10" else "yuv420p"
        if "libsvtav1" in encoders():
            return ["-c:v", "libsvtav1", "-preset", "12", "-g", "48", "-pix_fmt", fmt]
        if "libaom-av1" in encoders():
            return ["-c:v", "libaom-av1", "-cpu-used", "8", "-row-mt", "1", "-g", "48", "-pix_fmt", fmt]
        raise Blocked("this runner's ffmpeg has no AV1 encoder")
    raise ValueError(codec)


def _audio_args(codec: str) -> list:
    if codec == "opus":
        return ["libopus"] if "libopus" in encoders() else ["opus", "-strict", "-2"]
    return {"aac": ["aac"], "flac": ["flac"], "ac3": ["ac3"], "mp3": ["libmp3lame"]}[codec]


def srt(cues) -> str:
    """`cues` are (start, end, words)."""
    def at(t):
        return f"{int(t // 3600):02d}:{int(t % 3600 // 60):02d}:{int(t % 60):02d},{int(round(t % 1 * 1000)):03d}"
    return "".join(f"{i + 1}\n{at(a)} --> {at(b)}\n{w}\n\n" for i, (a, b, w) in enumerate(cues))


# Where an ASS box and a picture subtitle are drawn, as fractions of the frame
ASS_BOX = (0.06, 0.11, 0.25, 0.28)
PGS_BOX = (0.70, 0.66, 0.94, 0.89)
ASS_COLOUR = (255, 255, 255)
PGS_COLOUR = (128, 128, 128)


def ass(seconds: float, colour=ASS_COLOUR, words="") -> str:
    """A styled track whose one event is a filled box at ASS_BOX for the whole clip, and the
    words under it when given."""
    w, h = SIZE
    x0, y0, x1, y1 = (round(v * s) for v, s in zip(ASS_BOX, (w, h, w, h)))
    bgr = "&H{:02X}{:02X}{:02X}&".format(colour[2], colour[1], colour[0])
    end = f"{int(seconds // 3600)}:{int(seconds % 3600 // 60):02d}:{seconds % 60:05.2f}"
    box = f"{{\\an7\\pos({x0},{y0})\\1c{bgr}\\bord0\\shad0\\p1}}m 0 0 l {x1 - x0} 0 {x1 - x0} {y1 - y0} 0 {y1 - y0}{{\\p0}}"
    lines = [
        "[Script Info]", "ScriptType: v4.00+", f"PlayResX: {w}", f"PlayResY: {h}", "",
        "[V4+ Styles]",
        "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, "
        "Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, "
        "MarginR, MarginV, Encoding",
        "Style: Default,DejaVu Sans,16,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,1,0,2,10,10,10,1",
        "", "[Events]", "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text",
        f"Dialogue: 0,0:00:00.00,{end},Default,,0,0,0,,{box}",
    ]
    if words:
        lines.append(f"Dialogue: 0,0:00:00.00,{end},Default,,0,0,0,,{words}")
    return "\n".join(lines) + "\n"


def _ycrcb(rgb):
    r, g, b = rgb
    y = 16 + 0.257 * r + 0.504 * g + 0.098 * b
    cb = 128 - 0.148 * r - 0.291 * g + 0.439 * b
    cr = 128 + 0.439 * r - 0.368 * g - 0.071 * b
    return [max(0, min(255, round(v))) for v in (y, cr, cb)]


def sup(seconds: float, colour=PGS_COLOUR) -> bytes:
    """A Blu-ray picture subtitle stream (.sup): one filled box at PGS_BOX from the start to
    `seconds`. ffmpeg reads these but cannot write them, so it is put together here."""
    w, h = SIZE
    x0, y0, x1, y1 = (round(v * s) for v, s in zip(PGS_BOX, (w, h, w, h)))
    bw, bh = x1 - x0, y1 - y0

    def seg(kind, body, t):
        pts = int(t * 90000)
        return b"PG" + struct.pack(">IIBH", pts, pts, kind, len(body)) + body

    line = bytes([0, 0xC0 | (bw >> 8), bw & 0xFF, 1]) + b"\x00\x00"
    rle = line * bh
    show = [
        seg(0x16, struct.pack(">HHBHBBBB", w, h, 0x10, 0, 0x80, 0, 0, 1) + struct.pack(">HBBHH", 0, 0, 0, x0, y0), 0),
        seg(0x17, struct.pack(">BBHHHH", 1, 0, x0, y0, bw, bh), 0),
        seg(0x14, bytes([0, 0, 1, *_ycrcb(colour), 255]), 0),
        seg(0x15, struct.pack(">HBB", 0, 0, 0xC0) + (len(rle) + 4).to_bytes(3, "big") + struct.pack(">HH", bw, bh) + rle, 0),
        seg(0x80, b"", 0),
    ]
    clear = [
        seg(0x16, struct.pack(">HHBHBBBB", w, h, 0x10, 1, 0x00, 0, 0, 0), seconds),
        seg(0x17, struct.pack(">BBHHHH", 1, 0, x0, y0, bw, bh), seconds),
        seg(0x80, b"", seconds),
    ]
    return b"".join(show + clear)


def coded(target: pathlib.Path, *, cache: pathlib.Path, seconds=30, video="h264", audio=(("aac", "jpn"),),
          subs=(), chapters=(), barred=False, title=None) -> pathlib.Path:
    """A coded clip at `target`, its container from the suffix. `audio` holds (codec, language)
    with a tone of its own each, `subs` (kind, language, title) of kind srt, ass or pgs,
    `chapters` (title, start, end) in seconds."""
    target = pathlib.Path(target)
    target.parent.mkdir(parents=True, exist_ok=True)
    key = hashlib.sha1(repr((seconds, video, audio, subs, chapters, barred, title, target.suffix)).encode()).hexdigest()[:12]
    kept = pathlib.Path(cache) / f"made-{key}{target.suffix}"
    if kept.exists():
        shutil.copyfile(kept, target)
        return target
    work = target.parent / f".{target.stem}"
    work.mkdir(exist_ok=True)
    mp4 = target.suffix.lower() in (".mp4", ".m4v")
    args = ["-i", _master(str(cache), seconds, barred)]
    for i, _ in enumerate(audio):
        args += ["-f", "lavfi", "-i", f"sine=frequency={330 + 110 * i}:sample_rate=48000"]
    for i, (kind, lang, *_rest) in enumerate(subs):
        file = work / f"s{i}.{ {'pgs': 'sup'}.get(kind, kind) }"
        if kind == "srt":
            file.write_text(srt([(a, a + 4, f"Line {a // 5 + 1}") for a in range(0, seconds, 5)]), encoding="utf-8")
        elif kind == "ass":
            file.write_text(ass(seconds), encoding="utf-8")
        elif kind == "pgs":
            file.write_bytes(sup(seconds))
        args += ["-i", file]
    if chapters:
        meta = ";FFMETADATA1\n" + "".join(
            f"[CHAPTER]\nTIMEBASE=1/1000\nSTART={int(a * 1000)}\nEND={int(b * 1000)}\ntitle={t}\n" for t, a, b in chapters)
        (work / "chapters.txt").write_text(meta, encoding="utf-8")
        args += ["-i", work / "chapters.txt"]
    args += ["-map", "0:v"]
    args += [x for i in range(len(audio)) for x in ("-map", f"{i + 1}:a")]
    first_sub = 1 + len(audio)
    args += [x for i in range(len(subs)) for x in ("-map", f"{first_sub + i}:s")]
    if chapters:
        args += ["-map_metadata", str(first_sub + len(subs)), "-map_chapters", str(first_sub + len(subs))]
    args += ["-t", seconds, *_video_args(video)]
    if mp4 and video.startswith("hevc"):
        args += ["-tag:v", "hvc1"]
    for i, (codec, lang) in enumerate(audio):
        args += [f"-c:a:{i}", *_audio_args(codec), f"-metadata:s:a:{i}", f"language={lang}"]
    for i, (kind, lang, *rest) in enumerate(subs):
        codec = {"srt": "mov_text" if mp4 else "srt", "ass": "ass", "pgs": "copy"}[kind]
        args += [f"-c:s:{i}", codec, f"-metadata:s:s:{i}", f"language={lang}"]
        if rest:
            args += [f"-metadata:s:s:{i}", f"title={rest[0]}"]
    if title:
        args += ["-metadata", f"title={title}"]
    if mp4:
        args += ["-movflags", "+faststart"]
    ffmpeg(*args, target, timeout=900)
    shutil.rmtree(work, ignore_errors=True)
    shutil.copyfile(target, kept)
    return target


def probe(file) -> dict:
    """ffprobe's streams and format of a file or address, as JSON."""
    import json

    if not shutil.which("ffprobe"):
        raise Blocked("this runner has no ffprobe")
    done = subprocess.run(["ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", str(file)],
                          capture_output=True, text=True, timeout=120)
    if done.returncode:
        return {"error": done.stderr[-600:]}
    return json.loads(done.stdout)


def frame_at(file, seconds: float, out: pathlib.Path) -> pathlib.Path:
    """One frame of a file or address at `seconds`, as a PNG."""
    ffmpeg("-ss", f"{seconds:.3f}", "-i", str(file), "-frames:v", "1", out, timeout=120)
    return out
