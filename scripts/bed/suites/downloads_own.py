"""The person's own qBittorrent: the real qbittorrent-nox, headless, with a login, holding
torrents and a feed rule of the person's own before Anibeam ever opens. Anibeam is pointed at
it on the Settings page, downloads, rolls and follows through it, and must leave everything
it did not add exactly as it was."""

import json
import time

from kit import check, expect
from kit.dlbench import drive, FIRST_RUN, PAGE, Bench, episodes_js, files_under, js, keep, kept, run_kept, tag_js, watch_js
from kit.qbt import PASSWORD, USER, OwnClient
from kit.steps import call, until
from kit.torrents import sha256

MODE = "(driver.item || control.running).findItem('downloads-client-mode')"
# The pick, whether the tab holds unsaved edits, and what the core has saved, for a checkpoint
PICKED = (f"(function(){{ var m = {MODE}; var t = m; while (t && t.dirty === undefined) t = t.parent;"
          " var s = Door.call('GetDownloads', {}).reply.status.settings;"
          " return m.current + ' (unsaved ' + (t ? t.dirty : '?') + ', saved ' + s.torrent_mode + ')' })()")
# The tab once its settings are read: a pick before that is dropped (tab.draft is null)
TAB = [{"page": "settings", "props": {"tab": "downloads"}}, until(f"{MODE} !== null && {MODE}.current !== ''", 60), {"wait": 800}]


def focus_in(name) -> dict:
    """The keyboard is in the field named `name`; otherwise what has it and where the field is."""
    return {"eval": "(function(){ var d = (driver.item || control.running); var a = d.hostWindow.activeFocusItem;"
                    f" for (var p = a; p; p = p.parent) if (p.objectName === {js(name)}) return true;"
                    f" var f = d.findItem({js(name)}); var g = f ? f.mapToItem(null, 0, 0) : null;"
                    " return 'focus on ' + String(a) + (a && a.objectName ? ' ' + a.objectName : '') + '; the field at '"
                    " + (g ? Math.round(g.x) + ',' + Math.round(g.y) + ' ' + Math.round(f.width) + 'x' + Math.round(f.height) : 'nowhere')"
                    " + ' in a window ' + d.hostWindow.contentItem.height + ' high' })()", "expect": True}


def into(name) -> list:
    """A click on a field, and the keyboard in it. In a window with no window manager around it
    a click can leave the keyboard where it was; the field is then given it as a click would."""
    return [{"click": name},
            {"eval": "(function(){ var d = (driver.item || control.running); var a = d.hostWindow.activeFocusItem;"
                     f" for (var p = a; p; p = p.parent) if (p.objectName === {js(name)}) return 'clicked in';"
                     f" var f = d.findItem({js(name)}); var stack = [f]; while (stack.length) {{ var it = stack.pop();"
                     " if (it.cursorPosition !== undefined) { it.forceActiveFocus(); return 'given the keyboard after the click left it on ' + String(a) }"
                     " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return 'no text in it' })()", "as": "into"},
            focus_in(name)]


def field_js(spoken):
    return ("(function(){ var stack = [(driver.item || control.running).hostWindow.contentItem]; while (stack.length) {"
            " var it = stack.pop(); if (it.visible === false) continue;"
            f" if (it.accessibleName === {js(spoken)} && it.placeholder !== undefined) return it;"
            " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()")


def held(state: str) -> str:
    """Stopped or not. qBittorrent's own queue moves a seeding torrent between stalledUP,
    uploading and queuedUP as other torrents come and go; only a stop is a change."""
    if state.startswith(("paused", "stopped")):
        return "stopped"
    if state in ("error", "missingFiles"):
        return state
    return "running"


def snapshot(api, hashes) -> dict:
    """What the client holds of torrents Anibeam never added: everything Anibeam could change."""
    out = {}
    for t in api.torrents():
        if t["hash"] in hashes:
            files = [(f["name"], f["priority"], round(f["progress"], 3)) for f in api.files(t["hash"])]
            out[t["hash"]] = {"held": held(t["state"])} | {k: t.get(k) for k in ("name", "save_path", "tags", "category", "seq_dl",
                                                     "f_l_piece_prio", "progress", "amount_left", "up_limit", "dl_limit",
                                                     "ratio_limit", "auto_tmm")} | {"files": files}
    return out


@check("downloads.own", on="linux", parts=["downloads.own"], timeout=1800)
def own(bed):
    """The person's own qBittorrent is set up on the Settings page, and a download for a show in the library lands in it"""
    own_flow(bed, save_to=False)


@check("downloads.own.rolling", on="linux", parts=["downloads.own"], timeout=1800)
def own_rolling(bed):
    """With the save folder in the library, the person's own qBittorrent rolls, prunes and follows, and keeps its own torrents"""
    own_flow(bed, save_to=True)


def untouched(api, foreign, before, mine_file, mine_hash):
    after = snapshot(api, foreign)
    changed = {h: {k: (before[h][k], after.get(h, {}).get(k)) for k in before[h] if before[h][k] != after.get(h, {}).get(k)}
               for h in before}
    changed = {h: c for h, c in changed.items() if c}
    expect(not changed, f"BLOCKER: Anibeam changed torrents it never added: {json.dumps(changed)[:1500]}")
    expect(mine_file.exists() and sha256(mine_file) == mine_hash,
           "BLOCKER: the person's own episode 1, from their own torrent, was deleted or changed")


def own_flow(bed, save_to):
    # A window as the person opens it, with no --root: Anibeam keeps its hands off a client in
    # a sandbox, and this is about what it does when they are on
    with Bench(bed, natural=True) as b:
        client = OwnClient(bed.work / "person-qbt", bed.work / "person-downloads").start()
        try:
            api = client.api()
            bed.note(f"the person's qBittorrent is {api.call('app/version').decode(errors='replace')}")
            # What the person had: an episode they fetched into the library themselves, a
            # finished torrent elsewhere, one they stopped, and a feed rule of their own
            mine = b.release("[Sora] Mushishi - 01 [1080p]", add=False)
            other = b.release("Holiday clips", files=["beach.mkv", "harbour.mkv"], add=False)
            stopped = b.release("Garden timelapse", add=False)
            (b.library / "Mushishi").mkdir(parents=True, exist_ok=True)
            api.add_file("mine.torrent", mine.torrent.meta, (b.library / "Mushishi").as_posix())
            api.add_file("other.torrent", other.torrent.meta, client.save.as_posix(), tags="holiday", category="family")
            api.add_file("stopped.torrent", stopped.torrent.meta, client.save.as_posix(), stopped="true", paused="true")
            api.call("rss/addFeed", {"url": f"{b.feeds.base}/rss?q=Garden", "path": "Garden feed"})
            api.call("rss/setRule", {"ruleName": "My garden rule", "ruleDef": json.dumps(
                {"enabled": True, "mustContain": "Garden", "affectedFeeds": [f"{b.feeds.base}/rss?q=Garden"],
                 "savePath": client.save.as_posix()})})
            foreign = {mine.torrent.hash, other.torrent.hash, stopped.torrent.hash}
            api.wait(lambda: all((api.torrent(h) or {}).get("progress", 0) >= 1 for h in (mine.torrent.hash, other.torrent.hash)),
                     120, "the person's own torrents")
            before = snapshot(api, foreign)
            rules_before = api.rules()
            feeds_before = api.feeds()
            mine_file = b.library / "Mushishi" / mine.torrent.name
            mine_hash = sha256(mine_file)

            rel = {n: b.release(f"[Lumen] Mushishi - {n:02d} [1080p]") for n in (2, 3, 4, 5)}
            roll = {"big": True, "ahead": 2, "over": 3, "delete_watched": True, "keep_watched": 0}
            first = (
                FIRST_RUN + b.setup(connect=False)
                + [call("SetRollingSettings", {"rolling": roll}, "rolled")]
                # Settings' Save to, picked in a folder dialog no drive can reach
                + ([call("SetSaveFolder", {"folder": str(b.library)}, "saved_to"),
                    {"eval": "vars.saved_to.error ? JSON.stringify(vars.saved_to.error) : 'ok'", "expect": "ok"}] if save_to else [])
                + TAB
                + [{"click": "downloads-client-Existing"}, until(f"{MODE}.current === 'Existing'", 10),
                   # A pick has to stay picked while the person types the rest
                   {"wait": 5000}, {"shot": "own-00-picked"},
                   {"eval": PICKED, "as": "p5"}, keep("picked_5s", "vars.p5"),
                   {"wait": 10000}, {"eval": PICKED, "as": "p15"}, keep("picked_15s", "vars.p15"),
                   *into("downloads-client-url"),
                   {"eval": PICKED, "as": "pc"}, {"key": "Ctrl+A"}, {"eval": PICKED, "as": "pa"},
                   {"type": client.url}, {"wait": 800}, {"eval": PICKED, "as": "pt"},
                   {"eval": "'after 5 s: ' + vars.p5 + '; after 15 s: ' + vars.p15 + '; in the address field: ' + vars.pc"
                            " + '; after Ctrl+A: ' + vars.pa + '; with the address typed: ' + vars.pt", "as": "timeline"},
                   keep("timeline", "vars.timeline"),
                   {"eval": f"{MODE}.current === 'Existing' ? true : vars.timeline", "expect": True},
                   {"eval": tag_js(field_js("Username"), "bed-user"), "expect": True},
                   *into("bed-user"), {"key": "Ctrl+A"}, {"type": USER},
                   *into("downloads-client-password"), {"type": PASSWORD},
                   {"shot": "own-01-settings"}, {"click": "downloads-save"},
                   until("(function(){ var s = Door.call('GetDownloads', {}).reply.status; return s.torrent.connected && s.settings.torrent_mode === 'Existing' })()", 60),
                   {"wait": 1000}, {"shot": "own-02-connected"}, b.status()]
                + Bench.connect(60)
                + Bench.search("Mushishi")
                + [keep("found", f"{PAGE}.items.length"), {"shot": "own-03-found"},
                   {"click": "downloads-download"},
                   b.torrents_where("var want = " + json.dumps([rel[n].torrent.hash for n in (2, 3)])
                                    + "; return want.every(function(h) { return ts.some(function(t) { return t.hash === h && t.progress >= 1 }) })", 240),
                   keep("saved", f"{PAGE}.torrents.map(function(t) {{ return [t.name, t.save_path, t.progress] }})"), {"wait": 3000},
                   keep("library_then", episodes_js("Mushishi"))])
            then = (
                  [until(f"{episodes_js('Mushishi')}.length >= 3", 120),
                   keep("watch1", watch_js("Mushishi", 1)), keep("watch2", watch_js("Mushishi", 2)), keep("watch3", watch_js("Mushishi", 3)),
                   b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{rel[4].torrent.hash}' && t.progress >= 1 }})", 240),
                   b.torrents_where(f"return !ts.some(function(t) {{ return t.hash === '{rel[2].torrent.hash}' }})", 120),
                   {"wait": 8000}, keep("listed", f"{PAGE}.torrents.map(function(t) {{ return [t.name, t.state] }})"),
                   {"shot": "own-04-rolled"}])
            follow = (
                  [{"eval": f"{PAGE}.clearSearch(); true"}] + Bench.search("Mushishi")
                + [{"click": "downloads-subscribe"},
                   until(f"{PAGE}.acting === false && ({PAGE}.actionError !== '' || {PAGE}.rules.length > 1)", 60),
                   keep("action_error", f"{PAGE}.actionError"), {"wait": 3000},
                   keep("rules", f"{PAGE}.rules.map(function(r) {{ return r.name }})"),
                   {"eval": f"{PAGE}.clearSearch(); true"}, {"wait": 1500}, {"shot": "own-05-shows"}])
            with bed.window(name="own", env=b.env) as w:
                v = run_kept(w, first, 900)
                bed.note(f"saved to {v['saved']}; the library then had {v['library_then']}")
                untouched(api, foreign, before, mine_file, mine_hash)
                if not save_to:
                    # What a person sees after downloading two episodes of a show they have
                    count = 0
                    end = time.monotonic() + 120
                    while time.monotonic() < end and (count := len(w.eval(episodes_js("Mushishi")) or [])) < 3:
                        time.sleep(3)
                    w.shot("own-04-library")
                    expect(count >= 3, f"episodes 2 and 3 of Mushishi, a show in the library, were saved to "
                           f"{sorted({x[1] for x in v['saved'] if 'Lumen' in x[0]})}, outside it, and the library has {count} of its 3 episodes. "
                           "Download all sends DownloadReleases with no series (DownloadsPage.qml downloadTo), so show_folder (lib.rs) never puts them in the show's folder")
                    return
                v.update(run_kept(w, then, 1200))
                # The roll's prune, read before following can fetch anything again
                pruned = files_under(b.library)
                bed.note(f"after the roll the person's client holds {sorted(t['name'] for t in api.torrents())}; the library {sorted(pruned)}")
                v.update(run_kept(w, follow, 600))
                bed.note(f"after following the person's client holds {sorted(t['name'] for t in api.torrents())}")
            s = v["status"]["settings"]
            bed.note(f"Anibeam uses {s['torrent_mode']} at {s['torrent_url']} as {s['torrent_username']}; found {v['found']}")
            expect(s["torrent_mode"] == "Existing" and s["torrent_url"].rstrip("/") == client.url, f"saved settings: {s}")
            for n in (1, 2, 3):
                expect(v[f"watch{n}"] == "watched", f"episode {n} could not be played to its end: {v[f'watch{n}']}")
            bed.note(f"the page lists {v['listed']}; rules {v['rules']}; subscribing said {v['action_error']!r}")
            # Wait for the follow rule's first read to settle before comparing
            time.sleep(10)
            untouched(api, foreign, before, mine_file, mine_hash)
            rules_after = api.rules()
            expect("My garden rule" in rules_after and rules_after["My garden rule"] == rules_before["My garden rule"],
                   f"the person's own feed rule changed or went: {json.dumps(rules_after.get('My garden rule'))[:400]}")
            expect("Garden feed" in api.feeds() or "Garden feed" not in feeds_before, f"the person's own feed went: {list(api.feeds())}")
            got = files_under(b.library)
            for n in (3, 4):
                want = sha256(rel[n].torrent.path)
                expect([p for p, h in got.items() if h == want], f"episode {n} is not in the library: {sorted(got)}")
            expect(not [p for p, h in pruned.items() if h == sha256(rel[2].torrent.path)],
                   f"episode 2, downloaded by Anibeam and watched, left the client but stayed on disk: {sorted(pruned)}")
            expect(not [p for p, h in got.items() if h == sha256(rel[2].torrent.path)],
                   f"episode 2, pruned once watched, is back on disk after following the show: {sorted(got)}")
            expect(v["action_error"] == "" and len(v["rules"]) >= 2, f"following through the person's client: {v['action_error']!r}, rules {v['rules']}")
        finally:
            client.stop()
