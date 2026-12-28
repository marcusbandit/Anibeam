"""Casting and Discord, against stand-ins on the runner (kit/tv.py, kit/discord.py): a
Chromecast and a DLNA TV that fetch what they are handed and read the second off its frame,
and a Discord client that keeps every activity it is sent."""

import json
import threading
import time

from kit import Blocked, call, check, expect
from kit.discord import Discord
from kit.play import P, Running, files, open_file, park, seed, tag, tagged, waitfor
from kit.tv import Chromecast, Dlna, dev_file, search_once
from suites.player import make, warnings

LINK = "Door.call('GetCastLink', {}).reply.link"
SCREEN = dict(seconds=90, audio=(("aac", "jpn"), ("aac", "eng")), subs=(("srt", "eng", "English"),))


def fetched(tv, why=None):
    return [e for e in tv.heard("fetched") if why is None or e["why"] == why]


def near(second, want, slack=1):
    return second is not None and abs(second - want) <= slack


def dump(bed, name, events):
    (bed.out / f"{name}.json").write_text(json.dumps(events, indent=1, default=str), encoding="utf-8")


@check("cast.chromecast", parts=["cast.chromecast"], timeout=900)
def chromecast(bed):
    """An episode cast from the player plays on a Chromecast from where it was, with seek, pause, volume, mute, subtitles and the other audio track, and Stop takes it off"""
    tv = Chromecast(bed.work / "tv")
    try:
        _chromecast(bed, tv)
    finally:
        dump(bed, "tv", tv.heard())
        tv.close()


def _chromecast(bed, tv):
    device = f"cast:127.0.0.1:{tv.port}"
    env = {"ANIBEAM_CAST_DEV": dev_file(bed.work, chromecast=tv)}
    lib = make(bed, "Example Screen", [SCREEN, SCREEN])
    steps = seed(lib) + [
        files("Example Screen", "f"),
        *open_file("vars.f[0]"),
        *park(10.5, "here"),
        {"eval": "frame.item.cast.look(); true"},
        *waitfor(f"frame.item.cast.devices.some(function(d) {{ return d.id === '{device}' }})", 20, "found"),
        {"eval": f"{P}.showChrome(); true"},
        {"wait": 500},
        {"click": "player-cast"},
        {"wait": 800},
        {"shot": "cast-picker"},
        {"click": "Living room TV"},
        *waitfor(f"frame.item.nav.current.page === 'cast' && {LINK} && {LINK}.state === 'Playing'", 60, "casting"),
        {"wait": 1500},
        tag("link", LINK),
        {"shot": "cast-page"},
        {"eval": "frame.item.cast.seek(40.5); true"},
        *waitfor(f"{LINK}.position >= 40.5 && {LINK}.position < 50", 20, "seeked"),
        tag("after-seek", LINK),
        {"click": "cast-play"},
        *waitfor(f"{LINK}.state === 'Paused'", 15, "paused"),
        {"wait": 2500},
        tag("held", LINK),
        {"click": "cast-play"},
        *waitfor(f"{LINK}.state === 'Playing'", 15, "playing-again"),
        {"eval": "frame.item.cast.setVolume(0.25); true"},
        *waitfor(f"Math.abs({LINK}.volume - 0.25) < 0.01", 10, "volume"),
        {"click": "cast-mute"},
        *waitfor(f"{LINK}.muted === true", 10, "muted"),
        {"click": "cast-mute"},
        *waitfor(f"{LINK}.muted === false", 10, "unmuted"),
        {"eval": f"frame.item.cast.setSubtitles({LINK}.item.subtitles[0].id); true"},
        *waitfor(f"{LINK}.item.subtitle_on === {LINK}.item.subtitles[0].id", 20, "subtitles-on"),
        {"wait": 2500},
        {"eval": (f"vars.audio = {LINK}.item.audio; vars.other = vars.audio.filter(function(a) {{ return a.id !== {LINK}.item.audio_on }})[0];"
                  " frame.item.cast.setAudio(vars.other.id); true")},
        *waitfor(f"{LINK}.item.audio_on === vars.other.id && {LINK}.state === 'Playing'", 40, "audio"),
        tag("after-audio", LINK),
        {"wait": 2000},
        {"shot": "cast-page-later"},
        {"click": "cast-stop"},
        *waitfor(f"{LINK} === null", 15, "stopped"),
        {"wait": 1500},
        {"shot": "after-stop"},
    ]
    ran = bed.drive(steps, root=bed.root(), name="cast", timeout=400, env=env)
    v = tagged(ran.values)
    expect(v.get("found"), "the Chromecast named in ANIBEAM_CAST_DEV was never listed")
    loads = fetched(tv, "load")
    expect(v.get("casting") and loads, f"the episode never played on the TV: link {v.get('link')}, the TV heard {[e['kind'] for e in tv.heard()][:30]}")
    first = loads[0]
    bed.note(f"the TV was handed {first.get('url', '').rsplit('/', 1)[-1]} at {first.get('at')}, {first.get('codecs')},"
             f" {first.get('pieces')} pieces, subtitles {[s.get('NAME') for s in first.get('subtitles') or []]}")
    expect(not first.get("error") and first.get("streams"), f"what the TV fetched is no video: {first}")
    kinds = sorted({s["type"] for s in first["streams"]})
    expect("video" in kinds and "audio" in kinds, f"the TV's first piece holds {first['streams']}")
    expect(near(first.get("second"), 10), f"cast from 10.5 s, the TV's first frame shows second {first.get('second')}")
    seeks = fetched(tv, "seek")
    expect(v.get("seeked") and seeks, f"a seek to 40.5 s: link {v.get('after-seek')}, the TV fetched {len(seeks)} pieces for it")
    expect(near(seeks[-1].get("second"), 40), f"after the seek to 40.5 s the TV's frame shows second {seeks[-1].get('second')}")
    expect(v.get("paused") and v.get("playing-again"), "the play button did not pause and play the TV")
    expect(abs(v["held"]["position"] - v["after-seek"]["position"]) < 3, f"paused, the link moved on: {v['after-seek']['position']} then {v['held']['position']}")
    vols = [e["payload"]["volume"] for e in tv.heard("SET_VOLUME")]
    bed.note(f"volume orders {vols}")
    expect(any(abs(x.get("level", -1) - 0.25) < 0.01 for x in vols), f"the TV never got volume 0.25: {vols}")
    expect({"muted": True} in vols and {"muted": False} in vols, f"mute and unmute never reached the TV: {vols}")
    words = [e for e in tv.heard("words") if not e.get("off")]
    edits = [e["payload"].get("activeTrackIds") for e in tv.heard("EDIT_TRACKS_INFO")]
    bed.note(f"subtitle orders {edits}; the words it fetched: {(words[-1].get('vtt') or words[-1].get('error', ''))[:120]!r}" if words else f"subtitle orders {edits}")
    expect(v.get("subtitles-on") and edits and edits[-1], f"subtitles on never reached the TV: {edits}")
    expect(words and "Line" in (words[-1].get("vtt") or ""), f"the TV's subtitle track has no words in it: {words[-1:] }")
    later = fetched(tv, "load")[1:]
    expect(v.get("audio") and later, f"the other audio track: link {v.get('after-audio')}, loads on the TV {len(fetched(tv, 'load'))}")
    langs = [s.get("lang") for s in later[-1].get("streams", []) if s["type"] == "audio"]
    bed.note(f"after the audio change the TV's piece has audio {langs} from {later[-1].get('url', '').rsplit('/', 1)[-1]}, at {later[-1].get('at')}")
    expect(later[-1].get("at", 0) > 40, f"the audio change sent the TV back to {later[-1].get('at')}")
    expect(v.get("stopped") and tv.app is None, f"Stop did not take the media receiver off the TV: {tv.app}")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("cast.link", parts=["cast.link"], timeout=900)
def link(bed):
    """A Chromecast that drops off the network for eight seconds is joined again, and the episode plays on without starting over"""
    tv = Chromecast(bed.work / "tv")
    try:
        _link(bed, tv)
    finally:
        dump(bed, "tv", tv.heard())
        tv.close()


def _link(bed, tv):
    device = f"cast:127.0.0.1:{tv.port}"
    env = {"ANIBEAM_CAST_DEV": dev_file(bed.work, chromecast=tv)}
    lib = make(bed, "Example Return", [dict(seconds=120)])

    def drop():
        if tv.wait(lambda: tv.media and tv.media["state"] == "PLAYING" and (tv.position() or 0) > 8, 180):
            tv.drop(8)
    threading.Thread(target=drop, daemon=True).start()
    steps = seed(lib) + [
        files("Example Return", "f"),
        {"eval": "frame.item.cast.look(); true"},
        *waitfor(f"frame.item.cast.devices.some(function(d) {{ return d.id === '{device}' }})", 20, "found"),
        call("CastConnect", {"device": device}),
        *waitfor(f"{LINK} && {LINK}.connected", 20, "connected"),
        {"eval": "Door.call('CastEpisode', {file: vars.f[0], from: 0})"},
        {"page": "cast"},
        *waitfor(f"{LINK}.state === 'Playing' && {LINK}.position > 8", 60, "playing"),
        tag("before", LINK),
        {"wait": 4000},
        tag("during", LINK),
        {"shot": "during-drop"},
        {"wait": 20000},
        tag("after", LINK),
        {"shot": "after-drop"},
        call("CastStop"),
    ]
    ran = bed.drive(steps, root=bed.root(), name="link", timeout=300, env=env)
    v = tagged(ran.values)
    expect(v.get("playing"), f"the episode never played on the TV: {v.get('before')}")
    expect(tv.heard("dropped") and tv.heard("back"), "the stand-in never dropped off")
    after = v.get("after")
    states = [(v[k] or {}).get("state") if v.get(k) else None for k in ("before", "during", "after")]
    bed.note(f"link state before, during and after the drop: {states}; position {v['before']['position']:.1f} then"
             f" {after['position'] if after else None}; connections {len(tv.heard('connected'))}, launches {len(tv.heard('LAUNCH'))}, loads {len(fetched(tv, 'load'))}")
    expect(after is not None, "the link was given up while the TV was away for eight seconds")
    expect(len(tv.heard("connected")) >= 2, "the app never connected to the TV again")
    expect(after["state"] == "Playing" and after["position"] > v["before"]["position"] + 15,
           f"after the TV came back the link says {after['state']} at {after['position']:.1f}")
    expect(len(tv.heard("LAUNCH")) == 1 and len(fetched(tv, "load")) == 1,
           f"the episode was started over after the drop: {len(tv.heard('LAUNCH'))} launches, {len(fetched(tv, 'load'))} loads")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("cast.ssdp", parts=["cast.dlna"], timeout=600)
def ssdp(bed):
    """A DLNA TV on the network is found by SSDP, with nothing named for the app"""
    tv = Dlna(bed.work / "ssdp")
    try:
        _ssdp(bed, tv)
    finally:
        dump(bed, "ssdp-tv", tv.heard())
        tv.close()


def _ssdp(bed, tv):
    tv.answer_ssdp()
    tv.wait(lambda: tv.heard("ssdp-joined") or tv.heard("ssdp-error"), 10)
    port, err = search_once()
    probe = tv.wait(lambda: [e for e in tv.heard("searched") if e.get("port") == port], 5) if port else None
    if not probe:
        raise Blocked(f"this runner does not bring a multicast search back to itself ({err or 'sent, never heard'};"
                      f" {[(e['kind'], e.get('on') or e.get('error')) for e in tv.heard() if e['kind'].startswith('ssdp')]}),"
                      " so SSDP cannot be tried here")
    lib = make(bed, "Example Den", [dict(seconds=30)])
    looked = bed.drive(seed(lib) + [
        {"eval": "frame.item.cast.look(); true"},
        *waitfor("frame.item.cast.devices.some(function(d) { return d.name === 'Den TV' })", 25, "found"),
        tag("devices", "frame.item.cast.devices"),
    ], root=bed.root(), name="look", timeout=200, env={"ANIBEAM_CAST_DEV": None})
    lv = tagged(looked.values)
    searched = [e for e in tv.heard("searched") if e.get("port") != port]
    bed.note(f"SSDP: {len(searched)} searches from the app heard, found {[d['name'] for d in lv.get('devices') or []]}")
    expect(lv.get("found"), f"the renderer answering SSDP was not found ({len(searched)} searches from the app reached it)")


@check("cast.dlna", parts=["cast.dlna"], timeout=900)
def dlna(bed):
    """A DLNA TV plays the file from where it was asked, with pause, seek and subtitles, and one that will not take Matroska gets a stream instead"""
    tv = Dlna(bed.work / "dlna")
    hall = Dlna(bed.work / "hall", name="Hall TV", refuse_matroska=True)
    try:
        _dlna(bed, tv, hall)
    finally:
        dump(bed, "den-tv", tv.heard())
        dump(bed, "hall-tv", hall.heard())
        tv.close()
        hall.close()


def _dlna(bed, tv, hall):
    lib = make(bed, "Example Den", [dict(seconds=90, subs=(("srt", "eng", "English"),))])
    root = bed.root()
    bed.drive(seed(lib), root=root, name="seed", timeout=300)
    env = {"ANIBEAM_CAST_DEV": dev_file(bed.work, renderer=tv)}
    den = f"dlna:{tv.location()}"
    steps = [
        files("Example Den", "f"),
        {"eval": "frame.item.cast.look(); true"},
        *waitfor(f"frame.item.cast.devices.some(function(d) {{ return d.id === '{den}' }})", 20, "found"),
        call("CastConnect", {"device": den}),
        {"eval": "Door.call('CastEpisode', {file: vars.f[0], from: 20})"},
        {"page": "cast"},
        *waitfor(f"{LINK} && {LINK}.state === 'Playing' && {LINK}.position >= 20", 60, "playing"),
        {"wait": 1000},
        tag("link", LINK),
        {"shot": "dlna-playing"},
        {"eval": "frame.item.cast.togglePause(); true"},
        *waitfor(f"{LINK}.state === 'Paused'", 15, "paused"),
        {"eval": "frame.item.cast.togglePause(); true"},
        *waitfor(f"{LINK}.state === 'Playing'", 15, "playing-again"),
        {"eval": "frame.item.cast.seek(50.5); true"},
        *waitfor(f"{LINK}.position >= 50 && {LINK}.position < 60", 20, "seeked"),
        {"eval": f"frame.item.cast.setSubtitles({LINK}.item.subtitles[0].id); true"},
        *waitfor(f"{LINK}.item.subtitle_on !== null && {LINK}.state === 'Playing'", 40, "subtitles"),
        {"wait": 3000},
        tag("with-subtitles", LINK),
        call("CastStop"),
        {"wait": 1500},
    ]
    ran = bed.drive(steps, root=root, name="den", timeout=300, env=env)
    v = tagged(ran.values)
    played = fetched(tv, "play")
    expect(v.get("playing") and played, f"the episode never played on the DLNA TV: {v.get('link')}, it heard {[e['kind'] for e in tv.heard()]}")
    first = played[0]
    bed.note(f"the TV was handed {first.get('url', '').rsplit('/', 2)[-1]}, {first.get('bytes')} bytes, {first.get('streams')}")
    expect(first.get("streams") and any(s["type"] == "video" for s in first["streams"]), f"what the TV fetched is no video: {first}")
    seeks = [e for e in fetched(tv, "seek")]
    expect(seeks and near(seeks[0].get("second"), 20), f"cast from 20 s, the TV seeks to {[e.get('at') for e in seeks]} showing {[e.get('second') for e in seeks]}")
    expect(v.get("paused") and v.get("playing-again"), "pause and play did not reach the TV")
    expect(v.get("seeked") and any(near(e.get("at"), 50) for e in seeks), f"a seek to 50.5 s reached the TV as {[e.get('at') for e in seeks]}")
    captions = tv.heard("captions")
    bed.note(f"subtitles: {[(c.get('url', '').rsplit('/', 1)[-1], (c.get('text') or c.get('error', ''))[:40]) for c in captions]}")
    expect(v.get("subtitles") and captions and "Line" in (captions[-1].get("text") or ""),
           f"subtitles on: the TV was given {captions}")
    expect(tv.heard("Stop"), "CastStop did not stop the TV")
    hall_id = f"dlna:{hall.location()}"
    env2 = {"ANIBEAM_CAST_DEV": dev_file(bed.work, renderer=hall)}
    ran2 = bed.drive([
        files("Example Den", "f"),
        {"eval": "frame.item.cast.look(); true"},
        *waitfor(f"frame.item.cast.devices.some(function(d) {{ return d.id === '{hall_id}' }})", 20, "found"),
        call("CastConnect", {"device": hall_id}),
        {"eval": "Door.call('CastEpisode', {file: vars.f[0], from: 30})"},
        {"page": "cast"},
        *waitfor(f"{LINK} && {LINK}.state === 'Playing'", 60, "playing"),
        {"wait": 3000},
        tag("link", LINK),
        {"shot": "hall-playing"},
        call("CastStop"),
    ], root=root, name="hall", timeout=200, env=env2)
    w = tagged(ran2.values)
    asked = [e.get("body", "") for e in hall.heard("SetAVTransportURI")]
    got = fetched(hall, "play")
    bed.note(f"the TV that refuses Matroska was asked {len(asked)} times; it fetched {[(e.get('url', '').rsplit('/', 1)[-1], e.get('streams'), e.get('second')) for e in got]}")
    expect(w.get("playing") and got and got[0].get("streams"), f"the TV that refuses Matroska got no stream: {w.get('link')}, {got}")
    expect(near(got[0].get("second"), 30, 3), f"cast from 30 s, the stream starts at second {got[0].get('second')}")
    expect(not warnings(ran) and not warnings(ran2), "errors in the log:\n" + "\n".join((warnings(ran) + warnings(ran2))[:10]))


def prefs(**change):
    sets = "".join(f" p.{k} = {json.dumps(v)};" for k, v in change.items())
    return (f"(function(){{ var p = Door.call('GetPreferences', {{}}).reply.preferences;{sets}"
            " return Door.call('SetPreferences', {preferences: p}) })()")


PRESENCE_ON = prefs(discord_presence=True)
PRESENCE = "Door.call('GetPresence', {}).reply"


def activities(d):
    return [a for _, a in d.activities()]


@check("presence.discord", parts=["presence.discord"], timeout=600)
def discord(bed):
    """Discord is told the show and the episode while it plays, the clock stops on pause and moves on a seek, and it is cleared when the player closes"""
    d = Discord(bed.work)
    try:
        _discord(bed, d)
    finally:
        dump(bed, "discord", d.events)


def _discord(bed, d):
    said = d.selftest()
    expect(said is None, f"the stand-in Discord does not answer a client of its own: {said}")
    env = {"ANIBEAM_DISCORD_IPC": d.path}
    lib = make(bed, "Example Presence", [dict(seconds=60)])
    steps = seed(lib) + [
        tag("off", PRESENCE),
        tag("switch", PRESENCE_ON),
        files("Example Presence", "f"),
        *open_file("vars.f[0]"),
        *waitfor(f"{PRESENCE}.connected", 20, "connected"),
        {"wait": 2500},
        tag("playing", f"[{P}.timePos, Date.now() / 1000]"),
        {"eval": f"{P}.togglePause(); true"},
        {"wait": 2500},
        tag("paused", f"[{P}.timePos, Date.now() / 1000]"),
        {"eval": f"{P}.togglePause(); {P}.seekTo(40); true"},
        {"wait": 3000},
        tag("seeked", f"[{P}.timePos, Date.now() / 1000]"),
        {"key": "Escape"},
        {"wait": 3000},
        tag("closed", PRESENCE),
        {"page": "settings", "props": {"tab": "connections"}, "shot": "settings"},
    ]
    ran = bed.drive(steps, root=bed.root(), name="presence", timeout=300, env=env)
    v = tagged(ran.values)
    bed.note(f"GetPresence before the switch: {v['off']}")
    if v["off"] and v["off"].get("available") is False:
        expect(False, "this build has no Discord application id, so the switch can do nothing")
    acts = d.activities()
    seq = [(round(t, 1), None if a is None else {k: a.get(k) for k in ("details", "state", "timestamps", "party", "buttons")}) for t, a in acts]
    bed.note(f"handshakes {d.handshakes}, activities {json.dumps(seq)[:900]}")
    expect(d.handshakes >= 1, f"the app never shook hands with the Discord socket; GetPresence said {v.get('connected')}")
    shown = [(t, a) for t, a in acts if a]
    expect(shown, "nothing was shown on Discord while the episode played")
    t0, first = shown[0]
    expect(first.get("details") == "Example Presence" and first.get("type") == 3,
           f"the first activity is {first}, wanted the show's name as Watching")
    expect(first.get("state") and "1" in first["state"], f"the episode line is {first.get('state')!r}")
    start = (first.get("timestamps") or {}).get("start")
    expect(start is not None, f"playing, the activity has no clock: {first}")
    pos, wall = v["playing"]
    expect(abs((wall - start) - pos) < 3, f"the clock reads {wall - start:.1f} s into the episode and the player is at {pos:.1f}")
    # The last thing sent before the paused reading, which comes 2.5 s after the pause.
    paused_at = v["paused"][1]
    before = [a for t, a in acts if v["playing"][1] < t < paused_at]
    expect(before, "nothing was sent when the episode paused")
    expect(before[-1] is None or not before[-1].get("timestamps"), f"paused, the clock still runs: {before[-1]}")
    after = [a for t, a in shown if t >= paused_at and a.get("timestamps")]
    expect(after, "after play and a seek to 40 s nothing new was sent")
    s2 = after[-1]["timestamps"]["start"]
    pos2, wall2 = v["seeked"]
    expect(abs((wall2 - s2) - pos2) < 3, f"after the seek the clock reads {wall2 - s2:.1f} s and the player is at {pos2:.1f}")
    expect(acts[-1][1] is None, f"after the player closed Discord still shows {acts[-1][1]}")
    expect(first.get("buttons"), f"outside a room the activity has no button: {first}")
    expect(not warnings(ran), "errors in the log:\n" + "\n".join(warnings(ran)[:10]))


@check("presence.room", parts=["presence.discord"], timeout=900)
def room(bed):
    """In a room Discord gets a party with the room's join secret, and a Join from Discord on another computer puts it in the room"""
    host_d, guest_d = Discord(bed.work), Discord(bed.work)
    try:
        _room(bed, host_d, guest_d)
    finally:
        dump(bed, "discord-host", host_d.events)
        dump(bed, "discord-guest", guest_d.events)


ROOM = "Door.call('RoomStatus', {}).reply"


def _room(bed, host_d, guest_d):
    for d in (host_d, guest_d):
        said = d.selftest()
        expect(said is None, f"the stand-in Discord does not answer a client of its own: {said}")
    lib = make(bed, "Example Party", [dict(seconds=120)])
    host_root, guest_root = bed.root("host"), bed.root("guest")
    bed.drive(seed(lib) + [tag("switch", prefs(discord_presence=True, room_name="Alex Example"))],
              root=host_root, name="host-seed", timeout=300)
    bed.drive(seed(lib) + [tag("switch", prefs(discord_presence=True, room_name="Sam Example"))],
              root=guest_root, name="guest-seed", timeout=300)
    host = Running(bed.app, [
        files("Example Party", "f"),
        *open_file("vars.f[0]"),
        {"eval": f"vars.made = Door.call('RoomCreate', {{session: {P}.session.session}}); true"},
        *waitfor(f"{ROOM}.room && {ROOM}.room.code && {ROOM}.room.connected !== false", 30, "made"),
        tag("room", f"{ROOM}.room"),
        tag("made-reply", "vars.made"),
        {"log": "room-made"},
        *waitfor(f"{ROOM}.room.members.length >= 2", 120, "joined"),
        tag("members", f"{ROOM}.room.members.length"),
        {"wait": 1500},
        {"shot": "host-with-guest"},
        {"log": "host-done"},
        {"wait": 60000},
    ], bed.out, host_root, "host", env={"ANIBEAM_DISCORD_IPC": host_d.path})
    try:
        made = host.wait_for('"log":"room-made"', 120)
        hv = tagged(host.values())
        room = hv.get("room")
        if not made or not room:
            said = hv.get("made-reply")
            if said and said.get("error"):
                raise Blocked(f"the public relay would not make a room: {json.dumps(said['error'])[:300]}")
            expect(False, f"no room was made: {said}\n" + "\n".join(host.lines[-15:]))
        code = room["code"]
        party = host_d.wait(lambda: [a for _, a in host_d.activities() if a and a.get("party")], 20)
        bed.note(f"room {code}; the host's activity in the room: {json.dumps(party[-1] if party else None)[:400]}")
        expect(party, f"in room {code} Discord was never sent a party: {activities(host_d)[-3:]}")
        secret = (party[-1].get("secrets") or {}).get("join")
        expect(secret == f"room:{code}", f"the join secret is {secret!r}, wanted room:{code}")
        expect(not party[-1].get("buttons"), "a party and a button together, which Discord refuses")

        def hand_join():
            if guest_d.wait(lambda: guest_d.conn is not None, 60):
                time.sleep(1.0)
                guest_d.join(secret)
        threading.Thread(target=hand_join, daemon=True).start()
        guest = bed.drive([
            call("DiscordListen"),
            *waitfor(f"{ROOM}.room && {ROOM}.room.code === '{code}'", 60, "in-room"),
            tag("room", f"{ROOM}.room"),
            {"wait": 2000},
            {"shot": "guest-joined"},
        ], root=guest_root, name="guest", timeout=200, env={"ANIBEAM_DISCORD_IPC": guest_d.path})
        gv = tagged(guest.values)
        host.wait_for('"log":"host-done"', 30)
        hv = tagged(host.values())
        sent = [e for e in guest_d.events if e["kind"] == "sent-join"]
        bed.note(f"guest: join sent {bool(sent)}, in room {gv.get('in-room')}; host sees {hv.get('members')} members")
        expect(gv.get("in-room"), f"a Join from Discord with {secret} did not put the other computer in the room: {gv.get('room')}")
        expect(hv.get("joined"), "the host never saw the guest come in")
    finally:
        host.kill()
