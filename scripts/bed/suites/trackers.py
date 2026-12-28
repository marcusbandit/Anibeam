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

# Every series, finished ones too: All leaves out what the Watched tab holds
EVERY = ("(function(){ var out = []; ['All', 'Watched'].forEach(function(tab){"
         " var q = JSON.parse(%s); q.tab = tab; out = out.concat(Door.call('ListSeries', q).reply.series) });"
         " return out })()") % json.dumps(json.dumps(ALL))


def ids():
    """vars.ids: every library series by its title."""
    return {"eval": "(function(){ var o = {}; %s.forEach(function(s){ o[s.title] = s.id }); vars.ids = o;"
                    " return o })()" % EVERY, "as": "ids"}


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


def play(title, number, duration=1440):
    """Plays an episode through the core's session rules as the player does: forty seconds at
    real pace (a view), a jump past the mark line, a few seconds more, and the end of the file."""
    js = (
        "(function(){ var d = Door.call('GetSeries', {series: %s}).reply.detail;"
        " var ep = d.episodes.filter(function(e){ return e.number === %d })[0];"
        " if (!ep) return 'no episode %d';"
        " var s = Door.call('OpenPlayback', {file: ep.file}).reply.session.session;"
        " Door.call('ReportChapters', {session: s, chapters: [], duration: %d});"
        " var p; for (p = 0; p <= 40; p += 1.25) Door.call('Tick', {session: s, position: p, paused: false});"
        " for (p = %d; p <= %d; p += 1.25) Door.call('Tick', {session: s, position: p, paused: false});"
        " var r = Door.call('ClosePlayback', {session: s, position: %d, reason: 'Ended'});"
        " return r.error ? r.error : true })()"
    ) % (sid(title), number, number, duration, int(duration * 0.9), int(duration * 0.9) + 5, duration)
    return [{"eval": js, "expect": True}, jobs_done()]


def cards(as_="cards"):
    return {"eval": "(function(){ var o = {}; %s.forEach(function(s){"
                    " o[s.title] = {status: s.list_status, score: s.my_score, watched: s.watched, here: s.watched_on_disk} });"
                    " return o })()"
                    % EVERY, "as": as_}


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


def events(as_="events", limit=60):
    return {"eval": f"Door.call('RecentEvents', {{limit: {limit}}}).reply", "as": as_}


@check("trackers.both", parts=["trackers.both"], timeout=1500)
def both(bed):
    """With AniList and MyAnimeList both signed in, a watch reaches both, one dead account costs the other nothing, and the list kept here moves up to each"""
    with StandIn(bed, starting_lists(World())) as s:
        root = bed.root()
        steps = [
            *seed(bed.library(shows=LIBRARY)), ids(),
            # The list kept here, before any account
            door("SetListStatus", f"{{series: {sid('Paper Comet')}, status: 'Completed'}}"), jobs_done(),
            door("SetScore", f"{{series: {sid('Paper Comet')}, score: 9}}"), jobs_done(),
            door("SetScore", f"{{series: {sid('Salt and Static')}, score: 7}}"), jobs_done(),
            *sign_in(s, "Anilist"),
            {"wait": 800}, {"shot": "anilist-offer"},
            {"eval": "Door.call('PreviewListMove', {tracker: 'Anilist'}).reply.rows", "as": "preview_anilist"},
            door("MoveLists", f"{{tracker: 'Anilist', series: [{sid('Paper Comet')}, {sid('Salt and Static')}]}}"),
            jobs_done(),
            {"key": "Escape"},
            *sign_in(s, "Mal"),
            {"wait": 800}, {"shot": "mal-offer"},
            {"eval": "Door.call('PreviewListMove', {tracker: 'Mal'}).reply.rows", "as": "preview_mal"},
            door("MoveLists", f"{{tracker: 'Mal', series: [{sid('Paper Comet')}, {sid('Salt and Static')}]}}"),
            jobs_done(),
            {"key": "Escape"},
            {"eval": "true", "as": "moved"},
            door("MarkEpisode", f"{{series: {sid('Lantern Harbor')}, episode: 2}}"), jobs_done(),
            # MyAnimeList goes down for the next watch; AniList must still get it
            *s.set_fault("mal", "down", count=3),
            door("MarkEpisode", f"{{series: {sid('Lantern Harbor')}, episode: 3}}"), jobs_done(),
            {"wait": 500}, {"shot": "one-down"},
            *s.set_fault("mal", "ok"),
            events(),
            trackers_state(),
        ]
        ran, v = run(bed, steps, root, "both")
        problems = []
        pa = {r["title"]: r for r in v.get("preview_anilist") or []}
        pm = {r["title"]: r for r in v.get("preview_mal") or []}
        for label, rows in (("AniList", pa), ("MyAnimeList", pm)):
            if sorted(rows) != ["Paper Comet", "Salt and Static"]:
                problems.append(f"the move to {label} offered {sorted(rows)}, wanted Paper Comet and Salt and Static")
        if pa.get("Salt and Static", {}).get("tracker_score") != 8.5:
            problems.append(f"the preview says AniList has Salt and Static at {pa.get('Salt and Static')}")
        al = s.world.anilist
        mal_ = s.world.mal
        paper, salt, lantern = s.world.show("Paper Comet"), s.world.show("Salt and Static"), s.world.show("Lantern Harbor")
        if not (al.get(paper.id, {}).get("status") == "COMPLETED" and al[paper.id]["score"] == 90):
            problems.append(f"Paper Comet on AniList after the move: {al.get(paper.id)}")
        if al[salt.id]["score"] != 70:
            problems.append(f"Salt and Static on AniList after the move: {al[salt.id]}")
        if not (mal_.get(paper.mal, {}).get("status") == "completed" and mal_[paper.mal]["score"] == 9):
            problems.append(f"Paper Comet on MyAnimeList after the move: {mal_.get(paper.mal)}")
        if mal_[salt.mal]["score"] != 7:
            problems.append(f"Salt and Static on MyAnimeList after the move: {mal_[salt.mal]}")
        a2 = [w for w in s.writes("anilist") if w.get("mediaId") == lantern.id and "progress" in w]
        m2 = [w for w in s.writes("mal") if w["_anime"] == lantern.mal and "num_watched_episodes" in w]
        if [w["progress"] for w in a2] != [2, 3]:
            problems.append(f"AniList got Lantern Harbor's watches as {[w['progress'] for w in a2]}, wanted 2 then 3")
        if [w["num_watched_episodes"] for w in m2] != ["2"]:
            problems.append(f"MyAnimeList got {[w['num_watched_episodes'] for w in m2]}, wanted 2 only while it was up")
        state = v["state"]
        if not (state["anilist"]["connected"] and state["mal"]["connected"]):
            problems.append(f"after MyAnimeList was down a moment the accounts read {state}")
        bed.note(f"AniList writes {s.writes('anilist')}")
        bed.note(f"MyAnimeList writes {s.writes('mal')}")
        no_leaks(s)
        expect(not problems, "\n".join(problems))


OFFLINE_LIBRARY = {"Lantern Harbor": 8, "Salt and Static": 2}


@check("trackers.offline", parts=["trackers.offline"], timeout=1800)
def offline(bed):
    """AniList rate limiting with Retry-After, slow, failing, answering garbage and signing the person out loses no watch and sends none twice"""
    w = World()
    w.put_anilist("Lantern Harbor", "CURRENT", progress=1, started={"year": 2026, "month": 12, "day": 1})
    with StandIn(bed, w) as s:
        root = bed.root()
        lantern = w.show("Lantern Harbor").id

        def mark(n, shot=None):
            out = [door("MarkEpisode", f"{{series: {sid('Lantern Harbor')}, episode: {n}}}", ok=False), jobs_done(120)]
            if shot:
                out += [{"wait": 600}, {"shot": shot}]
            return out

        steps = [
            *seed(bed.library(shows=OFFLINE_LIBRARY)), *sign_in(s, "Anilist"), ids(),
            {"eval": "frame.item.go('library', {}); true"},
            # 2: one 429 with Retry-After 3
            *s.set_fault("anilist", "limit", count=1, retry_after=3), *mark(2),
            # 3: the save is answered after the app gave up on it
            *s.set_fault("anilist", "slow", count=1, after=1, delay=20), *mark(3),
            # 4: a 502 on the read before the save
            *s.set_fault("anilist", "error", count=1, status=502), *mark(4, "error-502"),
            # 5: a page of garbage where JSON should be
            *s.set_fault("anilist", "garbage", count=1), *mark(5, "garbage"),
            # 6: the server goes away
            *s.set_fault("anilist", "down", count=2), *mark(6, "down"),
            *s.set_fault("anilist", "ok"),
            events("events_down"),
        ]
        ran, v = run(bed, steps, root, "offline", timeout=900)
        log_down = s.mark()
        # AniList is back. The person opens Anibeam again and watches nothing new.
        again = [{"page": "library", "shot": "back", "timeout": 30000}, jobs_done(180), ids(), cards("back_cards")]
        ran2, v2 = run(bed, again, root, "back", timeout=600)
        # Then AniList signs the person out (the token is revoked) and they watch episode 7
        s.fault("anilist", "signed_out", count=1)
        revoked = [ids(), *mark(7, "signed-out"), trackers_state("state_out"), events("events_out")]
        ran3, v3 = run(bed, revoked, root, "signed-out", timeout=600)
        problems = []
        saves = [x for x in s.writes("anilist") if x.get("mediaId") == lantern and "progress" in x]
        sent = [x["progress"] for x in saves]
        twice = sorted({p for p in sent if sent.count(p) > 1})
        if twice:
            problems.append(f"sent twice: progress {twice} (all saves: {sent})")
        limited = [r for r in s.requests("anilist") if r.get("fault") == "limit"]
        if limited:
            after = [r for r in s.requests("anilist") if r["at"] > limited[0]["at"] and not r.get("fault")]
            gap = after[0]["at"] - limited[0]["at"] if after else None
            bed.note(f"after the 429 with Retry-After 3 the next request came {gap and round(gap, 2)} s later")
            if gap is None or gap < 2.9:
                problems.append(f"the 429's Retry-After of 3 s was not kept: the next request came {gap} s later")
        if 2 not in sent:
            problems.append("episode 2 never reached AniList after one 429 with Retry-After")
        final = s.world.anilist[lantern]["progress"]
        bed.note(f"AniList's progress after the outages and a restart: {final}; saves arrived for {sent}")
        if final < 6:
            problems.append(f"watched to episode 6 while AniList was failing, and after it came back and Anibeam "
                            f"started again AniList still says {final}: the watches made during the outage never reached it")
        local = (v2.get("back_cards") or {}).get("Lantern Harbor")
        bed.note(f"the library shows Lantern Harbor as {local} after the restart")
        state_out = (v3.get("state_out") or {}).get("anilist", {})
        bed.note(f"after the token was refused the account reads {state_out}")
        newest = [(e.get("plain") or e.get("message") or "") for e in ((v3.get("events_out") or {}).get("events") or [])][-15:]
        told = [o.get("message") for e in ((v3.get("events_out") or {}).get("events") or [])
                if isinstance(e.get("body"), dict) for b in e["body"].values() if isinstance(b, dict)
                for o in b.get("outcomes") or []]
        bed.note(f"the newest lines in Activity after the refusal: {newest}; the outcomes carry {told}")
        if 7 in sent:
            problems.append("episode 7 was saved with a token AniList had taken back")
        if state_out.get("connected") and not any("reconnect" in m.lower() for m in newest):
            problems.append(f"AniList took the token back (401) and Anibeam still reads connected; the line shown says "
                            f"{[m for m in newest if 'AniList' in m]}, and the outcome's {told} is not shown")
        for name, vals in (("down", v.get("events_down")), ("signed out", v3.get("events_out"))):
            (bed.out / f"events-{name.replace(' ', '-')}.json").write_text(json.dumps(vals, indent=1), encoding="utf-8")
        no_leaks(s)
        expect(not problems, "\n".join(problems))


@check("trackers.limits", parts=["trackers.offline"], timeout=1500)
def limits(bed):
    """The rate limiter keeps AniList's pace, and slows to what AniList's own headers say when it is degraded"""
    w = starting_lists(World())
    with StandIn(bed, w) as s:
        root = bed.root()
        bed.drive([*seed(bed.library(shows=LIBRARY)), *sign_in(s, "Anilist")], root=root, name="signin", timeout=900)
        start = s.mark()
        # A burst: every show's status and score at once, then a forced refresh
        burst = [ids(), *[door("SetScore", f"{{series: {sid(t)}, score: {6 + i}}}", ok=False)
                          for i, t in enumerate(LIBRARY)],
                 *[door("SetListStatus", f"{{series: {sid(t)}, status: 'Paused'}}", ok=False) for t in LIBRARY],
                 door("RefreshProgress", "{tracker: 'Anilist'}", ok=False), jobs_done(300)]
        bed.drive(burst, root=root, name="burst", timeout=600)
        normal = [r["at"] for r in s.requests("anilist", start) if not r.get("fault")]
        # AniList degraded: its headers say 30 a minute
        s.set_limit(30)
        mid = s.mark()
        bed.drive([ids(), *[door("SetScore", f"{{series: {sid(t)}, score: {9 - i}}}", ok=False)
                            for i, t in enumerate(LIBRARY)], jobs_done(300)], root=root, name="degraded", timeout=600)
        slow = [r["at"] for r in s.requests("anilist", mid) if not r.get("fault")]

        def gaps(times):
            return [round(b - a, 2) for a, b in zip(times, times[1:])]

        g1, g2 = gaps(normal), gaps(slow)
        bed.note(f"{len(normal)} requests in the burst, smallest gap {min(g1) if g1 else None} s, gaps {g1[:40]}")
        bed.note(f"{len(slow)} requests while degraded, gaps {g2[:40]}")
        expect(len(normal) >= 8, f"the burst sent only {len(normal)} requests; the check measured nothing")
        expect(not s.over_limit, f"{len(s.over_limit)} requests went over AniList's limit of a minute")
        # The pace is 800 ms between requests leaving; a TLS handshake can move one arrival a little
        tight = [g for g in g1 if g < 0.7]
        expect(not tight, f"requests came closer than AniList's pace of 0.8 s: {tight}")
        # 30 a minute with the limiter's 10% headroom is 2.2 s; the first may follow the old pace
        tight2 = [g for g in g2[1:] if g < 2.0]
        expect(len(slow) >= 3 and not tight2,
               f"with AniList saying 30 a minute, requests still came {tight2} s apart ({len(slow)} requests)")


@check("trackers.local", parts=["trackers.local"], timeout=1200)
def local(bed):
    """With no account, lists, scores, notes and progress are kept on this computer, survive a restart and are sent nowhere"""
    with StandIn(bed) as s:
        root = bed.root()
        steps = [
            *seed(bed.library(shows=LIBRARY)), ids(), trackers_state(),
            door("SetListStatus", f"{{series: {sid('Lantern Harbor')}, status: 'Watching'}}"), jobs_done(),
            door("SetScore", f"{{series: {sid('Lantern Harbor')}, score: 7.5}}"), jobs_done(),
            door("SetSeriesNotes", f"{{series: {sid('Lantern Harbor')}, notes: {json.dumps(NOTES)}}}", ok=False),
            {"eval": "vars.last", "as": "notes_said"}, jobs_done(),
            door("SetProgress", f"{{series: {sid('Lantern Harbor')}, progress: 2}}"), jobs_done(),
            door("SetListStatus", f"{{series: {sid('Clockwork Meadow')}, status: 'Planning'}}"), jobs_done(),
            door("SetListStatus", f"{{series: {sid('Salt and Static')}, status: 'Dropped'}}"), jobs_done(),
            *play("Salt and Static", 1),
            cards("first"),
        ]
        ran, v = run(bed, steps, root, "first")
        again = [ids(), cards("second"),
                 {"eval": f"Door.call('GetSeries', {{series: {sid('Lantern Harbor')}}}).reply.detail.notes", "as": "notes"},
                 *series_shot("Lantern Harbor", "local-series"),
                 # What the series page's More menu offers with no account
                 {"eval": "frame.item.pageItem.moreItems().map(function(i){ return i.text })", "as": "more"},
                 {"page": "library", "shot": "local-library", "timeout": 30000}]
        ran2, v2 = run(bed, again, root, "second")
        problems = []
        want = {"Lantern Harbor": {"status": "Watching", "score": 7.5, "here": 2},
                "Clockwork Meadow": {"status": "Planning"},
                "Salt and Static": {"status": "Dropped", "here": 1}}
        for label, got in (("before the restart", v["first"]), ("after it", v2["second"])):
            for t, fields in want.items():
                if not subset(got.get(t) or {}, fields):
                    problems.append(f"{t} {label}: {got.get(t)}, wanted {fields}")
        bed.note(f"notes after the restart: {v2.get('notes')!r}; the series page's More menu: {v2.get('more')}")
        if v2.get("notes") != NOTES:
            offered = [t for t in v2.get("more") or [] if "note" in t.lower()]
            problems.append(f"notes with no account: the series page offers {offered}, and saving them answers "
                            f"{json.dumps(v.get('notes_said'))[:300]}; they read {v2.get('notes')!r} after a restart")
        authed = [f"{r['host']}{r['path']}" for r in s.log if r.get("token")]
        list_reads = [r for r in s.requests("anilist") if {"SaveMediaListEntry", "MediaList", "Viewer"} & set(r.get("ops", ()))]
        if authed or list_reads or s.requests("mal"):
            problems.append(f"with no account the app still sent list requests: {authed[:4]} {len(list_reads)}")
        st = v["state"]
        if st["anilist"]["connected"] or st["mal"]["connected"]:
            problems.append(f"a fresh install reads as signed in: {st}")
        expect(not problems, "\n".join(problems))


@check("trackers.lists", parts=["trackers.lists"], timeout=1500)
def lists(bed):
    """Watching and Planning show the list, an untouched show moves to On hold, a play brings it back, and a rewatch is counted once"""
    w = starting_lists(World())
    # Untouched for 45 days and finished airing: On hold's to move at 30 days
    w.anilist[w.show("Lantern Harbor").id]["updatedAt"] = w.start - 45 * 86400
    with StandIn(bed, w) as s:
        root = bed.root()
        lantern, salt = w.show("Lantern Harbor"), w.show("Salt and Static")
        steps = [
            *seed(bed.library(shows=LIBRARY)),
            {"eval": "(function(){ var p = JSON.parse(JSON.stringify(Door.preferences)); p.on_hold_auto = true;"
                     " p.on_hold_days = 30; return !Door.call('SetPreferences', {preferences: p}).error })()",
             "expect": True},
            *sign_in(s, "Anilist"), ids(),
            door("RefreshWatching", "{force: true}", ok=False), jobs_done(),
            {"eval": "Door.call('ListWatching', {}).reply.list.entries.map(function(e){"
                     " return {id: e.anilist_id, title: e.title, progress: e.progress, owned: e.owned} })", "as": "watching"},
            {"eval": "Door.call('ListPlanning', {}).reply.list.entries.map(function(e){"
                     " return {id: e.anilist_id, title: e.title, owned: e.owned} })", "as": "planning"},
            {"page": "watching", "shot": "watching", "timeout": 30000},
            cards("held"),
            # A play of the show on hold brings it back to Watching
            *play("Lantern Harbor", 2),
            door("RefreshWatching", "{force: true}", ok=False), jobs_done(),
            {"eval": "Door.call('ListWatching', {}).reply.list.entries.map(function(e){"
                     " return {id: e.anilist_id, title: e.title, progress: e.progress, owned: e.owned} })", "as": "watching2"},
            {"page": "watching", "shot": "watching-back", "timeout": 30000},
            # A rewatch of a finished show, run to its end: counted once
            door("StartRewatch", f"{{series: {sid('Salt and Static')}, episode: 1}}"), jobs_done(),
            door("SetProgress", f"{{series: {sid('Salt and Static')}, progress: 13}}", ok=False), jobs_done(),
            cards("end"),
            *series_shot("Salt and Static", "rewatched"),
        ]
        ran, v = run(bed, steps, root, "lists")
        problems = []
        watching = {e["title"]: e for e in v.get("watching") or []}
        planning = {e["title"]: e for e in v.get("planning") or []}
        watching2 = {e["title"]: e for e in v.get("watching2") or []}
        bed.note(f"Watching at first: {sorted(watching)}; after the play: {sorted(watching2)}; Planning: {sorted(planning)}")
        if "Lantern Harbor" in watching:
            problems.append("Lantern Harbor, untouched 45 days, was still on Watching after the refresh's On hold pass")
        if (watching2.get("Lantern Harbor") or {}).get("progress") != 2 or not watching2["Lantern Harbor"]["owned"]:
            problems.append(f"after a play Watching should hold Lantern Harbor at 2 from the library: {watching2}")
        if "Quiet Orbit" not in planning or planning["Quiet Orbit"]["owned"] is not None:
            problems.append(f"Planning should hold Quiet Orbit, not in the library: {planning.get('Quiet Orbit')}")
        if "Clockwork Meadow" not in planning or not planning["Clockwork Meadow"]["owned"]:
            problems.append(f"Planning should hold Clockwork Meadow from the library: {planning.get('Clockwork Meadow')}")
        statuses = [x.get("status") for x in s.writes("anilist") if x.get("mediaId") == lantern.id]
        bed.note(f"Lantern Harbor's status writes: {statuses}")
        if "PAUSED" not in statuses:
            problems.append(f"Lantern Harbor, untouched 45 days with On hold at 30, was never put on hold: {statuses}")
        elif statuses.index("PAUSED") + 1 >= len(statuses) or statuses[statuses.index("PAUSED") + 1] != "CURRENT":
            problems.append(f"a play of the show on hold did not put it back on Watching: {statuses}")
        if (v.get("held") or {}).get("Lantern Harbor", {}).get("status") != "Paused":
            problems.append(f"the library shows Lantern Harbor as {(v.get('held') or {}).get('Lantern Harbor')} once on hold")
        e = s.world.anilist[salt.id]
        bed.note(f"Salt and Static after the rewatch: {e}")
        if e["status"] != "COMPLETED" or e["repeat"] != 1 or e["progress"] != 13:
            problems.append(f"after a rewatch run to its end Salt and Static reads {e}, wanted COMPLETED, 13, once rewatched")
        repeats = [x.get("repeat") for x in s.writes("anilist") if x.get("mediaId") == salt.id and "repeat" in x]
        if repeats != [1]:
            problems.append(f"the rewatch count was sent as {repeats}, wanted [1]")
        no_leaks(s)
        expect(not problems, "\n".join(problems))
