"""AniList and MyAnimeList, signed in to as an invented person on stand-ins that answer under the
real names (kit/providers.py): every write the app sends is compared with what arrived."""

import datetime
import json

from kit import call, check, expect, jobs_done
from kit.providers import LIBRARY, StandIn, World, credentials_step
from suites.pages import seed

ALL = {"tab": "All", "query": "", "sort": "Alpha", "direction": "Asc", "reveal_hidden": False}


def today():
    d = datetime.datetime.now(datetime.timezone.utc).date()
    return {"year": d.year, "month": d.month, "day": d.day}


def mal_day(d):
    return f"{d['year']:04d}-{d['month']:02d}-{d['day']:02d}"


# Steps -----------------------------------------------------------------------------------------

def ids():
    """vars.ids: every library series by its title."""
    return {"eval": "(function(){ var o = {}; Door.call('ListSeries', %s).reply.series.forEach(function(s){"
                    " o[s.title] = s.id }); vars.ids = o; return o })()" % json.dumps(ALL), "as": "ids"}


def door(name, args_js, as_=None, ok=True):
    """A core call with its arguments as JS, so they can name vars.ids. With `ok` it must not
    answer an error."""
    step = {"eval": f"(function(){{ var r = Door.call({json.dumps(name)}, {args_js}); vars.last = r;"
                    f" return r.error ? {{error: r.error}} : true }})()"}
    if ok:
        step["expect"] = True
    if as_:
        step["as"] = as_
    return step


def sid(title):
    return f"vars.ids[{json.dumps(title)}]"


def play(title, number, seconds=15):
    """Plays an episode through the core's session rules, a second a tick, to past the mark line,
    as the player does: OpenPlayback, ReportChapters, Ticks, ClosePlayback."""
    js = (
        "(function(){ var d = Door.call('GetSeries', {series: %s}).reply.detail;"
        " var ep = d.episodes.filter(function(e){ return e.number === %d })[0];"
        " if (!ep) return 'no episode %d';"
        " var s = Door.call('OpenPlayback', {file: ep.file}).reply.session.session;"
        " Door.call('ReportChapters', {session: s, chapters: [], duration: %d});"
        " for (var p = 0; p < %d; p += 1) Door.call('Tick', {session: s, position: p, paused: false});"
        " var r = Door.call('ClosePlayback', {session: s, position: %d, reason: 'Ended'});"
        " return r.error ? r.error : true })()"
    ) % (sid(title), number, number, seconds, seconds, seconds - 1)
    return [{"eval": js, "expect": True}, jobs_done()]


def cards(as_="cards"):
    return {"eval": "(function(){ var o = {}; Door.call('ListSeries', %s).reply.series.forEach(function(s){"
                    " o[s.title] = {status: s.list_status, score: s.my_score, watched: s.watched} }); return o })()"
                    % json.dumps(ALL), "as": as_}


def trackers_state(as_="state"):
    return {"eval": "Door.call('GetTrackers', {}).reply.state", "as": as_}


def connected(tracker):
    key = tracker.lower()
    return {"until": f"Door.call('GetTrackers', {{}}).reply.state.{key}.connected === true", "timeout": 60000}


def sign_in(stand, tracker):
    return [credentials_step(tracker), *stand.sign_in(tracker), connected(tracker), jobs_done(240)]


def series_shot(title, name):
    return [
        {"eval": f"frame.item.go('series', {{id: {sid(title)}}}); true"},
        {"until": "driver.item.pageReady('series')", "timeout": 30000},
        {"wait": 1200},
        {"shot": name},
    ]


# Checking --------------------------------------------------------------------------------------

def subset(got: dict, want: dict) -> bool:
    return all(got.get(k) == v for k, v in want.items())


def compare(label, sent, wanted):
    """`sent` is every write the stand-in took, in order; `wanted` the writes a person's actions
    should have made: (fields that must match, fields that must be absent)."""
    lines = [f"{label}: {len(sent)} writes arrived, {len(wanted)} were due"]
    ok = len(sent) == len(wanted)
    for i, (want, absent) in enumerate(wanted):
        got = sent[i] if i < len(sent) else None
        good = got is not None and subset(got, want) and not any(k in got for k in absent)
        ok &= good
        lines.append(f"  {'ok ' if good else 'BAD'} wanted {want}{' without ' + str(absent) if absent else ''}"
                     f"\n      got {got}")
    for extra in sent[len(wanted):]:
        lines.append(f"  BAD extra {extra}")
    return ok, "\n".join(lines)


def no_leaks(stand):
    """Tokens go to the service that issued them and nowhere else."""
    bad = [f"{r['service']} {r['host']}{r['path']}" for r in stand.log
           if r.get("token") and ((r["token"].startswith("al-") and r["service"] != "anilist")
                                  or (r["token"].startswith("mal-") and r["service"] != "mal"))]
    expect(not bad, f"a tracker token went to another host: {bad[:5]}")
    expect(not stand.problems, "the stand-in saw the app break the providers' rules:\n" + "\n".join(stand.problems))


def matched(stand):
    searched = [r for r in stand.requests("anilist") if "Page" in r.get("ops", ())]
    expect(searched, "the app never asked the stand-in to match the library, so it did not reach it")


def starting_lists(w: World):
    w.put_anilist("Lantern Harbor", "CURRENT", progress=1, started={"year": 2026, "month": 12, "day": 1})
    w.put_anilist("Clockwork Meadow", "PLANNING")
    w.put_anilist("Salt and Static", "COMPLETED", progress=13, score=85, started={"year": 2024, "month": 1, "day": 4},
                  completed={"year": 2024, "month": 2, "day": 9})
    w.put_anilist("Quiet Orbit", "PLANNING")
    w.put_mal("Lantern Harbor", "watching", watched=1)
    w.put_mal("Clockwork Meadow", "plan_to_watch")
    w.put_mal("Salt and Static", "completed", watched=13, score=8)
    w.mal[w.show("Lantern Harbor").mal]["start_date"] = "2026-12-01"
    w.mal[w.show("Salt and Static").mal].update(start_date="2024-01-04", finish_date="2024-02-09")
    return w


NOTES = "Watched with Sam on the ferry."


def person_steps(tracker):
    """What the person does once signed in: watch, rate, note, change lists, start a rewatch."""
    return [
        ids(),
        cards("before"),
        door("MarkEpisode", f"{{series: {sid('Lantern Harbor')}, episode: 2}}"), jobs_done(),
        *play("Lantern Harbor", 3),
        door("SetScore", f"{{series: {sid('Lantern Harbor')}, score: 8.5}}"), jobs_done(),
        door("SetSeriesNotes", f"{{series: {sid('Lantern Harbor')}, notes: {json.dumps(NOTES)}}}"), jobs_done(),
        door("SetListStatus", f"{{series: {sid('Clockwork Meadow')}, status: 'Watching'}}"), jobs_done(),
        door("SetListStatus", f"{{series: {sid('Paper Comet')}, status: 'Completed'}}"), jobs_done(),
        door("StartRewatch", f"{{series: {sid('Salt and Static')}, episode: 1}}"), jobs_done(),
        *play("Salt and Static", 1),
        cards("after"),
        *series_shot("Lantern Harbor", f"{tracker.lower()}-series"),
        {"page": "settings", "props": {"tab": "tracking"}, "shot": f"{tracker.lower()}-connected", "timeout": 30000},
    ]


def anilist_wanted(d, shows):
    lantern, clock, salt, paper = (shows[t].id for t in ("Lantern Harbor", "Clockwork Meadow", "Salt and Static",
                                                         "Paper Comet"))
    return [
        ({"mediaId": lantern, "progress": 2, "status": "CURRENT"}, ("startedAt", "completedAt", "repeat")),
        ({"mediaId": lantern, "progress": 3, "status": "CURRENT"}, ("startedAt", "completedAt")),
        ({"mediaId": lantern, "scoreRaw": 85}, ("status",)),
        ({"mediaId": lantern, "notes": NOTES}, ()),
        ({"mediaId": clock, "status": "CURRENT", "startedAt": d}, ("completedAt",)),
        ({"mediaId": paper, "status": "COMPLETED", "progress": 1, "completedAt": d}, ()),
        ({"mediaId": salt, "status": "REPEATING", "progress": 0}, ("completedAt", "repeat")),
        ({"mediaId": salt, "status": "REPEATING", "progress": 1}, ("completedAt", "repeat", "startedAt")),
    ]


def mal_wanted(d, shows):
    lantern, clock, salt, paper = (shows[t].mal for t in ("Lantern Harbor", "Clockwork Meadow", "Salt and Static",
                                                          "Paper Comet"))
    day = mal_day(d)
    return [
        ({"_anime": lantern, "num_watched_episodes": "2", "status": "watching"}, ("start_date", "finish_date")),
        ({"_anime": lantern, "num_watched_episodes": "3", "status": "watching"}, ("start_date", "finish_date")),
        ({"_anime": lantern, "score": "9"}, ("status",)),
        ({"_anime": lantern, "comments": NOTES}, ()),
        ({"_anime": clock, "status": "watching", "is_rewatching": "false", "start_date": day}, ("finish_date",)),
        ({"_anime": paper, "status": "completed", "num_watched_episodes": "1", "finish_date": day}, ()),
        ({"_anime": salt, "is_rewatching": "true", "num_watched_episodes": "0"}, ("finish_date",)),
        ({"_anime": salt, "num_watched_episodes": "1"}, ("finish_date", "num_times_rewatched")),
    ]


def read_back(values, tracker):
    """What the library showed of the list before any write: the stand-in's list, read."""
    before = values["before"]
    want = {"Lantern Harbor": ("Watching", 1), "Clockwork Meadow": ("Planning", None),
            "Salt and Static": ("Completed", 13)}
    wrong = [f"{t}: {before.get(t)}" for t, (status, watched) in want.items()
             if (before.get(t) or {}).get("status") != status
             or (watched is not None and (before.get(t) or {}).get("watched") != watched)]
    expect(not wrong, f"the library does not show the {tracker} list it read:\n" + "\n".join(wrong))
    score = (before.get("Salt and Static") or {}).get("score")
    expect(score == 8.5 if tracker == "AniList" else score == 8, f"Salt and Static shows a score of {score}")


def run(bed, steps, root, name, timeout=900):
    ran = bed.drive(steps, root=root, name=name, timeout=timeout)
    return ran, named_values(ran, steps)


def named_values(ran, steps):
    """The evals' values by their "as", in the order the script ran them."""
    names = []

    def walk(items):
        for s in items:
            if "eval" in s:
                names.append(s.get("as"))
            for inner in s.get("pages", []):
                walk([inner])

    walk(steps)
    return {n: v for n, v in zip(names, ran.values) if n}


def signed_in_tab(values, tracker):
    tab = values.get("tab") or {}
    expect(tab.get("stage") == "done" and tab.get("status") == 200,
           f"the browser's last tab after the {tracker} sign-in: {json.dumps(tab)[:600]}")


# Checks ----------------------------------------------------------------------------------------

@check("trackers.anilist", parts=["trackers.anilist"], timeout=1500)
def anilist(bed):
    """An invented person signs in to AniList, the list is read, and every watch, score, note, status and rewatch reaches it as it should"""
    with StandIn(bed, starting_lists(World())) as s:
        root = bed.root()
        steps = [*seed(bed.library(shows=LIBRARY)), *sign_in(s, "Anilist"), trackers_state(),
                 *person_steps("Anilist"), jobs_done()]
        ran, v = run(bed, steps, root, "anilist")
        matched(s)
        signed_in_tab(v, "AniList")
        state = v["state"]["anilist"]
        expect(state["connected"] and state["username"] == "Alex Example" and state["user_id"] == 7001,
               f"Settings says AniList is {state}")
        viewer = [r for r in s.requests("anilist") if "Viewer" in r.get("ops", ())]
        expect(viewer and viewer[0]["token"], "the sign-in never asked AniList who the token belongs to")
        read_back(v, "AniList")
        ok, report = compare("AniList", s.writes("anilist"), anilist_wanted(today(), {t.title: t for t in s.world.shows.values()}))
        bed.note(report)
        expect(ok, report)
        lantern = s.world.anilist[910001]
        expect(lantern["progress"] == 3 and lantern["score"] == 85 and lantern["notes"] == NOTES,
               f"Lantern Harbor on the list ended as {lantern}")
        after = v["after"]
        expect(after["Lantern Harbor"]["score"] == 8.5 and after["Lantern Harbor"]["watched"] == 3,
               f"the library shows Lantern Harbor as {after['Lantern Harbor']}")
        no_leaks(s)
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


@check("trackers.mal", parts=["trackers.mal"], timeout=1500)
def mal(bed):
    """An invented person signs in to MyAnimeList with PKCE, the token is refreshed before it runs out, and every write reaches the list as it should"""
    with StandIn(bed, starting_lists(World())) as s:
        # The first token runs out within the hour, so the first read must refresh it
        s.mal_expires_in = [1800]
        root = bed.root()
        steps = [*seed(bed.library(shows=LIBRARY)), *sign_in(s, "Mal"), trackers_state(),
                 *person_steps("Mal"), jobs_done()]
        ran, v = run(bed, steps, root, "mal")
        matched(s)
        signed_in_tab(v, "MyAnimeList")
        state = v["state"]["mal"]
        expect(state["connected"] and state["username"] == "alex_example", f"Settings says MyAnimeList is {state}")
        grants = [r["form"] for r in s.requests("mal") if r.get("grant")]
        expect([g.get("grant_type") for g in grants] == ["authorization_code", "refresh_token"],
               f"token requests: {[g.get('grant_type') for g in grants]}, wanted the exchange then one refresh")
        expect(all("client_secret" not in g for g in grants), "a public client sent a client secret")
        refused = [f"{r['method']} {r['path']}" for r in s.requests("mal") if r.get("status") == 401]
        expect(not refused, f"MyAnimeList refused a token {len(refused)} times: {refused[:4]}")
        read_back(v, "MyAnimeList")
        ok, report = compare("MyAnimeList", s.writes("mal"), mal_wanted(today(), {t.title: t for t in s.world.shows.values()}))
        bed.note(report)
        expect(ok, report)
        lantern = s.world.mal[810001]
        expect(lantern["num_episodes_watched"] == 3 and lantern["score"] == 9 and lantern["comments"] == NOTES,
               f"Lantern Harbor on the list ended as {lantern}")
        no_leaks(s)
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
