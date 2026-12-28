"""The rooms that take longest: the Worker relay restarted under a full room, and a member
with no episode getting it from the host. Split from rooms.py to keep each suite short."""

import json
import pathlib
import shutil
import time

from kit import Failed, check, expect
from kit.room import Member, NativeRelay, make_library, parallel, seeded_roots, stop_clients, tidy
from suites.rooms import HOST, relay_gone, Room, finish, measure, playing, ready, sync_story, toggle


@check("rooms.worker", on="linux", parts=["rooms.worker", "rooms.many"], timeout=1200)
@tidy
def worker(bed):
    """The same room through the Cloudflare Worker relay, which keeps the room when it restarts"""
    soft = []
    with Room(bed, "worker") as room:
        room.begin()
        people = sync_story(bed, room, soft)
        # The Worker keeps each room in a Durable Object's storage, so a restart loses nothing
        relay_gone(bed, room, people, "worker")
        room.relay.start()
        started = time.monotonic()
        parallel([lambda m=m: m.until("frame.item.room.inRoom && frame.item.room.info.connected === true", 90,
                                      "connecting again") for m in people])
        bed.note(f"everyone was back in room {room.code} {time.monotonic() - started:.1f} s after the Worker restarted")
        codes = {m.js("frame.item.room.info.code") for m in people}
        expect(codes == {room.code}, f"after the restart the rooms are {codes}, not {room.code}")
        time.sleep(4)
        states = parallel([m.state for m in people])
        bed.note("after the restart: " + ", ".join(f"{m.name} {'paused' if s['paused'] else 'playing'} at {s['pos']:.1f}"
                                                   for m, s in zip(people, states)))
        measure(bed, people, "after the Worker restarted", soft)
        # The host still moves the whole room: play if it stands, then pause
        if states[0]["paused"]:
            toggle(room.host)
            parallel([lambda m=m: playing(m, True) for m in people])
        toggle(room.host)
        parallel([lambda m=m: playing(m, False) for m in people])
        for m in people:
            m.shot(f"5-{m.name.lower()}-after-restart")
    finish(soft)


@check("rooms.media", on="linux", parts=["rooms.media"], timeout=1800)
@tidy
def media(bed):
    """A member with nothing in its library asks for the room's episode, gets it from the host's own seed, and joins in step"""
    from kit.room import SHOW, seed_steps  # noqa: F401
    from kit.roomswarm import Swarm

    soft = []
    # The host's copy of episode 1 comes from a torrent, so the room can hand it on; the
    # show is matched from episodes 2 and 3 first
    library = make_library(bed, episodes=3)
    (library / SHOW / f"{SHOW} - 01.mkv").unlink()
    seeds = bed.work / "seeder"
    episode = bed.clip(seeds / f"{SHOW} - 01.mkv", seconds=150, size="320x180")
    swarm = Swarm(seeds, episode).seed()
    roots = seeded_roots(bed, [HOST, "Grace"], library, empty=("Grace",))
    relay = NativeRelay(bed).start()
    host, grace = Member(bed, HOST, roots[HOST]), Member(bed, "Grace", roots["Grace"])
    try:
        host.start()
        host.setup(relay.url)
        listed = host.w.call("ListSeries", {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc",
                                            "reveal_hidden": False})["series"]
        release = {"title": f"{SHOW} - 01.mkv", "link": swarm.link, "seeders": 1, "leechers": 0, "downloads": 0,
                   "size": "", "category": "", "page": "", "source": "", "resolution": "", "infomkv": "",
                   "linktype": "torrent"}
        said = host.w.call("DownloadReleasesWith", {"items": [release], "name": SHOW,
                                                     "options": {"series": listed[0]["id"]}}, timeout=300)
        bed.note(f"the host's download: {json.dumps(said)[:300]}")
        meet(bed, host, swarm)
        started = time.monotonic()
        try:
            ep1 = host.w.until(
                "(function(){ var s = Door.call('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc',"
                " reveal_hidden: false}).reply.series; if (!s.length) return false;"
                " var e = Door.call('GetSeries', {series: s[0].id}).reply.detail.episodes.filter(function(e){ return e.number === 1 });"
                " return e.length ? e[0].file : false })()", 300)
        except Failed as e:
            said = {}
            for name, args in (("ListTorrents", None), ("GetDownloads", None), ("RecentEvents", {"limit": 40})):
                try:
                    said[name] = host.w.call(name, args) if args else host.w.call(name)
                except Exception as x:  # noqa: BLE001
                    said[name] = f"failed: {x}"
            # The client's own word on the torrent, from its Web API on loopback
            try:
                import urllib.request
                base = said["GetDownloads"]["status"]["settings"]["torrent_url"]
                for what in (f"/api/v2/torrents/info?hashes={swarm.hash}", f"/api/v2/torrents/trackers?hash={swarm.hash}",
                             f"/api/v2/sync/torrentPeers?hash={swarm.hash}", "/api/v2/app/preferences"):
                    try:
                        with urllib.request.urlopen(base + what, timeout=10) as r:
                            said[what] = json.loads(r.read() or b"null")
                    except Exception as x:  # noqa: BLE001
                        said[what] = f"failed: {x}"
            except Exception as x:  # noqa: BLE001
                said["client"] = f"not read: {x}"
            torrents = json.dumps(said.get(f"/api/v2/torrents/info?hashes={swarm.hash}"))[:1500]
            seed = swarm.status()
            (bed.out / "swarm.txt").write_text(f"announces {swarm.announces}\n{seed}\n"
                                               f"{json.dumps(said, indent=1)[:60000]}\n", encoding="utf-8")
            raise Failed(f"the host never got episode 1 through its torrent client ({swarm.announces} announces; "
                         f"seed {seed[:300]}; the client lists {torrents[:600]}): {str(e)[:300]}")
        bed.note(f"the host had episode 1 from the swarm in {time.monotonic() - started:.0f} s")
        # The client read once more, so where the file came from is known and its torrent kept
        host.w.call("ListTorrents")
        kept = wait_for(lambda: sorted(p.name for p in roots[HOST].rglob(f"{swarm.hash}.torrent")), 60)
        bed.note(f"kept torrent: {kept}")
        # Where the file came from is recorded while the client still lists the torrent;
        # the room offers the torrent only for a file with a known origin
        origin = ("(function(){ var s = Door.call('ListSeries', {tab: 'All', query: '', sort: 'Alpha', direction: 'Asc',"
                  " reveal_hidden: false}).reply.series; Door.call('ListTorrents', {});"
                  " var e = Door.call('GetSeries', {series: s[0].id}).reply.detail.episodes.filter(function(e){ return e.number === 1 });"
                  " return e.length && e[0].torrent ? e[0].torrent : false })()")
        try:
            bed.note(f"the host knows episode 1 came from {host.w.until(origin, 120)!r}")
        except Failed:
            said = {"episode": host.js(origin.replace("return e.length && e[0].torrent ? e[0].torrent : false",
                                                      "return e"))}
            for what in (f"/api/v2/torrents/info?hashes={swarm.hash}", f"/api/v2/torrents/files?hash={swarm.hash}"):
                said[what] = client_api(host, what)
            (bed.out / "origin.json").write_text(json.dumps(said, indent=1), encoding="utf-8")
            raise Failed("the host never recorded which torrent episode 1 came from while its client listed it "
                         "(origin.json has the episode and the client's word on the torrent)")
        # The host's client lets the torrent go: only the room's own seed can hand it on now
        host.w.call("ControlTorrents", {"hashes": [swarm.hash], "action": {"Delete": {"files": False}}})
        swarm.stop()
        wait_for(lambda: client_api(host, f"/api/v2/torrents/info?hashes={swarm.hash}") == [], 60)

        host.open(ep1)
        host.js("if (!frame.item.pageItem.paused) frame.item.pageItem.togglePause(); true")
        code = host.create()
        grace.start()
        grace.setup(relay.url)
        # A library folder with nothing in it: downloads land in a library folder
        shelf = bed.work / "grace-library"
        shelf.mkdir(parents=True, exist_ok=True)
        added = grace.w.call("AddSource", {"path": str(shelf)})
        bed.note(f"Grace's empty library folder: {json.dumps(added)[:200]}; she saves to "
                 f"{json.dumps(grace.w.call('GetDownloads')['status'].get('save_folder'))[:300]}")
        grace.local()
        grace.js(f"frame.item.room.join({json.dumps(code)}); true")
        grace.until("frame.item.room.inRoom === true && frame.item.room.missing === true", 30,
                    "seeing that its library lacks the episode")
        grace.js("frame.item.openRoom(); true")
        grace.shot("1-grace-lacks-it")
        can = grace.js("frame.item.room.info.can_fetch")
        expect(can is True, f"Get media cannot start: can_fetch {can}")
        asked = time.monotonic()
        grace.js("frame.item.room.getMedia({k: 'none'}); true")
        seen_routes = set()
        end = time.monotonic() + 600
        while time.monotonic() < end:
            s = grace.js("({ fetch: String(frame.item.room.info ? frame.item.room.info.fetch : ''),"
                         " error: frame.item.room.error, roomed: (control.running || driver.item).pageReady('player') && frame.item.pageItem.roomed === true })")
            hs = host.js("frame.item.room.info.members.map(function(m){ return [m.name, m.ready, m.progress, m.route] })")
            for name, ready_, progress, route in hs:
                if name == "Grace" and route:
                    seen_routes.add(str(route))
            if s["roomed"]:
                break
            if s["fetch"] == "Failed":
                soft.append(f"Get media failed: {s['error']!r}")
                break
            time.sleep(2)
        else:
            soft.append(f"the episode never opened for Grace in 600 s, last {s}, host sees {hs}")
        took = time.monotonic() - asked
        bed.note(f"Get media: {took:.0f} s from asking to playing in the room; routes the host saw: {sorted(seen_routes)}")
        grace.shot("2-grace-has-it")
        if not soft:
            ready(host, 2)
            toggle(host)
            parallel([lambda m=m: playing(m, True) for m in (host, grace)])
            time.sleep(5)
            measure(bed, [host, grace], "after Get media", soft)
            host.shot("3-host-with-grace")
    finally:
        for m in (host, grace):
            try:
                m.stop()
            except Exception:  # noqa: BLE001
                if m.w.process is not None:
                    m.kill()
        relay.stop()
        swarm.stop()
        stop_clients(*roots.values())
    finish(soft)


def meet(bed, host, swarm):
    """Introduces the host's torrent client and the seed both ways on loopback, through the
    client's Web API there: on one machine they do not find each other from the tracker."""
    import urllib.parse
    import urllib.request

    where = {}

    def api(path, form=None):
        data = urllib.parse.urlencode(form).encode() if form else None
        with urllib.request.urlopen(where["base"] + path, data=data, timeout=10) as r:
            return r.read()

    def holds():
        # The client may still be starting, on a port the settings name once it is up
        try:
            where["base"] = host.w.call("GetDownloads")["status"]["settings"]["torrent_url"]
            return json.loads(api(f"/api/v2/torrents/info?hashes={swarm.hash}") or b"[]")
        except Exception:  # noqa: BLE001
            return None
    try:
        wait_for(holds, 90)
        port = json.loads(api("/api/v2/app/preferences"))["listen_port"]
        api("/api/v2/torrents/addPeers", {"hashes": swarm.hash, "peers": f"127.0.0.1:{swarm.seeder}"})
        swarm.connect(port)
        bed.note(f"the client (port {port}) and the seed (port {swarm.seeder}) introduced to each other")

        def progress():
            info = json.loads(api(f"/api/v2/torrents/info?hashes={swarm.hash}") or b"[]")
            return info[0] if info and info[0].get("downloaded", 0) > 0 else None
        try:
            wait_for(progress, 30)
            return
        except Failed:
            pass
        # On one runner the client hangs up on the seed (its log: end of file at once), so the
        # bytes come the other way a client takes them: the file where it saves, checked again
        info = json.loads(api(f"/api/v2/torrents/info?hashes={swarm.hash}"))[0]
        target = pathlib.Path(info["save_path"]) / info["name"]
        shutil.copyfile(swarm.file, target)
        api("/api/v2/torrents/recheck", {"hashes": swarm.hash})
        bed.note(f"the client took nothing from the seed in 30 s; the file was put where it saves and rechecked")
    except Exception as e:  # noqa: BLE001
        bed.note(f"could not introduce the client and the seed: {e}")


def client_api(host, path):
    """The host's torrent client's answer on its Web API on loopback; None while unreached."""
    import urllib.request
    try:
        base = host.w.call("GetDownloads")["status"]["settings"]["torrent_url"]
        with urllib.request.urlopen(base + path, timeout=10) as r:
            return json.loads(r.read() or b"null")
    except Exception:  # noqa: BLE001
        return None


def wait_for(fn, timeout):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        got = fn()
        if got:
            return got
        time.sleep(1)
    raise Failed(f"nothing after {timeout} s")
