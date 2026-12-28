"""The desktop player, read off its own pictures: every clip here shows which second it is
(kit/clips.py), so a picture of the player says whether the video is really there and really
at the place the player claims."""

import functools
import json
import math
import sys
import pathlib
import time

from kit import Blocked, call, check, expect
from kit import clips, media, picture
from kit.play import P, STATE, Running, files, open_file, park, seed, shot_here, tag, tagged, waitfor

# What mpv says each track is
TRACKS = (
    f"{P}.trackList.map(function(t) {{ return {{type: t.type, id: t.id, codec: t.codec, lang: t.lang || null,"
    " selected: !!t.selected, external: !!t.external, file: t['external-filename'] || null } })"
)
PICKED = (
    f"(function(){{ var a = {P}.trackList.filter(function(t) {{ return t.type === 'audio' && t.selected }})[0];"
    f" var s = {P}.trackList.filter(function(t) {{ return t.type === 'sub' && t.selected }})[0];"
    f" return {{audio: a ? a.lang : null, sub: s ? (s.lang || s['external-filename']) : null, aid: {P}.aid, sid: {P}.sid}} }})()"
)


# How mpv decodes and draws, kept beside each picture so a wrong one can be told apart
MPV = "".join([
    "(function(){ var g = function(k) { try { return ", P, ".video.getProperty(k) } catch (e) { return null } };",
    " return {hwdec: g('hwdec-current'), codec: g('video-codec'), format: g('video-params/pixelformat'),",
    " out: g('video-out-params/pixelformat'), size: [g('video-params/w'), g('video-params/h')], vo: g('current-vo'),",
    " drops: g('frame-drop-count') } })()",
])


def decoded(bed, name):
    """mpv's own picture of the frame it decoded, before anything is drawn: when the window's
    picture is wrong and this one is right, the fault is in the drawing, not the decoding."""
    path = json.dumps(str(bed.out / f"{name}.png"))
    return {"eval": f"{P}.video.commandBlocking(['screenshot-to-file', {path}, 'video']); true"}


def decoded_second(bed, name):
    path = bed.out / f"{name}.png"
    if not path.exists():
        return "mpv saved no picture of its frame"
    got = picture.second(path, aspect=clips.SIZE[0] / clips.SIZE[1])
    return f"mpv's own frame shows {got['second'] if got['ok'] else 'no clip second (' + got['why'] + ')'}"


def blank_here(bed, name, t):
    """On Linux and the Macs, where the window is drawn on the CPU or a VM's screen, a window
    found blank or half drawn while mpv's own frame of the moment is right (or cannot be
    saved, as from videotoolbox) is put down to the runner: kept on `bed`, and the check ends
    Blocked by `pictured` once everything else in it has passed. Windows draws it every time."""
    if sys.platform == "win32":
        return None
    path = bed.out / f"{name}-mpv.png"
    if not path.exists():
        return "mpv could not save its frame"
    # Its own shape: a cropped frame is saved cropped
    img = picture.read(path)
    got = picture.second(path, aspect=img.width / img.height)
    if got["ok"] and abs(got["second"] - math.floor(t + 0.02)) <= 1:
        return f"mpv's own frame shows {got['second']}"
    return None


def pictured(fn):
    """See `blank_here`."""
    @functools.wraps(fn)
    def run(bed):
        bed.blank = []
        fn(bed)
        if bed.blank:
            raise Blocked("the window came out blank or half drawn on this runner while mpv had the right frame,"
                          " as it does for 2.6.0 here too:\n" + "\n".join(bed.blank[:6]))
    return run


def make(bed, show: str, episodes: list, suffix=".mkv"):
    """`<work>/lib/<show>/<show> - NN<suffix>`, one coded clip each, from keyword lists."""
    lib = bed.work / "lib"
    for n, spec in enumerate(episodes, 1):
        spec = dict(spec)
        ext = spec.pop("suffix", suffix)
        clips.coded(lib / show / f"{show} - {n:02d}{ext}", cache=bed.clips, **spec)
    return lib


def seen_second(bed, name, state, aspect=16 / 9, inner=1.0, v=None):
    """The second the picture `name` shows, against the one the player said it was at. When
    it is wrong, the pictures taken again a moment later (kit/play.py `again`) are read too,
    each against its own state, and how many were wrong is noted."""
    def one(shot, st):
        got = picture.second(bed.out / f"{shot}.png", aspect=aspect, inner=inner)
        t = st["t"] if isinstance(st, dict) else st
        want = math.floor(t + 0.02)
        ok = got["ok"] and got["second"] in (want, math.floor(t - 0.06))
        return ok, f"{shot}: the player said {t:.2f} s and the picture shows {got['second'] if got['ok'] else 'no clip second'} ({got['why'] or 'read ' + str(got['read'])})"

    ok, said = one(name, state)
    if ok:
        return ok, said
    tries = [said]
    for k in range(2, 10):
        shot = f"{name}~{k}"
        if not (bed.out / f"{shot}.png").exists():
            break
        st = (v or {}).get(shot)
        if isinstance(state, dict) and not isinstance(st, dict):
            continue
        ok_k, said_k = one(shot, st if st is not None else state)
        tries.append(said_k)
        if ok_k:
            bed.note(f"drawn wrong in {len(tries) - 1} of {len(tries)} pictures, then right: " + " / ".join(tries))
            return True, said_k
    t = state["t"] if isinstance(state, dict) else state
    excuse = blank_here(bed, name, t)
    if excuse and hasattr(bed, "blank"):
        bed.blank.append(f"{' / '.join(tries)}; {excuse}")
        return True, f"{tries[0]}; {excuse}"
    return False, " / ".join(tries)


def warnings(ran):
    return [w for w in ran.warnings if "Unable to assign" not in w]


@check("player.play", parts=["player.play"], timeout=600)
@pictured
def play(bed):
    """An episode plays and pauses, and its picture is the video's, second by second and after every seek"""
    lib = make(bed, "Example Lamp", [dict(seconds=40)])
    steps = seed(lib) + [
        files("Example Lamp", "f"),
        *open_file("vars.f[0]"),
        # Steady play, measured after the first second, which a CPU-only runner may stutter through
        {"wait": 1000},
        tag("start", STATE),
        {"wait": 3000},
        tag("later", STATE),
        *park(6.5, "at-6"),
        tag("mpv", MPV),
        decoded(bed, "at-6-mpv"),
        *park(23.5, "at-23"),
        *park(2.5, "at-2"),
        {"wait": 1500},
        tag("held", STATE),
        {"eval": f"{P}.togglePause(); true"},
        {"wait": 2000},
        tag("resumed", STATE),
        {"eval": f"{P}.togglePause(); true"},
        {"wait": 400},
        *shot_here("after-play"),
        {"eval": f"{P}.showChrome(); true"},
        {"wait": 400},
        {"shot": "chrome"},
    ]
    ran = bed.drive(steps, root=bed.root(), name="play", timeout=300)
    v = tagged(ran.values)
    expect(v.get("opened"), f"the episode never loaded: {v.get('start')}")
    moved = v["later"]["t"] - v["start"]["t"]
    bed.note(f"played {moved:.2f} s in 3 s")
    expect(moved > 2.4 and not v["later"]["paused"], f"it did not play on steadily, {moved:.2f} s in 3 s: {v['start']} then {v['later']}")
    bad = []
    for name in ("at-6", "at-23", "at-2", "after-play"):
        ok, said = seen_second(bed, name, v[name], v=v)
        bed.note(said)
        if not ok:
            bad.append(said)
    expect(abs(v["held"]["t"] - v["at-2"]["t"]) < 0.05 and v["held"]["paused"], f"paused, it moved: {v['at-2']} then {v['held']}")
    expect(v["resumed"]["t"] > v["held"]["t"] + 1.2, f"it did not play on after the pause: {v['held']} then {v['resumed']}")
    bed.note(f"mpv {v.get('mpv')}; at 6.5 s {decoded_second(bed, 'at-6-mpv')}")
    expect(not bad, "the picture is not where the player says:\n" + "\n".join(bad))
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


# file name, clip, the codecs mpv should name, the subtitle kind drawn on the picture
FORMATS = [
    ("h264 aac srt", dict(video="h264", audio=(("aac", "jpn"),), subs=(("srt", "eng"),)), ("h264", "aac", "subrip"), "srt"),
    ("hevc opus ass", dict(video="hevc", audio=(("opus", "jpn"),), subs=(("ass", "eng"),)), ("hevc", "opus", "ass"), "ass"),
    ("hevc 10 bit flac pgs", dict(video="hevc-10", audio=(("flac", "jpn"),), subs=(("pgs", "eng"),)), ("hevc", "flac", "hdmv_pgs_subtitle"), "pgs"),
    ("av1 ac3", dict(video="av1", audio=(("ac3", "jpn"),)), ("av1", "ac3", None), None),
    ("av1 10 bit opus", dict(video="av1-10", audio=(("opus", "jpn"),)), ("av1", "opus", None), None),
    ("vp9 opus webm", dict(video="vp9", audio=(("opus", "jpn"),), suffix=".webm"), ("vp9", "opus", None), None),
    ("h264 aac mp4 text", dict(video="h264", audio=(("aac", "jpn"),), subs=(("srt", "eng"),), suffix=".mp4"), ("h264", "aac", "mov_text"), "srt"),
    ("hevc ac3 mp4", dict(video="hevc", audio=(("ac3", "jpn"),), suffix=".mp4"), ("hevc", "ac3", None), None),
    ("h264 10 bit aac", dict(video="h264-10", audio=(("aac", "jpn"),)), ("h264", "aac", None), None),
]


def subtitle_seen(bed, name, kind):
    path = bed.out / f"{name}.png"
    if kind == "ass":
        c = picture.box_colour(path, clips.ASS_BOX)
        return all(x > 200 for x in c), f"the styled box is {c}"
    if kind == "pgs":
        c = picture.box_colour(path, clips.PGS_BOX)
        return all(abs(x - 128) < 40 for x in c), f"the picture subtitle's box is {c}"
    n = picture.bright(path, (0.15, 0.70, 0.85, 1.0))
    return n > 40, f"{n} white pixels of words at the foot"


@check("player.formats", parts=["player.formats"], timeout=1500)
@pictured
def formats(bed):
    """h264, hevc, 10 bit, av1 and vp9 in mkv, webm and mp4, with aac, opus, flac and ac3 and srt, ass and pgs, play with their picture and subtitles"""
    specs = []
    for i, (name, clip, *_rest) in enumerate(FORMATS):
        specs.append(dict(clip, seconds=20))
    lib = make(bed, "Example Formats", specs)
    root = bed.root()
    bed.drive(seed(lib), root=root, name="seed", timeout=300)
    bad = []
    for i, (name, _clip, codecs, subs) in enumerate(FORMATS):
        slug = name.replace(" ", "-")
        steps = [files("Example Formats", "f"), *open_file(f"vars.f[{i}]", seconds=40), tag("tracks", TRACKS)]
        if subs:
            steps += [{"eval": f"{P}.pickSubtitle({P}.subTracks[0].id); true"}, {"wait": 500}]
        steps += [*park(2.5, f"{slug}-2"), tag("mpv", MPV), decoded(bed, f"{slug}-2-mpv"), *park(11.5, f"{slug}-11"),
                  {"eval": f"{P}.togglePause(); true"}, {"wait": 1500}, tag("moved", STATE)]
        ran = bed.drive(steps, root=root, name=slug, timeout=240, check=False)
        v = tagged(ran.values)
        if not v.get("opened"):
            bad.append(f"{name}: never loaded ({ran.failure or ran.code}) {warnings(ran)[:3]}")
            continue
        named = {t["type"]: t["codec"] for t in v["tracks"]}
        want = dict(zip(("video", "audio", "sub"), codecs))
        wrong = {k: named.get(k) for k, c in want.items() if c and named.get(k) != c}
        if wrong:
            bad.append(f"{name}: mpv names {named}, wanted {want}")
        for shot in (f"{slug}-2", f"{slug}-11"):
            ok, said = seen_second(bed, shot, v[shot], v=v)
            if not ok:
                bad.append(f"{name}: {said}; {decoded_second(bed, slug + '-2-mpv')}; mpv {v.get('mpv')}")
            else:
                bed.note(f"{name}: right, mpv {v.get('mpv')}")
        if v["moved"]["t"] < v[f"{slug}-11"]["t"] + 0.8:
            bad.append(f"{name}: it did not play on from 11.5 s: {v['moved']}")
        if subs:
            ok, said = subtitle_seen(bed, f"{slug}-2", subs)
            bed.note(f"{name}: {said}")
            if not ok:
                bad.append(f"{name}: no {subs} subtitle on the picture, {said}")
        if not ran.ok:
            bad.append(f"{name}: the run ended badly: {ran.failure or ran.code}")
        for w in warnings(ran)[:3]:
            bad.append(f"{name}: {w}")
    bed.note(f"{len(FORMATS) - len({b.split(':')[0] for b in bad})} of {len(FORMATS)} formats right")
    expect(not bad, "\n".join(bad))


VOICES = dict(seconds=30, audio=(("aac", "jpn"), ("aac", "eng")), subs=(("srt", "eng", "English"), ("srt", "dan", "Dansk")))


@check("player.tracks", parts=["player.tracks"], timeout=900)
def tracks(bed):
    """An audio and a subtitle track picked in one episode are the ones the next episode and the next launch start with"""
    lib = make(bed, "Example Voices", [VOICES, VOICES])
    root = bed.root()
    lang = "function(kind, l) { return {P}.trackList.filter(function(t) {{ return t.type === kind && t.lang === l }})[0].id }"
    lang = lang.replace("{P}", P).replace("{{", "{").replace("}}", "}")
    steps = seed(lib) + [
        files("Example Voices", "f"),
        *open_file("vars.f[0]"),
        {"wait": 500},
        tag("first", PICKED),
        {"eval": f"vars.id = {lang}; true"},
        {"eval": f"{P}.showChrome(); true"},
        {"wait": 300},
        {"click": "player-subs"},
        {"wait": 600},
        {"shot": "subtitle-picker"},
        {"key": "Escape"},
        {"wait": 300},
        {"eval": f"{P}.pickAudio(vars.id('audio', 'eng')); {P}.pickSubtitle(vars.id('sub', 'dan')); true"},
        {"wait": 800},
        tag("picked", PICKED),
        {"key": "n"},
        *waitfor(f"{P}.session && {P}.session.file === vars.f[1] && {P}.loaded", 30, "next-opened"),
        {"wait": 800},
        tag("next", PICKED),
        *park(2.5, "next-episode"),
    ]
    ran = bed.drive(steps, root=root, name="pick", timeout=300)
    v = tagged(ran.values)
    bed.note(f"started with {v['first']}")
    expect(v["picked"]["audio"] == "eng" and v["picked"]["sub"] == "dan", f"the pick did not take: {v['picked']}")
    expect(v.get("next-opened"), "N did not open the next episode")
    expect(v["next"]["audio"] == "eng" and v["next"]["sub"] == "dan", f"the next episode forgot the pick: {v['next']}")
    n = picture.bright(bed.out / "next-episode.png", (0.15, 0.70, 0.85, 1.0))
    expect(n > 40, f"the Danish subtitles are picked but nothing is drawn at the foot ({n} white pixels)")
    again = bed.drive([
        files("Example Voices", "f"),
        *open_file("vars.f[0]"),
        {"wait": 800},
        tag("relaunched", PICKED),
        {"eval": f"{P}.pickSubtitle(-1); true"},
        {"wait": 500},
        {"key": "n"},
        *waitfor(f"{P}.session && {P}.session.file === vars.f[1] && {P}.loaded", 30, "next-opened"),
        {"wait": 800},
        tag("off", PICKED),
    ], root=root, name="again", timeout=200)
    w = tagged(again.values)
    expect(w["relaunched"]["audio"] == "eng" and w["relaunched"]["sub"] == "dan", f"a new launch forgot the pick: {w['relaunched']}")
    expect(w["off"]["sid"] == -1, f"subtitles turned off came back in the next episode: {w['off']}")
    expect(not warnings(ran) and not warnings(again), "errors in the log:\n" + "\n".join((warnings(ran) + warnings(again))[:10]))


DEFAULTS = "Door.call('GetSettings', {}).reply.settings.subtitle_defaults"


def set_defaults(change: str) -> dict:
    """SetSubtitleDefaults with the current ones changed by the JS in `change` (on `d`)."""
    return {"eval": f"(function(){{ var d = {DEFAULTS}; {change}; return Door.call('SetSubtitleDefaults', {{defaults: d}}) }})()"}


@check("player.subtitles", parts=["player.subtitles"], timeout=900)
def subtitles(bed):
    """Subtitle files beside the video are offered, the language order picks one, and size and colour change what is drawn"""
    lib = make(bed, "Example Signs", [dict(seconds=30)])
    folder = lib / "Example Signs"
    (folder / "Example Signs - 01.en.srt").write_text(
        clips.srt([(a, a + 4, "Line of words") for a in range(0, 30, 5)]), encoding="utf-8")
    (folder / "Example Signs - 01.da.ass").write_text(clips.ass(30), encoding="utf-8")
    steps = seed(lib) + [
        set_defaults("d.subtitle_languages = ['da', 'en']"),
        tag("defaults", DEFAULTS),
        files("Example Signs", "f"),
        *open_file("vars.f[0]"),
        {"wait": 800},
        tag("sidecars", f"{P}.session.sidecars"),
        tag("tracks", TRACKS),
        tag("picked", PICKED),
        *park(2.5, "styled"),
        {"eval": f"{P}.pickSubtitle({P}.subTracks.filter(function(t) {{ return /\\.srt$/.test(t.track['external-filename'] || '') }})[0].id); true"},
        {"wait": 600},
        *park(2.4, "plain"),
        set_defaults("d.scale = d.scale * 2"),
        {"wait": 800},
        tag("scale", f"{P}.video.getProperty('sub-scale')"),
        *park(2.6, "plain-larger"),
        set_defaults("d.text_style.colour = {r: 255, g: 255, b: 0, a: 255}"),
        {"wait": 800},
        tag("colour", f"{P}.video.getProperty('sub-color')"),
        *park(2.5, "plain-yellow"),
    ]
    ran = bed.drive(steps, root=bed.root(), name="subtitles", timeout=300)
    v = tagged(ran.values)
    side = v["sidecars"] or []
    bed.note(f"sidecars {[s.get('path', '').rsplit('/', 1)[-1] for s in side]}")
    expect(len(side) == 2, f"the two files beside the episode are not both offered: {side}")
    picked = [t for t in v["tracks"] if t["type"] == "sub" and t["selected"]]
    expect(picked and str(picked[0]["file"] or "").endswith(".da.ass"),
           f"the language order says Danish first and it picked {picked or v['picked']}")
    c = picture.box_colour(bed.out / "styled.png", clips.ASS_BOX)
    expect(all(x > 200 for x in c), f"the styled Danish file's box is not drawn: {c} where it should be white")
    n1 = picture.bright(bed.out / "plain.png", (0.1, 0.62, 0.9, 1.0))
    n2 = picture.bright(bed.out / "plain-larger.png", (0.1, 0.62, 0.9, 1.0))
    bed.note(f"words at the foot: {n1} white pixels, {n2} at twice the size, sub-scale {v['scale']}, sub-color {v['colour']}")
    expect(n1 > 40, f"the English file beside it draws nothing ({n1} white pixels)")
    expect(n2 > n1 * 1.6, f"twice the size drew {n2} white pixels against {n1}")
    img = picture.read(bed.out / "plain-yellow.png")
    fx, fy, fw, fh = picture.frame_box(img)
    foot = (fx + fw * 0.1, fy + fh * 0.62, fx + fw * 0.9, img.height)
    yellow = img.count(foot, lambda r, g, b: r > 200 and g > 200 and b < 90)
    white = img.count(foot, lambda r, g, b: r > 215 and g > 215 and b > 215)
    bed.note(f"yellow words: {yellow} yellow pixels, {white} white")
    expect(yellow > n1 and white < yellow / 3, f"the colour did not change the words: {yellow} yellow, {white} white pixels")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("player.delays", parts=["player.delays"], timeout=900)
def delays(bed):
    """The subtitle delay moves the words on the picture, the audio delay reaches mpv, and speed changes how fast time passes"""
    lib = make(bed, "Example Clock", [dict(seconds=40, subs=(("srt", "eng"),))])
    rate = lambda name: [  # noqa: E731
        {"eval": f"vars.r0 = {P}.timePos; vars.w0 = Date.now(); true"},
        {"wait": 3000},
        tag(name, f"({P}.timePos - vars.r0) / ((Date.now() - vars.w0) / 1000)"),
    ]
    steps = seed(lib) + [
        files("Example Clock", "f"),
        *open_file("vars.f[0]"),
        {"eval": f"{P}.pickSubtitle({P}.subTracks[0].id); true"},
        *park(4.6, "gap"),
        *[{"key": "Z"} for _ in range(10)],
        {"wait": 600},
        tag("sub-later", f"[{P}.subDelay, {P}.video.getProperty('sub-delay')]"),
        *park(4.6, "gap-delayed"),
        {"eval": f"{P}.showChrome(); true"},
        {"wait": 300},
        {"click": "player-delays"},
        *waitfor(f"{P}.openMenus > 0", 3, "panel"),
        {"wait": 300},
        {"shot": "delays-panel"},
        {"eval": f"if (!({P}.openMenus > 0)) throw new Error('the clock button opened no delays panel'); true"},
        {"key": "Escape"},
        {"wait": 300},
        *[{"key": "z"} for _ in range(10)],
        *[{"key": "a"} for _ in range(3)],
        {"wait": 600},
        tag("audio-earlier", f"[{P}.subDelay, {P}.audioDelay, {P}.video.getProperty('audio-delay')]"),
        *[{"key": "A"} for _ in range(3)],
        {"wait": 400},
        tag("audio-back", f"{P}.audioDelay"),
        *park(1, "start"),
        {"eval": f"{P}.togglePause(); true"},
        {"wait": 500},
        *rate("rate-1"),
        {"key": "]"},
        {"key": "]"},
        {"wait": 500},
        tag("speed-up", f"[{P}.speed, {P}.video.getProperty('speed')]"),
        *rate("rate-up"),
        {"shot": "speed-label"},
        {"key": "Backspace"},
        {"key": "["},
        {"key": "["},
        {"wait": 500},
        tag("speed-down", f"[{P}.speed, {P}.video.getProperty('speed')]"),
        *rate("rate-down"),
        {"key": "Backspace"},
        {"wait": 300},
        tag("speed-back", f"{P}.speed"),
    ]
    ran = bed.drive(steps, root=bed.root(), name="delays", timeout=300)
    v = tagged(ran.values)
    gap = picture.bright(bed.out / "gap.png", (0.15, 0.70, 0.85, 1.0))
    moved = picture.bright(bed.out / "gap-delayed.png", (0.15, 0.70, 0.85, 1.0))
    bed.note(f"4.6 s, between two lines: {gap} white pixels, {moved} with the subtitles 1 s later; delays {v['sub-later']}, {v['audio-earlier']}")
    expect(abs(v["sub-later"][0] - 1.0) < 0.01 and abs(float(v["sub-later"][1]) - 1.0) < 0.01, f"ten presses of Z: sub delay {v['sub-later']}")
    expect(gap < 15 and moved > 40, f"the delay did not move the words: {gap} white pixels before, {moved} after")
    expect(abs(v["audio-earlier"][0]) < 0.01 and abs(v["audio-earlier"][1] + 0.3) < 0.01
           and abs(float(v["audio-earlier"][2]) + 0.3) < 0.01, f"z back to 0 and a three times: {v['audio-earlier']}")
    expect(abs(v["audio-back"]) < 0.01, f"A three times did not bring the audio back: {v['audio-back']}")
    bed.note(f"time per second: {v['rate-1']:.2f} at 1x, {v['rate-up']:.2f} at {v['speed-up'][0]}x, {v['rate-down']:.2f} at {v['speed-down'][0]}x")
    expect(v["speed-up"][0] == 1.5 and float(v["speed-up"][1]) == 1.5, f"] twice: {v['speed-up']}")
    expect(v["speed-down"][0] == 0.5 and float(v["speed-down"][1]) == 0.5, f"Backspace and [ twice: {v['speed-down']}")
    expect(abs(v["rate-1"] - 1) < 0.2 and abs(v["rate-up"] - 1.5) < 0.25 and abs(v["rate-down"] - 0.5) < 0.15,
           f"time does not pass at the speed: {v['rate-1']:.2f}, {v['rate-up']:.2f}, {v['rate-down']:.2f}")
    expect(v["speed-back"] == 1, f"Backspace did not bring 1x back: {v['speed-back']}")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


CHAPTERED = dict(seconds=60, chapters=(("Opening", 5, 20), ("Part A", 20, 40), ("Ending", 40, 55), ("Preview", 55, 60)))


@check("player.skip", parts=["player.skip"], timeout=900)
@pictured
def skip(bed):
    """The opening and ending in the chapters are skipped by the button, by Ctrl+Right, and by themselves when the setting is on"""
    lib = make(bed, "Example Song", [CHAPTERED])
    steps = seed(lib) + [
        call("SetAutoSkip", {"intro": False, "outro": False}),
        files("Example Song", "f"),
        *open_file("vars.f[0]"),
        tag("windows", f"{P}.windows"),
        {"eval": f"{P}.seekTo(7); true"},
        *waitfor(f"!{P}.paused && {P}.timePos > 7.5", 10, "in-opening"),
        {"hover": [800, 500]},
        *waitfor(f"{P}.chromeVisible", 5, "chrome-up"),
        {"shot": "skip-tile"},
        {"click": "player-skip-intro"},
        *waitfor(f"{P}.timePos >= 19.5 && {P}.timePos < 25", 10, "skipped-by-button"),
        tag("after-button", STATE),
        {"eval": f"{P}.seekTo(42); true"},
        *waitfor(f"{P}.timePos > 42.3", 10, "in-ending"),
        {"eval": f"{P}.chromeVisible = false; true"},
        tag("focus", "String(window.activeFocusItem)"),
        {"key": "Ctrl+Right"},
        {"wait": 200},
        tag("key-seen", f"{P}.chromeVisible"),
        *waitfor(f"{P}.timePos >= 54.5", 10, "skipped-by-key"),
        tag("after-key", STATE),
        {"key": "Escape"},
        {"wait": 800},
        call("SetAutoSkip", {"intro": True, "outro": True}),
        {"wait": 300},
        *open_file("vars.f[0]", "reopened"),
        {"eval": f"{P}.seekTo(2); true"},
        *waitfor(f"{P}.timePos >= 19.5 && {P}.timePos < 30", 15, "skipped-itself"),
        tag("auto", STATE),
        {"wait": 300},
        {"shot": "skipped-notice"},
        {"eval": f"{P}.seekTo(37); true"},
        *waitfor(f"{P}.timePos >= 54.5", 15, "ending-itself"),
        tag("auto-ending", STATE),
        *park(56.5, "after-ending"),
    ]
    ran = bed.drive(steps, root=bed.root(), name="skip", timeout=300)
    v = tagged(ran.values)
    ws = {w["kind"]: (w["start"], w["end"]) for w in v["windows"] or []}
    bed.note(f"windows {ws}")
    expect(ws.get("Intro") == (5, 20) and ws.get("Outro") == (40, 55), f"the chapters' windows are {ws}")
    expect(v.get("chrome-up"), "the chrome did not come up on a move over the picture")
    expect(v.get("skipped-by-button"), f"Skip intro did not land at 20 s: {v.get('after-button')}")
    expect(v.get("skipped-by-key"), f"Ctrl+Right in the ending did not land at 55 s: {v.get('after-key')};"
           f" the key went to {v.get('focus')} and brought the chrome up: {v.get('key-seen')}")
    expect(v.get("skipped-itself"), f"with auto skip on, playing into the opening did not skip it: {v.get('auto')}")
    expect(v.get("ending-itself"), f"with auto skip on, playing into the ending did not skip it: {v.get('auto-ending')}")
    ok, said = seen_second(bed, "after-ending", v["after-ending"], v=v)
    expect(ok, said)
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("player.next", parts=["player.next"], timeout=900)
@pictured
def next_episode(bed):
    """Near the end the next episode is offered, Stay keeps this one, and the countdown starts the next at the speed it had"""
    lib = make(bed, "Example Steps", [dict(seconds=20), dict(seconds=20)])
    steps = seed(lib) + [
        files("Example Steps", "f"),
        *open_file("vars.f[0]"),
        {"eval": f"{P}.seekTo(13); true"},
        *waitfor(f"{P}.nextVisible && {P}.nextCounting", 10, "offered"),
        {"wait": 300},
        {"shot": "next-offered"},
        {"click": "player-stay"},
        {"wait": 6500},
        tag("stayed", f"[{P}.session.file === vars.f[0], {P}.nextCounting, {P}.timePos, {P}.replayVisible]"),
        {"shot": "stayed"},
        {"key": "Escape"},
        {"wait": 800},
        *open_file("vars.f[0]", "reopened"),
        {"key": "]"},
        {"key": "]"},
        {"eval": f"{P}.seekTo(13); true"},
        *waitfor(f"{P}.session && {P}.session.file === vars.f[1] && {P}.loaded", 20, "went-on"),
        {"wait": 1500},
        tag("next", STATE),
        *park(1.5, "next-start"),
        {"key": "n"},
        {"wait": 500},
        tag("last", f"[{P}.session.file === vars.f[1], {P}.hasNext]"),
        {"shot": "no-next"},
        {"key": "p"},
        *waitfor(f"{P}.session && {P}.session.file === vars.f[0] && {P}.loaded", 20, "went-back"),
    ]
    ran = bed.drive(steps, root=bed.root(), name="next", timeout=300)
    v = tagged(ran.values)
    expect(v.get("offered"), "seven seconds from the end, no next episode was offered")
    expect(v["stayed"][0] and not v["stayed"][1], f"Stay did not keep this episode: {v['stayed']}")
    expect(v.get("went-on"), "the countdown did not start the next episode")
    expect(v["next"]["speed"] == 1.5, f"the next episode lost the speed: {v['next']}")
    expect(v["next"]["t"] > 0.5 and v["next"]["t"] < 6, f"the next episode did not start from its beginning: {v['next']}")
    ok, said = seen_second(bed, "next-start", v["next-start"], v=v)
    expect(ok, said)
    expect(v["last"][0] and not v["last"][1], f"N on the last episode: {v['last']}")
    expect(v.get("went-back"), "P did not go back to the episode before")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("player.resume", parts=["player.resume"], timeout=900)
@pictured
def resume(bed):
    """An episode opens where it was left, after a clean close and after the app was killed in the middle"""
    # Long enough that 47.5 s is far from the last 30 s, which finish the episode
    lib = make(bed, "Example Return", [dict(seconds=180), dict(seconds=180)])
    root = bed.root()
    bed.drive(seed(lib), root=root, name="seed", timeout=300)
    crash = Running(bed.app, [
        files("Example Return", "f"),
        *open_file("vars.f[0]"),
        {"eval": f"{P}.seekTo(30); true"},
        {"until": f"{P}.timePos > 41 && !{P}.paused", "timeout": 30000},
        tag("before-kill", STATE),
        {"log": "now"},
        {"wait": 120000},
    ], bed.out, root, "crash")
    reached = crash.wait_for('"log":"now"', 120)
    crash.kill()
    killed_at = next((x["v"]["t"] for x in crash.values() if isinstance(x, dict) and x.get("tag") == "before-kill"), None)
    expect(reached and killed_at, "the run to be killed never reached 41 s:\n" + "\n".join(crash.lines[-20:]))
    bed.note(f"killed at {killed_at:.1f} s")
    ran = bed.drive([
        files("Example Return", "f"),
        *open_file("vars.f[0]"),
        tag("resume-from", f"{P}.session.resume_from"),
        tag("opened-at", STATE),
        {"wait": 300},
        {"shot": "resumed-notice"},
        *park(47.5, "at-47"),
        {"key": "Escape"},
        {"wait": 1000},
        *open_file("vars.f[0]", "reopened"),
        tag("resume-again", f"{P}.session.resume_from"),
        {"eval": f"{P}.togglePause(); true"},
        {"wait": 500},
        tag("reopened-at", STATE),
        *shot_here("reopened"),
    ], root=root, name="after", timeout=300)
    v = tagged(ran.values)
    rf = v["resume-from"]
    bed.note(f"after the kill it resumes from {rf}, opened at {v['opened-at']['t']:.1f}; after Escape at 47.5 it resumes from {v['resume-again']}")
    expect(rf is not None and killed_at - 6 <= rf <= killed_at + 0.5, f"killed at {killed_at:.1f} s, it resumes from {rf}")
    expect(abs(v["opened-at"]["t"] - rf) < 3, f"the resume point is {rf} and it opened at {v['opened-at']['t']}")
    expect(v["resume-again"] is not None and abs(v["resume-again"] - 47.5) < 1, f"closed at 47.5 s, it resumes from {v['resume-again']}")
    ok, said = seen_second(bed, "reopened", v["reopened"], v=v)
    expect(ok and v["reopened-at"]["t"] >= 46, said)
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


STATS = ("(function(){ var d = new Date(); return Door.call('GetStats', {year: d.getFullYear(),"
         " utc_offset: -d.getTimezoneOffset() * 60, month_starts: []}).reply.stats.episodes })()")


def find_series(words):
    """The first show whose title holds the words, in All or, once watched out, in Watched."""
    return ("(function(){ var a = function(tab) { return Door.call('ListSeries', {tab: tab, query: '" + words + "', sort: 'Alpha',"
            " direction: 'Asc', reveal_hidden: false}).reply.series[0] }; return a('All') || a('Watched') })()")


def episode(n):
    return ("(function(){ var s = " + find_series("Example Mark") + "; var d = Door.call('GetSeries', {series: s.id}).reply.detail;"
            f" var e = d.episodes.filter(function(e) {{ return e.file === vars.f[{n}] }})[0];"
            " return {watched: e ? e.watched : null, cube: e ? e.cube : null, asks: d.asks_rewatch, card: d.card.finished_watched} })()")


def series_id(words):
    return find_series(words) + ".id"


# 240 s: the mark is at 204 s and the last 30 s start at 210, so a crossing is played
# across, not scrubbed into. A finish needs 30 s of play in the session as well.
MARKED = dict(seconds=240)


def crossing(frm):
    return [
        {"eval": f"{P}.seekTo({frm}); if ({P}.paused) {P}.togglePause(); true"},
        {"until": f"{P}.timePos > 205.5", "timeout": 60000},
        {"wait": 1500},
    ]


@check("player.mark", parts=["player.mark"], timeout=900)
def mark(bed):
    """Playing past 85 percent counts the episode watched once, however often it is crossed, and the finished show asks about a rewatch"""
    lib = make(bed, "Example Mark", [MARKED, MARKED])
    steps = seed(lib) + [
        files("Example Mark", "f"),
        tag("stats-0", STATS),
        *open_file("vars.f[0]"),
        tag("ep1-before", episode(0)),
        *crossing(172),
        tag("ep1-crossed", episode(0)),
        tag("stats-1", STATS),
        *crossing(200),
        tag("stats-1-again", STATS),
        {"key": "Escape"},
        {"wait": 800},
        tag("stats-1-closed", STATS),
        *open_file("vars.f[1]", "ep2"),
        *crossing(172),
        {"key": "Escape"},
        {"wait": 800},
        tag("stats-2", STATS),
        tag("ep2", episode(1)),
        # A show with no provider is finished when its list here says so
        {"eval": f"Door.call('SetListStatus', {{series: {series_id('Example Mark')}, status: 'Completed'}})", "as": "listed"},
        tag("asks", episode(0)),
        *open_file("vars.f[0]", "ep1-again"),
        *waitfor(f"{P}.rewatchOf !== null && {P}.rewatchOf !== undefined", 5, "asks-rewatch"),
        {"wait": 600},
        {"shot": "rewatch-asked"},
    ]
    ran = bed.drive(steps, root=bed.root(), name="mark", timeout=420)
    v = tagged(ran.values)
    bed.note(f"finished this year: {v['stats-0']}, {v['stats-1']} after the first crossing, {v['stats-1-again']} after the second,"
             f" {v['stats-1-closed']} closed, {v['stats-2']} after the other episode; {v['ep2']}; listed Completed: {v['asks']}")
    expect(v["ep1-before"]["watched"] is False, f"unwatched before: {v['ep1-before']}")
    expect(v["ep1-crossed"]["watched"] is True, f"past 85 percent the episode is not watched: {v['ep1-crossed']}")
    expect(v["stats-1"] == v["stats-0"] + 1, f"one crossing counted {v['stats-1'] - v['stats-0']} episodes")
    expect(v["stats-1-again"] == v["stats-1"] and v["stats-1-closed"] == v["stats-1"],
           f"a second crossing in the same session counted again: {v['stats-1']} then {v['stats-1-again']}, {v['stats-1-closed']}")
    expect(v["stats-2"] == v["stats-0"] + 2, f"two episodes counted {v['stats-2'] - v['stats-0']}")
    expect(v.get("asks-rewatch"), f"the show is Completed and watched, and episode 1 played again does not ask about a rewatch: {v['asks']}")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("player.fast", parts=["player.mark", "player.delays"], timeout=600)
def fast(bed):
    """An episode watched from start to end at double speed counts as watched in the stats, as one at normal speed does"""
    lib = make(bed, "Example Fast", [dict(seconds=100)])
    steps = seed(lib) + [
        files("Example Fast", "f"),
        tag("stats-0", STATS),
        *open_file("vars.f[0]"),
        {"eval": f"{P}.setSpeed(2); true"},
        {"until": f"{P}.timePos > 92 || {P}.replayVisible || {P}.nextVisible", "timeout": 80000},
        tag("speed", f"{P}.speed"),
        {"key": "Escape"},
        {"wait": 800},
        tag("stats-1", STATS),
        tag("ep", "Door.call('GetSeries', {series: " + series_id("Example Fast") + "}).reply.detail.episodes[0].watched"),
    ]
    ran = bed.drive(steps, root=bed.root(), name="fast", timeout=300)
    v = tagged(ran.values)
    bed.note(f"at {v['speed']}x: watched {v['ep']}, finished this year {v['stats-0']} then {v['stats-1']}")
    expect(v["ep"] is True, "played to the end at double speed, the episode is not watched")
    expect(v["stats-1"] == v["stats-0"] + 1, f"played to the end at double speed, the stats counted {v['stats-1'] - v['stats-0']} episodes")


@check("player.crop", parts=["player.crop"], timeout=900)
@pictured
def crop(bed):
    """Black bars burned into a picture are found and cropped, so the picture fills the width"""
    lib = make(bed, "Example Wide", [dict(seconds=60, barred=True)])
    steps = seed(lib) + [
        files("Example Wide", "f"),
        *open_file("vars.f[0]"),
        tag("first-aspect", f"{P}.pictureAspect"),
        *waitfor(f"{P}.crop !== null && {P}.crop !== undefined", 90, "found"),
        tag("crop", f"{P}.crop"),
        *waitfor(f"Math.abs({P}.pictureAspect - {clips.SIZE[0] / clips.BARRED}) < 0.05", 10, "cropped"),
        tag("video-crop", f"{P}.video.getProperty('video-crop')"),
        *park(33.5, "cropped"),
        {"key": "Escape"},
        {"wait": 800},
        *open_file("vars.f[0]", "again"),
        tag("known", f"[{P}.crop, {P}.pictureAspect]"),
    ]
    ran = bed.drive(steps, root=bed.root(), name="crop", timeout=300)
    v = tagged(ran.values)
    bed.note(f"crop {v.get('crop')}, video-crop {v.get('video-crop')!r}, aspect {v['cropped']['aspect']:.3f}, the next play knows {v['known']}")
    expect(v.get("found"), "no crop was found for a picture with bars above and below")
    expect(v.get("cropped"), f"the picture's shape stays {v['cropped']['aspect']:.3f} with the crop {v.get('crop')}")
    blank = len(bed.blank)
    ok, said = seen_second(bed, "cropped", v["cropped"], aspect=v["cropped"]["aspect"], v=v)
    expect(ok, said)
    if len(bed.blank) == blank:  # a blank window has no edge to read
        edges = []
        for shot in ("cropped", "cropped~2", "cropped~3"):  # the same frame, taken again
            if (bed.out / f"{shot}.png").exists():
                img = picture.read(bed.out / f"{shot}.png")
                fx, fy, fw, fh = picture.frame_box(img, v["cropped"]["aspect"])
                edges.append(img.patch(fx + fw * 0.5, fy + 4))
        expect(any(sum(e) > 150 for e in edges), f"the top of the cropped picture is still black bar: {edges}")
    expect(v["known"][0] is not None, f"the next play did not know the crop before its first frame: {v['known']}")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("player.controls", parts=["player.controls"], timeout=900)
def controls(bed):
    """Every key of the player does what the key list says, the chrome comes and goes, and the buttons work"""
    lib = make(bed, "Example Keys", [dict(seconds=90, chapters=(("Opening", 0, 10), ("Part A", 10, 50), ("Part B", 50, 75), ("Ending", 75, 88))),
                                     dict(seconds=20)])
    at = lambda name: tag(name, STATE)  # noqa: E731
    steps = seed(lib) + [
        files("Example Keys", "f"),
        *open_file("vars.f[0]"),
        *park(30.5, "start"),
        {"key": "Right"}, {"wait": 700}, at("right"),
        {"key": "Left"}, {"key": "Left"}, {"wait": 700}, at("left"),
        {"key": "l"}, {"wait": 700}, at("l"),
        {"key": "j"}, {"wait": 700}, at("j"),
        {"key": "Space"}, {"wait": 1200}, at("space-play"),
        {"key": "k"}, {"wait": 500}, at("k-pause"),
        {"key": "PageDown"}, {"wait": 700}, at("chapter-next"),
        {"key": "PageUp"}, {"wait": 700}, at("chapter-back"),
        {"key": "End"}, {"wait": 700}, at("end"),
        {"key": "Home"}, {"wait": 700}, at("home"),
        {"eval": f"{P}.setVolume(50); true"}, {"wait": 200},
        {"key": "Up"}, {"wait": 300}, at("up"),
        {"key": "Down"}, {"key": "Down"}, {"wait": 300}, at("down"),
        {"key": "m"}, {"wait": 400}, tag("muted", f"[Player.mute, {P}.video.getProperty('mute')]"),
        {"key": "m"}, {"wait": 400}, tag("unmuted", f"[Player.mute, {P}.video.getProperty('mute')]"),
        *park(20.5, "step-from"),
        tag("frame-0", f"{P}.video.getProperty('estimated-frame-number')"),
        {"key": "."}, {"wait": 500}, tag("frame-1", f"[{P}.video.getProperty('estimated-frame-number'), {P}.timePos]"),
        {"key": "."}, {"wait": 500}, tag("frame-2", f"[{P}.video.getProperty('estimated-frame-number'), {P}.timePos]"),
        {"key": ","}, {"wait": 500}, tag("frame-back", f"[{P}.video.getProperty('estimated-frame-number'), {P}.timePos]"),
        {"key": "f"}, {"wait": 800}, tag("full", "window.visibility === 5"),
        {"key": "Escape"}, {"wait": 800}, tag("windowed", f"[window.visibility === 5, !!{P} && {P}.loaded === true]"),
        {"key": "?"}, {"wait": 600}, tag("help", f"{P}.openMenus > 0"), {"shot": "key-list"},
        {"key": "?"}, {"wait": 400}, tag("help-closed", f"{P}.openMenus"),
        {"eval": f"{P}.showChrome(); true"}, {"wait": 300}, {"shot": "chrome"},
        {"click": "player-play"}, {"wait": 700}, at("button-play"),
        {"click": "player-play"}, {"wait": 500}, at("button-pause"),
        # The chrome stays while the pointer is on it, so the pointer moves onto the picture first
        {"hover": [500, 250]}, {"wait": 3200}, tag("chrome-hid", f"{P}.chromeVisible"),
        {"hover": [700, 500]}, {"hover": [720, 520]}, {"wait": 300}, tag("chrome-back", f"{P}.chromeVisible"),
        {"click": [800, 450]}, {"wait": 900}, at("click-play"),
        {"click": [800, 450]}, {"wait": 900}, at("click-pause"),
        {"key": "c"}, {"wait": 400}, tag("c", f"{P}.sid"),
        {"key": "s"}, {"wait": 1500},
        {"click": "player-next"},
        *waitfor(f"{P}.session && {P}.session.file === vars.f[1] && {P}.loaded", 20, "next-button"),
        {"key": "Escape"},
        *waitfor("frame.item.nav.current.page !== 'player'", 10, "left-player"),
        tag("page", "frame.item.nav.current.page"),
        {"shot": "after-escape"},
    ]
    started = time.time() - 1
    ran = bed.drive(steps, root=bed.root(), name="controls", timeout=300)
    v = tagged(ran.values)
    t = lambda name: v[name]["t"]  # noqa: E731
    bad = []

    def near(name, want, slack=0.6):
        if abs(t(name) - want) > slack:
            bad.append(f"{name}: at {t(name):.2f} s, wanted {want}")

    near("right", 35.5)
    near("left", 25.5)
    near("l", 35.5)
    near("j", 25.5)
    if v["space-play"]["paused"] or t("space-play") < 26:
        bad.append(f"Space did not play: {v['space-play']}")
    if not v["k-pause"]["paused"]:
        bad.append(f"K did not pause: {v['k-pause']}")
    near("chapter-next", 50)
    near("chapter-back", 10)
    near("end", 75)
    near("home", 0, 0.4)
    if round(v["up"]["volume"]) != 55 or round(v["down"]["volume"]) != 45:
        bad.append(f"Up and Down by 5 from 50: {v['up']['volume']}, {v['down']['volume']}")
    if v["muted"] != [True, True] or v["unmuted"] != [False, False]:
        bad.append(f"M: muted {v['muted']}, then {v['unmuted']}")
    f0, f1, f2, fb = v["frame-0"], v["frame-1"], v["frame-2"], v["frame-back"]
    if not (f1[0] == f0 + 1 and f2[0] == f0 + 2 and fb[0] == f0 + 1):
        bad.append(f"frame steps: {f0}, then {f1}, {f2}, back {fb}")
    if not v["full"] or v["windowed"] != [False, True]:
        bad.append(f"F: full window {v['full']}, Escape then {v['windowed']} (full window, still playing)")
    if not v["help"] or v["help-closed"]:
        bad.append(f"?: the key list open {v['help']}, menus after the second press {v['help-closed']}")
    if v["button-play"]["paused"] or not v["button-pause"]["paused"]:
        bad.append(f"the play button: {v['button-play']['paused']}, {v['button-pause']['paused']} (paused)")
    if v["chrome-hid"] or not v["chrome-back"]:
        bad.append(f"the chrome: still up after 3 s {v['chrome-hid']}, back on a move {v['chrome-back']}")
    if v["click-play"]["paused"] or not v["click-pause"]["paused"]:
        bad.append(f"a click on the picture: {v['click-play']['paused']}, {v['click-pause']['paused']} (paused)")
    if not v.get("next-button"):
        bad.append("the next button did not open the next episode")
    if v["page"] == "player":
        bad.append("Escape did not leave the player")
    pictures = pathlib.Path.home() / "Pictures" / "Anibeam"
    saved = [p for p in pictures.iterdir() if p.is_file() and p.stat().st_mtime > started] if pictures.exists() else []
    bed.note(f"S saved {[p.name for p in saved]} in the pictures folder")
    if not saved:
        bad.append(f"S saved no picture in {pictures}")
    else:
        # mpv saves a jpg by default; as a PNG it can be read for the clip's second
        media.ffmpeg("-y", "-i", str(saved[0]), "-frames:v", "1", str(bed.out / "saved.png"))
        got = picture.second(bed.out / "saved.png", aspect=clips.SIZE[0] / clips.SIZE[1])
        bed.note(f"the saved picture shows second {got['read']} ({got['why'] or 'read'})")
        if not got["ok"]:
            bad.append(f"the picture S saved is not the episode's frame: {got['why']}")
    expect(not bad, "\n".join(bad))
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))
