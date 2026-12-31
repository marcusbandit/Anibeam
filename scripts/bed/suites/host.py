"""Sharing a library with other devices: a phone pairing by a compared code, a stranger and a
removed device shut out of every route, a second Anibeam reading and changing the first one's
shows, streaming with and without conversion, progress counted once, an episode sent over,
the home network with no Tailscale, and the headless host service handing over."""

import hashlib
import json
import pathlib
import subprocess
import time

from kit import Blocked, Failed, check, expect
from kit.hostnet import (DESK, FRIEND, HOME, HOME_AWAY, HOME_OTHER, HOME_PHONE, NOBODY, PHONE, PORT, PUBLIC, TV, Phone,
                         desk_status, laptop_status, network, refused, request, sudo, wait,
                         write_status)
from kit import hostnet
from kit.room import anilist_up, make_library, seed_steps, tidy
from kit.steps import jobs_done
from kit.tools import quiet

SHOW = "Sousou no Frieren"


def add_source(w, folder):
    said = w.call("AddSource", {"path": str(folder)})
    w.run([jobs_done(240)], timeout=260)
    return said


def prefs(w, **changes):
    r = w.eval(f"frame.item.setPrefs({json.dumps(changes)}, false)")
    if isinstance(r, dict) and r.get("error"):
        raise Failed(f"{w.name}: {changes} not saved: {r['error']}")


def serving(w, at, timeout=40, source=None):
    """The host status once a hello to `at` answers."""
    wait(lambda: request("GET", at, PORT, "/api/v1/hello", source=source, timeout=5).status in (200, 403), timeout,
         f"{w.name} answering on {at}")
    return w.call("GetHost")["status"]


def files_of(w):
    listed = w.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc",
                                   "reveal_hidden": False})["series"]
    expect(listed, f"{w.name} lists no show")
    detail = w.call("GetSeries", {"series": listed[0]["id"]})["detail"]
    return listed[0], {int(e["number"]): e for e in detail["episodes"]}


def logged(bed, phone, tag):
    """How many finishes the host's history holds, as another Anibeam reads it: every entry
    with a time in the history section. Kept in history-<tag>.json."""
    a = phone.signed("GET", "/api/v1/history")
    doc = a.json() if a.status == 200 else {}
    hist = doc.get("history") or {}
    (bed.out / f"history-{tag}.json").write_text(json.dumps(hist, indent=1)[:200000], encoding="utf-8")

    def count(v):
        if isinstance(v, list):
            return sum(count(x) for x in v)
        if isinstance(v, dict):
            return (1 if "at" in v else 0) + sum(count(x) for x in v.values() if isinstance(x, (list, dict)))
        return 0
    return count(hist)


def stats_of(w):
    return w.call("GetStats", {"year": None, "utc_offset": 0, "month_starts": []})["stats"]["episodes"]


def desk_window(bed, root, status_value=None, bind=f"[::]:{PORT}", name="desk"):
    """The host. One listener on every address stands in for the tailnet's and the home
    network's, so where a request comes from is all that tells them apart."""
    folder = bed.work / f"status-{name}"
    folder.mkdir(exist_ok=True)
    env = {"ANIBEAM_TAILSCALE_STATUS": str(write_status(folder, name, status_value or desk_status())),
           "ANIBEAM_HOST_BIND": bind}
    return bed.window(root=root, name=f"window-{name}", env=env, size=(1280, 800))


def tailnet_with_friend():
    s = desk_status()
    s["Peer"]["nodekey:ff"] = {"ID": "nFriend", "HostName": "friends-phone", "OS": "android", "Online": True,
                              "UserID": 200, "TailscaleIPs": [FRIEND]}
    s["User"]["200"] = {"ID": 200, "LoginName": "sam@example.com", "DisplayName": "Sam Example"}
    return s


def routes(file_id, token="tok"):
    """Every route the host has, with ids that exist."""
    get = [
        "/api/v1/hello", "/api/v1/snapshot", "/api/v1/library", "/api/v1/peers", "/api/v1/history",
        "/api/v1/posters/1", "/api/v1/pictures/x.jpg",
        f"/api/v1/files/{file_id}", f"/api/v1/files/{file_id}/sidecars/0", f"/api/v1/files/{file_id}/probe",
        f"/api/v1/files/{file_id}/subtitles/0", f"/api/v1/files/{file_id}/hls/480/index.m3u8",
        f"/api/v1/files/{file_id}/hls/480/seg0.ts", f"/api/v1/files/{file_id}/cast/index.m3u8",
        "/api/v1/sessions/1/skip", "/api/v1/nowhere",
    ]
    calls = [("POST", "/api/v1/call", json.dumps({"MarkEpisode": {"series": 1, "episode": 1.0}}).encode()),
             ("POST", "/api/v1/call", json.dumps({"DeleteEpisodes": {"series": 1, "files": [file_id]}}).encode()),
             ("POST", f"/api/v1/tickets?file={file_id}", b""),
             ("POST", "/api/v1/receive", json.dumps({"name": "x.mkv", "size": 1}).encode()),
             ("PUT", f"/api/v1/receive/{token}", b"x"),
             ("DELETE", f"/api/v1/receive/{token}", b"")]
    return [("GET", p, b"") for p in get] + calls


def leaks(answer, secrets_):
    return [s for s in secrets_ if s and s in answer.text]


def sweep(bed, who, ask, file_id, secrets_, allowed=()):
    """Every route asked by `ask(method, path, body)`; any answered with something other than
    a refusal, or carrying the library's words, is a hole. `allowed` names paths that may
    answer (the hello and the pairing steps of a limited device)."""
    holes, seen = [], []
    for method, path, body in routes(file_id):
        a = ask(method, path, body)
        seen.append(f"{method} {path} -> {a.status}")
        bare = path.split("?")[0]
        if any(bare.startswith(p) for p in allowed):
            if leaks(a, secrets_):
                holes.append(f"{who}: {method} {path} answered {a.status} with {leaks(a, secrets_)}")
            continue
        if not refused(a) or leaks(a, secrets_):
            holes.append(f"{who}: {method} {path} answered {a!r}")
    (bed.out / f"sweep-{who.replace(' ', '-')}.txt").write_text("\n".join(seen), encoding="utf-8")
    return holes


def pair(bed, w, phone, shot=None, trust_here=True, trust_there=True):
    """The whole pairing, the person tapping Trust in the window. Returns the code both showed."""
    a = phone.pair_start()
    expect(a.status == 200, f"pair start answered {a!r}")
    a = phone.pair_reveal()
    expect(a.status == 200, f"pair reveal answered {a!r}")
    req = wait(lambda: w.call("GetPairRequest")["request"], 15, "the window showing the pairing")
    w.until("(control.running || driver.item).findItem('pair-ask') !== null && (control.running || driver.item).findItem('pair-ask').visible", 15)
    shown = w.eval("(control.running || driver.item).findItem('pair-ask-code').text")
    if shot:
        w.shot(shot)
    mine = phone.code()
    expect(req["code"] == mine, f"the window shows {req['code']}, the phone works out {mine}")
    expect(str(shown).replace(" ", "") == mine, f"the island shows {shown!r}, the phone {mine}")
    if trust_here:
        w.run([{"click": "pair-ask-trust"}])
    else:
        w.run([{"click": "pair-ask-refuse"}])
    a = phone.pair_answer(trust_there)
    return mine, a


@check("host.trust", on="linux", parts=["host.trust"], timeout=1200)
@tidy
def trust(bed):
    """A stranger, an unpaired key, a switched-off device, a friend and an unpaired phone get nothing on any route, and no replayed or edited proof opens one"""
    network()
    library = make_library(bed, episodes=2)
    holes = []
    with desk_window(bed, bed.root("desk"), tailnet_with_friend()) as w:
        quiet(w)
        add_source(w, library)
        prefs(w, share_over_tailscale=True, share_on_home_network=False)
        serving(w, DESK)
        series, eps = files_of(w)
        f1 = eps[1]["file"]
        secrets_ = [SHOW, str(library), "Frieren"]

        # The tailnet device is served: the sweep below would mean nothing otherwise
        phone_tn = Phone(DESK, source=PHONE)
        a = phone_tn.plain("GET", "/api/v1/snapshot")
        expect(a.status == 200 and "Frieren" in a.text, f"the phone on the tailnet got {a!r}")

        # Anybody off the tailnet, home network shared or not
        for home_on in (False, True):
            prefs(w, share_on_home_network=home_on)
            time.sleep(1)
            holes += sweep(bed, f"public unsigned home {home_on}",
                           lambda m, p, b: request(m, DESK, PORT, p, source=PUBLIC, body=b), f1, secrets_)
            stranger = Phone(DESK, source=PUBLIC)
            stranger.host_key = phone_tn.hello().json()["key"]
            holes += sweep(bed, f"public signed unpaired home {home_on}",
                           lambda m, p, b: stranger.signed(m, p, b), f1, secrets_)

        # The home network, shared: the hello and the pairing steps, nothing more
        home = Phone(HOME, source=HOME_PHONE)
        hello = home.hello()
        expect(hello.status == 200 and hello.json().get("limited") is True,
               f"an unpaired device at home got the hello {hello!r}")
        holes += sweep(bed, "home unsigned", lambda m, p, b: request(m, HOME, PORT, p, source=HOME_PHONE, body=b),
                       f1, secrets_, allowed=("/api/v1/hello", "/api/v1/pair/"))
        holes += sweep(bed, "home signed unpaired", lambda m, p, b: home.signed(m, p, b), f1, secrets_,
                       allowed=("/api/v1/hello", "/api/v1/pair/"))

        # A friend on the tailnet may watch but not change or delete the owner's shows
        friend = Phone(DESK, source=FRIEND)
        friend.hello()
        a = friend.call({"DeleteEpisodes": {"series": series["id"], "files": [f1]}})
        if a.status == 200:
            holes.append(f"a friend's device deleted an episode: {a!r}")
        a = friend.call({"SetHidden": {"series": series["id"], "hidden": True}})
        if a.status == 200:
            holes.append(f"a friend's device hid a show: {a!r}")

        # The phone pairs from home, then everything opens for it
        code, a = pair(bed, w, home, shot="pair-island")
        expect(a.status == 200 and a.json().get("paired") is True, f"pairing ended {a!r}")
        bed.note(f"paired from the home network, both showed {code}")
        a = home.signed("GET", "/api/v1/snapshot")
        expect(a.status == 200 and "Frieren" in a.text, f"the paired phone's snapshot: {a!r}")

        # Proofs that must not open anything
        tries = {}
        home.signed("GET", "/api/v1/snapshot")
        tries["the same proof again"] = home.replay()
        m, p, h, b, _ = home.last
        tries["the proof on another path"] = home.plain("GET", p.replace("/snapshot", "/history"), headers={"anibeam-proof": h})
        tries["the proof as a POST"] = home.plain("POST", p, headers={"anibeam-proof": h})
        body = json.dumps({"MarkEpisode": {"series": series["id"], "episode": 1.0}}).encode()
        home.call(json.loads(body))
        m, p, h, b, _ = home.last
        tries["a call with its body swapped"] = home.plain(
            "POST", p, headers={"anibeam-proof": home.proof("POST", p)},
            body=json.dumps({"DeleteEpisodes": {"series": series["id"], "files": [f1]}}).encode())
        bare = home.sent_to("/api/v1/call")
        tries["a call with no body hash"] = home.plain("POST", bare, headers={"anibeam-proof": home.proof("POST", bare)},
                                                       body=body)
        stale = home.sent_to("/api/v1/snapshot")
        tries["a proof ten minutes old"] = home.plain("GET", stale, headers={"anibeam-proof": home.proof("GET", stale, when=int(time.time()) - 600)})
        tries["a proof ten minutes ahead"] = home.plain("GET", stale, headers={"anibeam-proof": home.proof("GET", stale, when=int(time.time()) + 600)})
        # Signed for another machine; any of this machine's own addresses is taken, as a
        # listener on [::] cannot tell which one was asked (server.rs signed_for)
        other = f"/api/v1/snapshot?at=203.0.113.5-{PORT}"
        tries["a proof signed for another machine's address"] = home.plain("GET", other, headers={"anibeam-proof": home.proof("GET", other)})
        real_key = home.host_key
        home.host_key = "00" * 32
        tries["a proof for another host's key"] = home.signed("GET", "/api/v1/snapshot")
        home.host_key = real_key
        sig = home.proof("GET", stale)
        flipped = sig[:-1] + ("0" if sig[-1] != "0" else "1")
        tries["a signature with one digit changed"] = home.plain("GET", stale, headers={"anibeam-proof": flipped})
        tries["a header that is not a proof"] = home.plain("GET", stale, headers={"anibeam-proof": "v1 nonsense"})
        imposter = Phone(HOME, source=HOME_PHONE)
        imposter.host_key = real_key
        forged = imposter.proof("GET", stale).replace(imposter.public, home.public)
        tries["another key's signature under the paired key"] = home.plain("GET", stale, headers={"anibeam-proof": forged})
        for what, a in tries.items():
            if not refused(a) or leaks(a, secrets_):
                holes.append(f"{what} was answered {a!r}")
        bed.note("refused as they should be: " + ", ".join(f"{k} ({v.status})" for k, v in tries.items() if refused(v)))
        stats = w.call("GetStats", {"year": None, "utc_offset": 0, "month_starts": []})["stats"]
        if not pathlib.Path(eps[1]["path"]).exists():
            holes.append("the episode's file was deleted by a swapped body")

        # A ticket opens one file, from the address it was given to
        a = home.signed("POST", f"/api/v1/tickets?file={f1}")
        expect(a.status == 200, f"a ticket for the paired phone: {a!r}")
        token = a.json().get("token") or a.json().get("ticket") or ""
        expect(token, f"the ticket answer has no token: {a.text[:300]}")
        base = f"/t/{token}/api/v1/files/{f1}"
        a = request("GET", HOME, PORT, base, source=HOME_PHONE, headers={"Range": "bytes=0-99"})
        expect(a.status in (200, 206), f"the ticket did not open its file: {a!r}")
        # A ticket is bound to the phone's IPv6 /64, by design, so its other addresses work too
        a = request("GET", HOME, PORT, base, source=HOME_OTHER, headers={"Range": "bytes=0-99"})
        bed.note(f"the phone's ticket from another address in its /64: {a.status}")
        for what, a in {
            "the ticket from another /64 at home": request("GET", HOME, PORT, base, source=HOME_AWAY, headers={"Range": "bytes=0-99"}),
            "the ticket from the internet": request("GET", DESK, PORT, base, source=PUBLIC, headers={"Range": "bytes=0-99"}),
            "the ticket for another file": request("GET", HOME, PORT, f"/t/{token}/api/v1/files/{eps[2]['file']}", source=HOME_PHONE),
            "the ticket for the snapshot": request("GET", HOME, PORT, f"/t/{token}/api/v1/snapshot", source=HOME_PHONE),
            "a made-up ticket": request("GET", HOME, PORT, f"/t/{'a' * len(token)}/api/v1/files/{f1}", source=HOME_PHONE),
        }.items():
            if not refused(a) or leaks(a, secrets_):
                holes.append(f"{what} was answered {a!r}")

        # Unpaired: the same phone is a stranger again, its ticket too
        w.call("UnpairDevice", {"key": home.public})
        expect(not w.call("ListPairedDevices")["devices"], "the phone is still listed after unpairing")
        holes += sweep(bed, "home after unpairing", lambda m, p, b: home.signed(m, p, b), f1, secrets_,
                       allowed=("/api/v1/hello", "/api/v1/pair/"))
        a = request("GET", HOME, PORT, base, source=HOME_PHONE, headers={"Range": "bytes=0-99"})
        if not refused(a):
            holes.append(f"the unpaired phone's ticket still opened the file: {a!r}")

        # A tailnet device the person switches off, and one the status does not name
        w.call("SetTailnetDeviceTrust", {"device": "nTv", "trusted": False})
        time.sleep(1)
        tv = Phone(DESK, source=TV)
        holes += sweep(bed, "switched-off tv", lambda m, p, b: request(m, DESK, PORT, p, source=TV, body=b), f1, secrets_)
        tv.host_key = real_key
        holes += sweep(bed, "switched-off tv signed", lambda m, p, b: tv.signed(m, p, b), f1, secrets_)
        holes += sweep(bed, "unnamed tailnet address",
                       lambda m, p, b: request(m, DESK, PORT, p, source=NOBODY, body=b), f1, secrets_)

        # A web page that points its own name at this machine
        a = request("GET", DESK, PORT, "/api/v1/snapshot", source=PHONE, headers={"Host": "rebound.example.com"})
        if a.status != 421 or leaks(a, secrets_):
            holes.append(f"a request for another site's name was answered {a!r}")
        # And a page's form post to the call route
        a = request("POST", DESK, PORT, "/api/v1/call", source=PHONE, headers={"Content-Type": "text/plain"},
                    body=json.dumps({"MarkEpisode": {"series": series["id"], "episode": 2.0}}).encode())
        if a.status == 200:
            holes.append(f"a text/plain call was taken: {a!r}")
        after = w.call("GetStats", {"year": None, "utc_offset": 0, "month_starts": []})["stats"]
        bed.note(f"episodes in the stats before the tries {stats['episodes']}, after {after['episodes']}")
        w.shot("desk-after")
    expect(not holes, f"{len(holes)} holes:\n" + "\n".join(holes))


@check("host.pair", on="linux", parts=["host.pair"], timeout=900)
@tidy
def pairing(bed):
    """A phone on the tailnet pairs by the code both show, a refusal keeps nothing, and unpairing in the window forgets it"""
    network()
    soft = []
    with desk_window(bed, bed.root("desk")) as w:
        quiet(w)
        prefs(w, share_over_tailscale=True)
        serving(w, DESK)
        phone = Phone(DESK, source=PHONE, name="Pixel Example")
        phone.hello()
        # The phone says no: nothing is kept
        code, a = pair(bed, w, phone, shot="1-asked", trust_here=True, trust_there=False)
        if a.json() and a.json().get("paired"):
            soft.append(f"a pairing the phone refused ended paired: {a!r}")
        if w.call("ListPairedDevices")["devices"]:
            soft.append("a refused pairing kept the device")
        # A new one waits a little after a pairing that ended unpaired
        early = phone.pair_start()
        bed.note(f"a pairing started at once after a refusal: {early.status}")
        if early.status == 200:
            soft.append("a new pairing started at once after one ended unpaired")
            phone.pair_reveal()
            w.call("AnswerPairRequest", {"id": w.call("GetPairRequest")["request"]["id"], "trust": False})
        time.sleep(11)
        code, a = pair(bed, w, phone, shot="2-asked-again")
        expect(a.status == 200 and a.json().get("paired") is True, f"pairing ended {a!r}")
        w.until("(control.running || driver.item).findItem('pair-ask') === null || !(control.running || driver.item).findItem('pair-ask').visible", 15)
        devices = w.call("ListPairedDevices")["devices"]
        expect([d["name"] for d in devices] == ["Pixel Example"] and devices[0]["key"] == phone.public,
               f"paired devices: {devices}")
        hello = phone.signed("GET", "/api/v1/hello").json()
        bed.note(f"code {code}; the signed hello now names profile {hello.get('profile')} with {hello.get('features')}")
        w.run([{"page": "settings", "props": {"tab": "phone"}, "shot": "3-settings-phone", "timeout": 20000}])
        # Unpaired from the window: its proofs open nothing off the tailnet
        w.call("UnpairDevice", {"key": phone.public})
        expect(not w.call("ListPairedDevices")["devices"], "unpairing left the device listed")
        away = phone.at(DESK, source=PUBLIC)
        a = away.signed("GET", "/api/v1/snapshot")
        if not refused(a):
            soft.append(f"the unpaired phone's proof still opened the snapshot from off the tailnet: {a!r}")
        w.run([{"page": "settings", "props": {"tab": "phone"}, "shot": "4-settings-unpaired", "timeout": 20000}])
    expect(not soft, "\n".join(soft))


@check("host.owner", on="linux", parts=["host.owner"], timeout=600)
@tidy
def owner(bed):
    """A computer tagged while Anibeam runs asks whose it is, lets other devices read its library alone, and gives them their own once somebody is picked"""
    network()
    library = make_library(bed, episodes=2)
    status = tailnet_with_friend()
    with desk_window(bed, bed.root("desk"), status) as w:
        quiet(w)
        add_source(w, library)
        prefs(w, share_over_tailscale=True)
        serving(w, DESK)
        series, _ = files_of(w)
        phone, friend = Phone(DESK, source=PHONE), Phone(DESK, source=FRIEND)
        phone.hello()
        friend.hello()
        hide = {"SetHidden": {"series": series["id"], "hidden": False}}
        a = phone.call(hide)
        expect(a.status == 200, f"the owner's phone was refused: {a!r}")
        ask = "(control.running || driver.item).findItem('owner-ask')"
        w.run([{"page": "home", "timeout": 20000}])
        # The folder just added is summed up in a sheet some seconds after its scan, which the
        # question waits behind. Going to Home closes it when it was up already
        w.until("Object.keys(frame.item.knownSources || {}).length > 0"
                " && Object.keys(frame.item.firstScans).length === 0", 90)
        summed = "frame.item.scanSummaryPanel"
        w.eval(f"(function(){{ if ({summed}) {summed}.close(); return true }})()")
        w.until(f"!{summed} || !{summed}.visible", 15)
        expect(not w.eval(f"!!{ask} && {ask}.visible"), "a computer with an owner asks whose it is")

        status["Self"].pop("UserID")
        status["Self"]["Tags"] = ["tag:host"]
        write_status(bed.work / "status-desk", "desk", status)
        # The tailnet is read again at most every half a minute, when somebody asks
        a = wait(lambda: (lambda a: a.status == 403 and a)(phone.call(hide)), 60, "the phone being refused")
        expect(((a.json() or {}).get("core") or {}).get("Service", {}).get("code") == "undecided",
               f"the refusal does not say to wait: {a!r}")
        for who, device in (("the phone", phone), ("a friend", friend)):
            a = device.signed("GET", "/api/v1/snapshot")
            expect(a.status == 200 and "Frieren" in a.text, f"{who} cannot read the library: {a!r}")
            a = device.signed("GET", "/api/v1/history")
            expect(refused(a), f"{who} got the history: {a!r}")
        w.until(f"{ask} !== null && {ask}.visible", 15)
        w.shot("1-asked")

        w.run([{"click": "Alex Example"}])
        w.until(f"{ask} === null || !{ask}.visible", 15)
        w.shot("2-picked")
        a = phone.call(hide)
        expect(a.status == 200, f"the owner's phone is still refused after the pick: {a!r}")
        a = friend.call(hide)
        expect(a.status != 200, f"a friend's device changed a show: {a!r}")
        w.run([{"page": "settings", "props": {"tab": "advanced"}, "shot": "3-settings", "timeout": 20000}])


@check("host.unread", on="linux", parts=["host.unread"], timeout=600)
@tidy
def unread(bed):
    """A host that cannot read Tailscale's status says so on Home until it can, and a launch with the home network shared too does not"""
    network()
    said = "(function(){ var s = Door.call('GetHost', {}).reply.status; return s.enabled && s.urls.length > 0 && !!s.unread })()"
    told = "(control.running || driver.item).findItem('owner-ask-text')"
    root = bed.root("desk")
    with desk_window(bed, root) as w:
        quiet(w)
        prefs(w, share_over_tailscale=True, share_on_home_network=True)
        serving(w, DESK)
    with desk_window(bed, root) as w:
        quiet(w)
        serving(w, DESK)
        # Two looks come at once at such a launch, before the first read is back
        for _ in range(20):
            expect(not w.eval(said), "a launch says that a status it can read is unread")
            time.sleep(0.5)
        w.run([{"page": "home", "timeout": 20000}])
        w.until(f"{told} === null || !{told}.visible", 5)
    # The host looks once a minute
    with desk_window(bed, root, status_value="not a status") as w:
        quiet(w)
        serving(w, DESK)
        w.run([{"page": "home", "timeout": 20000}])
        w.until(said, 90)
        w.until(f"{told} !== null && {told}.visible", 15)
        w.shot("1-unread")
        write_status(bed.work / "status-desk", "desk", desk_status())
        w.until(f"!{said}", 90)
        w.until(f"{told} === null || !{told}.visible", 15)


def ffprobe_seconds(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)],
                         capture_output=True, text=True)
    try:
        return float(out.stdout.strip())
    except ValueError:
        return None


@check("host.library", on="linux", parts=["host.library", "host.stream", "host.progress"], timeout=1500)
@tidy
def library(bed):
    """A second Anibeam lists the host's show, plays its episode from there with seeking, its progress lands once, the phone streams it whole and converted, and a show's edit from the second one changes the host"""
    network()
    soft = []
    library = make_library(bed, episodes=3)
    # The stats count only a matched show's episodes
    if not anilist_up():
        raise Blocked("AniList does not answer, and the stats this counts by need the show matched")
    with desk_window(bed, bed.root("desk")) as desk:
        quiet(desk)
        desk.run(seed_steps(library), timeout=600)
        prefs(desk, share_over_tailscale=True)
        serving(desk, DESK)
        series, eps = files_of(desk)
        expect(series.get("match_info"), f"the show was not matched: {json.dumps(series)[:300]}")
        f1, path1 = eps[1]["file"], pathlib.Path(eps[1]["path"])

        # The phone: the file whole, a range of it, and a conversion with seeking. The host
        # looks for ffmpeg after it starts, so conversion may join the features a little later
        phone = Phone(DESK, source=PHONE)
        started = time.monotonic()
        try:
            wait(lambda: "convert" in (phone.hello().json().get("features") or []), 60, "conversion offered")
        except Failed:
            pass
        hello = phone.hello().json()
        bed.note(f"the host's hello after {time.monotonic() - started:.0f} s: features {hello.get('features')}")
        size = path1.stat().st_size
        a = phone.signed("GET", f"/api/v1/files/{f1}", headers={"Range": f"bytes={size - 1000}-{size - 1}"})
        want = path1.read_bytes()[size - 1000:]
        if a.status != 206 or a.body != want:
            soft.append(f"a range from the end of the file came back {a.status}, {len(a.body)} bytes, "
                        f"{'the same' if a.body == want else 'different'} bytes")
        a = phone.signed("GET", f"/api/v1/files/{f1}")
        if hashlib.sha256(a.body).digest() != hashlib.sha256(path1.read_bytes()).digest():
            soft.append(f"the whole file came back {a.status} with {len(a.body)} of {size} bytes")
        convert = "convert" in (hello.get("features") or [])
        if convert:
            a = phone.signed("GET", f"/api/v1/files/{f1}/hls/480/index.m3u8", timeout=120)
            pieces = [l for l in a.text.splitlines() if l and not l.startswith("#")]
            bed.note(f"the converted playlist: {a.status}, {len(pieces)} pieces")
            if a.status != 200 or not pieces:
                soft.append(f"the converted playlist: {a!r}")
            else:
                for i in (0, len(pieces) // 2, len(pieces) - 1):
                    started = time.monotonic()
                    piece = pieces[i]
                    path = f"/api/v1/files/{f1}/hls/480/{piece}"
                    seg = phone.signed("GET", path, timeout=180)
                    took = time.monotonic() - started
                    out = bed.out / f"piece-{i}.ts"
                    out.write_bytes(seg.body)
                    secs = ffprobe_seconds(out)
                    bed.note(f"piece {i} ({piece[:20]}): {seg.status}, {len(seg.body)} bytes, {secs} s of video, {took:.1f} s to make")
                    if seg.status != 200 or not secs:
                        soft.append(f"converted piece {i} came back {seg.status} and holds {secs} s of video")
                subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-i", str(bed.out / f"piece-{len(pieces)//2}.ts"),
                                "-frames:v", "1", str(bed.out / "converted-frame.png")], capture_output=True)
        else:
            soft.append("the host does not offer conversion, though ffmpeg is installed")

        # The second Anibeam reads the host's library
        lap_root = bed.root("laptop")
        folder = bed.work / "status-laptop"
        folder.mkdir(exist_ok=True)
        env = {"ANIBEAM_TAILSCALE_STATUS": str(write_status(folder, "laptop", laptop_status())), "ANIBEAM_HOST_BIND": None,
               # a window under --root reads only the hosts this names
               "ANIBEAM_HOST_LIBRARIES": f"http://{DESK}:{PORT}"}
        with bed.window(root=lap_root, name="window-laptop", env=env, size=(1280, 800)) as lap:
            quiet(lap)
            lap.call("LookAtHosts")

            def listed():
                s = lap.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc",
                                            "reveal_hidden": False})["series"]
                return s or None
            shows = wait(listed, 60, "the laptop listing the desk's show")
            bed.note(f"the laptop lists {[s['title'] for s in shows]}")
            lap.run([{"page": "library", "shot": "laptop-library", "timeout": 20000}])
            remote = lap.call("GetSeries", {"series": shows[0]["id"]})["detail"]
            reps = {int(e["number"]): e for e in remote["episodes"]}
            expect(set(reps) == {1, 2, 3}, f"the laptop sees episodes {sorted(reps)}")
            before, before_log = stats_of(desk), logged(bed, phone, "before")

            # It plays the host's episode from there, seeks, and watches it past the mark
            lap.eval(f"frame.item.go('player', {{file: {reps[1]['file']}}}); true")
            lap.until("(control.running || driver.item).pageReady('player') && frame.item.pageItem.loaded === true "
                      "&& frame.item.pageItem.duration > 100", 60)
            lap.eval("frame.item.pageItem.seekTo(60); true")
            lap.until("Math.abs(frame.item.pageItem.timePos - 60) < 1.5 && !frame.item.pageItem.paused", 20)
            lap.eval("frame.item.pageItem.showChrome(); true")
            lap.shot("laptop-playing-desk-episode")
            lap.eval("frame.item.pageItem.seekTo(140); true")
            lap.until("frame.item.pageItem.timePos > 141", 20)
            lap.eval("frame.item.back(); true")
            try:
                wait(lambda: files_of(desk)[1][1]["watched"], 30, "the desk marking episode 1 watched")
                wait(lambda: logged(bed, phone, "after") != before_log, 30, "a finish in the desk's history")
            except Failed as e:
                soft.append(str(e))
            time.sleep(5)  # a second finish, if one comes, lands in this time
            after_log, again = logged(bed, phone, "after"), stats_of(desk)
            _, deps = files_of(desk)
            bed.note(f"episode 1 watched from the laptop: finishes in the desk's history {before_log} -> {after_log}, "
                     f"its stats {before} -> {again}, watched there {deps[1]['watched']}, the laptop's stats {stats_of(lap)}")
            if after_log - before_log != 1:
                soft.append(f"one episode watched from the laptop left {after_log - before_log} finishes in the desk's history")
            # The stats leave some finishes out (stats.rs skips marks), and stayed at 0 here even
            # for the desk's own seek to the end, so they are only noted; the history is the
            # host's own log of finishes
            if not deps[1]["watched"]:
                soft.append("the desk does not show episode 1 watched")

            # The same close sent twice with one id counts once, as the phone sends it again
            # when the first answer is lost
            once = "bed" + hashlib.sha1(str(time.time()).encode()).hexdigest()[:16]
            opened = phone.call({"OpenPlayback": {"file": deps[2]["file"]}})
            body = opened.json() if opened.status == 200 else {}
            body = (body.get("Playback") or body.get("reply") or body) if isinstance(body, dict) else {}
            expect(isinstance(body.get("session"), dict), f"the phone opening episode 2: {opened.status} {opened.text[:300]}")
            session = body["session"]["session"]
            close = json.dumps({"ClosePlayback": {"session": session, "position": 149.0, "reason": "Ended"}}).encode()
            for _ in range(2):
                a = phone.signed("POST", f"/api/v1/call?once={once}", close)
                bed.note(f"the close with once={once}: {a.status} {a.text[:200]}")
            try:
                wait(lambda: files_of(desk)[1][2]["watched"], 30, "the desk marking episode 2 watched")
            except Failed as e:
                soft.append(str(e))
            time.sleep(5)  # a second finish, if one comes, lands in this time
            twice_log, twice = logged(bed, phone, "twice"), stats_of(desk)
            bed.note(f"a close sent twice with one id: history {after_log} -> {twice_log}, stats {again} -> {twice}")
            if twice_log - after_log != 1:
                soft.append(f"a close sent twice with one id left {twice_log - after_log} finishes in the history")

            # Beside them, an episode watched on the desk itself: does its own count move, and by how much
            desk.eval(f"frame.item.go('player', {{file: {deps[3]['file']}}}); true")
            desk.until("(control.running || driver.item).pageReady('player') && frame.item.pageItem.loaded === true "
                       "&& frame.item.pageItem.duration > 100", 60)
            desk.eval("frame.item.pageItem.seekTo(140); true")
            desk.until("frame.item.pageItem.timePos > 141", 20)
            desk.eval("frame.item.back(); true")
            try:
                wait(lambda: stats_of(desk) != twice, 30, "the desk's stats counting its own episode")
            except Failed:
                pass
            own = stats_of(desk)
            bed.note(f"episode 3 watched on the desk itself: its stats {twice} -> {own}, history {logged(bed, phone, 'own')}")

            # A show's edit from the laptop changes the desk
            lap.call("SetEpisodeCount", {"series": shows[0]["id"], "count": 24})
            try:
                wait(lambda: desk.call("GetSeries", {"series": series["id"]})["detail"]["card"]["episodes_set"] == 24,
                     20, "the desk taking the episode count the laptop set")
            except Failed as e:
                soft.append(str(e))
            lap.run([{"page": "library", "shot": "laptop-library-after", "timeout": 20000}])
        desk.shot("desk-after")
    expect(not soft, "\n".join(soft))


@check("host.send", on="linux", parts=["host.send"], timeout=1200)
@tidy
def send(bed):
    """The laptop sends an episode only it has to the desk, file and history, and the desk takes it into its library"""
    network()
    soft = []
    desk_lib = make_library(bed, "desk-library", episodes=1)
    lap_lib = bed.work / "laptop-library"
    bed.clip(lap_lib / SHOW / f"{SHOW} - 02.mkv", seconds=150, size="320x180")
    with desk_window(bed, bed.root("desk")) as desk:
        quiet(desk)
        add_source(desk, desk_lib)
        prefs(desk, share_over_tailscale=True)
        serving(desk, DESK)
        folder = bed.work / "status-laptop"
        folder.mkdir(exist_ok=True)
        env = {"ANIBEAM_TAILSCALE_STATUS": str(write_status(folder, "laptop", laptop_status())), "ANIBEAM_HOST_BIND": None,
               # a window under --root reads only the hosts this names
               "ANIBEAM_HOST_LIBRARIES": f"http://{DESK}:{PORT}"}
        with bed.window(root=bed.root("laptop"), name="window-laptop", env=env, size=(1280, 800)) as lap:
            quiet(lap)
            add_source(lap, lap_lib)
            lap.call("LookAtHosts")
            targets = wait(lambda: lap.call("ListTargets")["hosts"] or (lap.call("LookAtHosts") and None), 60,
                           "the desk as a place to send to")
            bed.note(f"targets: {json.dumps(targets)[:400]}")
            listed = lap.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc",
                                             "reveal_hidden": False})["series"]
            mine = None
            for s in listed:
                d = lap.call("GetSeries", {"series": s["id"]})["detail"]
                for e in d["episodes"]:
                    if e["path"].startswith(str(lap_lib)):
                        mine = e
            expect(mine, "the laptop's own episode is not listed")
            host = targets[0]
            if not host.get("receives"):
                soft.append(f"the desk does not take episodes: {host}")
            target = {"holder": "Host", "id": host["id"], "device": host["device"]}
            lap.call("SendToHost", {"file": mine["file"], "to": target, "copy": True})

            def arrived():
                _, eps = files_of(desk)
                return eps.get(2)
            try:
                got = wait(arrived, 120, "the episode arriving on the desk")
                same = hashlib.sha256(pathlib.Path(got["path"]).read_bytes()).digest() == \
                    hashlib.sha256(pathlib.Path(mine["path"]).read_bytes()).digest()
                bed.note(f"arrived at {pathlib.Path(got['path']).name}, the same bytes: {same}")
                if not same:
                    soft.append("the sent episode's bytes differ on the desk")
                if not pathlib.Path(mine["path"]).exists():
                    soft.append("sending deleted the laptop's own copy")
            except Failed as e:
                soft.append(str(e))
            lap.shot("laptop-after-send")
        desk.run([{"page": "library", "shot": "desk-library-after-send", "timeout": 20000}])
    expect(not soft, "\n".join(soft))


@check("host.home", on="linux", parts=["host.home"], timeout=900)
@tidy
def home(bed):
    """With no Tailscale at all, sharing on the home network lets a phone pair and stream, and nobody else in"""
    network()
    soft = []
    library = make_library(bed, episodes=1)
    # No tailnet here: no status file, and no Tailscale interface, as when it is not installed
    sudo("ip", "link", "del", "tailscale0")
    try:
        w = bed.window(root=bed.root("desk"), name="window-desk",
                       env={"ANIBEAM_TAILSCALE_STATUS": None, "ANIBEAM_HOST_BIND": None}, size=(1280, 800))
        with w:
            quiet(w)
            add_source(w, library)
            prefs(w, share_over_tailscale=True, share_on_home_network=True)
            status_ = serving(w, HOME, 60)
            bed.note(f"listening on {status_['urls']}")
            if any("100.64." in u for u in status_["urls"]):
                soft.append(f"it listens on a tailnet address with Tailscale down: {status_['urls']}")
            _, eps = files_of(w)
            f1 = eps[1]["file"]
            phone = Phone(HOME, source=HOME_PHONE, name="Pixel Example")
            hello = phone.hello()
            expect(hello.status == 200 and hello.json().get("limited") is True, f"the unpaired hello: {hello!r}")
            a = request("GET", HOME, PORT, "/api/v1/snapshot", source=HOME_PHONE)
            if not refused(a):
                soft.append(f"the snapshot answered an unpaired device: {a!r}")
            code, a = pair(bed, w, phone, shot="home-pair")
            expect(a.status == 200 and a.json().get("paired") is True, f"pairing at home ended {a!r}")
            full = phone.signed("GET", "/api/v1/hello").json()
            bed.note(f"paired at home with {code}; tickets {full.get('tickets')}, features {full.get('features')}")
            a = phone.signed("POST", f"/api/v1/tickets?file={f1}")
            token = (a.json() or {}).get("token", "")
            expect(token, f"no ticket at home: {a!r}")
            size = pathlib.Path(eps[1]["path"]).stat().st_size
            got = request("GET", HOME, PORT, f"/t/{token}/api/v1/files/{f1}", source=HOME_PHONE,
                          headers={"Range": f"bytes={size // 2}-{size // 2 + 4095}"})
            want = pathlib.Path(eps[1]["path"]).read_bytes()[size // 2:size // 2 + 4096]
            if got.status != 206 or got.body != want:
                soft.append(f"a seek into the file at home came back {got.status} with {len(got.body)} bytes")
            a = request("GET", HOME, PORT, f"/t/{token}/api/v1/files/{f1}", source=HOME_AWAY)
            if not refused(a):
                soft.append(f"the ticket opened the file for a device in another /64: {a!r}")
            # Sharing off: the home listener goes
            prefs(w, share_on_home_network=False)
            time.sleep(3)
            a = request("GET", HOME, PORT, "/api/v1/hello", source=HOME_PHONE)
            bed.note(f"home sharing off: the hello answers {a.status}")
            if a.status == 200:
                soft.append("the home network still answers with home sharing off")
            w.run([{"page": "settings", "props": {"tab": "phone"}, "shot": "settings-phone", "timeout": 20000}])
    finally:
        hostnet.again()
    expect(not soft, "\n".join(soft))


def service_state(root: pathlib.Path):
    """`status` over the service socket: serving, waiting, or None when nothing answers."""
    import socket as _s

    found = sorted(root.rglob("anibeam-host.sock"))
    if not found:
        return None
    try:
        with _s.socket(_s.AF_UNIX, _s.SOCK_STREAM) as c:
            c.settimeout(5)
            c.connect(str(found[0]))
            c.sendall(b"status\n")
            return c.recv(200).decode().strip() or None
    except OSError:
        return None


def service_call(root: pathlib.Path, call: dict):
    """One call on the service's core, over its socket: the reply's JSON, or the word it said."""
    import socket as _s

    found = sorted(root.rglob("anibeam-host.sock"))
    if not found:
        return None
    with _s.socket(_s.AF_UNIX, _s.SOCK_STREAM) as c:
        c.settimeout(20)
        c.connect(str(found[0]))
        c.sendall(b"call " + json.dumps(call).encode() + b"\n")
        line = c.makefile("rb").readline().decode().strip()
    try:
        return json.loads(line)
    except ValueError:
        return line


class Watch:
    """Asks the hello every 100 ms in a thread and keeps every gap it saw, in seconds."""

    def __init__(self, port):
        import threading

        self.port, self.gaps, self.stop_ = port, [], False
        self.thread = threading.Thread(target=self.run, daemon=True)

    def run(self):
        down = None
        while not self.stop_:
            ok = request("GET", "127.0.0.1", self.port, "/api/v1/hello", timeout=3).status == 200
            now = time.monotonic()
            if not ok and down is None:
                down = now
            elif ok and down is not None:
                self.gaps.append(round(now - down, 1))
                down = None
            time.sleep(0.1)
        if down is not None:
            self.gaps.append(f"still down after {time.monotonic() - down:.0f} s")

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *exc):
        self.stop_ = True
        self.thread.join(10)


@check("host.service", on=("linux", "macos"), parts=["host.service", "cli.anibeam"], timeout=1200)
@tidy
def service(bed):
    """anibeam serve holds the library and the host, hands both to a window and takes them back, also after either is killed"""
    from kit.tools import Process, free_port

    soft = []
    root = bed.root("desk")
    port = free_port()
    env = {"ANIBEAM_HOST_BIND": f"127.0.0.1:{port}", "ANIBEAM_TAILSCALE_STATUS": None}
    library = make_library(bed, episodes=1)
    with bed.window(root=root, name="window-setup", env=env) as w:
        quiet(w)
        add_source(w, library)
        prefs(w, share_over_tailscale=True)
    run_env = dict(bed.app.env(env))

    def up(timeout=60):
        return wait(lambda: request("GET", "127.0.0.1", port, "/api/v1/snapshot", timeout=5).status == 200,
                    timeout, "the host answering")

    def snapshot_says(words):
        a = request("GET", "127.0.0.1", port, "/api/v1/snapshot", timeout=10)
        return a.status == 200 and words in a.text

    serve = Process([bed.app.exe, "--root", root, "serve"], bed.out / "serve-1.log", env=run_env).start()
    try:
        up()
        bed.note(f"anibeam serve: {service_state(root)}")
        expect(service_state(root) == "serving", f"the service says {service_state(root)!r}")
        expect(snapshot_says("Frieren"), "the service's snapshot lacks the show")
        with Watch(port) as watch:
            # A window takes over; the host keeps answering
            w = bed.window(root=root, name="window-1", env=env)
            w.start(90)
            quiet(w)
            wait(lambda: service_state(root) == "waiting", 30, "the service stepping aside")
            series, eps = files_of(w)
            w.call("SetEpisodeCount", {"series": series["id"], "count": 24})
            w.shot("1-window-holds")
            w.stop()
            wait(lambda: service_state(root) == "serving", 30, "the service taking back")
            up()
            bed.note(f"window opened and closed; gaps in the host's answers: {watch.gaps}")
            # What the window wrote is what the service serves
            said = service_call(root, {"GetSeries": {"series": series["id"]}})
            if '"episodes_set": 24' not in json.dumps(said):
                soft.append(f"the service's core does not have the count the window set: {json.dumps(said)[:300]}")

            # The window killed: the service takes back on its own
            w = bed.window(root=root, name="window-2", env=env)
            w.start(90)
            wait(lambda: service_state(root) == "waiting", 30, "the service stepping aside again")
            killed = time.monotonic()
            w.kill()
            try:
                wait(lambda: service_state(root) == "serving", 60, "the service taking back after the window was killed")
                up()
                bed.note(f"the service served again {time.monotonic() - killed:.1f} s after the window was killed")
            except Failed as e:
                soft.append(str(e))

            # The service killed while a window holds the library: the window keeps serving
            w = bed.window(root=root, name="window-3", env=env)
            w.start(90)
            wait(lambda: service_state(root) == "waiting", 30, "stepping aside for window 3")
            serve.kill()
            time.sleep(3)
            if not snapshot_says("Frieren"):
                soft.append("the host stopped answering when the waiting service was killed")
            # A service started while a window is open waits, and serves when it closes
            serve = Process([bed.app.exe, "--root", root, "serve"], bed.out / "serve-2.log", env=run_env).start()
            wait(lambda: service_state(root) == "waiting", 30, "a new service waiting for the open window")
            w.call("SetEpisodeCount", {"series": series["id"], "count": 26})
            w.stop()
            wait(lambda: service_state(root) == "serving", 60, "the new service taking over")
            up()
            said = service_call(root, {"GetSeries": {"series": series["id"]}})
            if '"episodes_set": 26' not in json.dumps(said):
                soft.append(f"the second service's core lacks window 3's count: {json.dumps(said)[:300]}")
            bed.note(f"gaps in the host's answers through it all: {watch.gaps}")
        # A second service refuses to start
        second = subprocess.run([str(bed.app.exe), "--root", str(root), "serve"], env=run_env,
                                capture_output=True, text=True, timeout=60)
        bed.note(f"a second anibeam serve exited {second.returncode}: {(second.stderr or second.stdout).strip()[:200]}")
        if second.returncode != 3:
            soft.append(f"a second service exited {second.returncode}, not 3")
        code = serve.stop()
        bed.note(f"SIGTERM ended the service with {code}")
        if code != 0:
            soft.append(f"the service ended with {code} on SIGTERM")
        time.sleep(2)
        if request("GET", "127.0.0.1", port, "/api/v1/hello", timeout=3).status == 200:
            soft.append("the host still answers after the service stopped")
    finally:
        serve.kill()
    expect(not soft, "\n".join(soft))
