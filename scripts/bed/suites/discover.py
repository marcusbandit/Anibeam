"""Finding something to watch: Airing now, the calendar and its feed file, recommendations, a
show outside the library, Stats and Home, on invented shows from the stand-in (kit/providers.py);
and the metadata providers, on the real public services with nobody signed in."""

import datetime
import json
import pathlib
import re

from kit import Blocked, check, expect, jobs_done
from kit.providers import LIBRARY, StandIn, World
from suites.pages import seed
from suites.trackers import cards, door, ids, play, run, sid, sign_in

DAY = 86400


def page_shot(page, name, props=None):
    return {"page": page, "props": props or {}, "shot": name, "timeout": 30000}


def pref(**changes):
    sets = " ".join(f"p.{k} = {json.dumps(v)};" for k, v in changes.items())
    return {"eval": "(function(){ var p = JSON.parse(JSON.stringify(Door.preferences)); %s"
                    " return !Door.call('SetPreferences', {preferences: p}).error })()" % sets, "expect": True}


# Airing now ------------------------------------------------------------------------------------

def airing_world():
    w = World()
    # One episode of Thousand Ferns out two hours ago, for the strip of what just aired
    w.show("Thousand Ferns").next_in = 7 * DAY - 7200
    return w


AIRING = ("(function(){ var n = Door.call('ListAiringNow', {season: 'Now'}).reply.now; return {label: n.label,"
          " shows: n.shows.map(function(s){ return {id: s.anilist_id, title: s.title, owned: s.owned,"
          " latest: s.latest && s.latest.episode, next: s.next_airing && s.next_airing.episode} }),"
          " aired: n.aired.map(function(a){ return a.title + ' ' + a.episode }), not_interested: n.not_interested} })()")


@check("discover.airing", parts=["discover.airing"], timeout=1200)
def airing(bed):
    """Airing now lists the season's shows most popular first with what just aired, and a show marked Not interested stays gone after a restart"""
    w = airing_world()
    ferns = w.show("Thousand Ferns").id
    with StandIn(bed, w) as s:
        root = bed.root()
        steps = [
            *seed(bed.library(shows={"Clockwork Meadow": 2})),
            door("RefreshAiringNow", "{season: 'Now', force: true}", ok=False), jobs_done(),
            {"eval": AIRING, "as": "first"},
            page_shot("airing", "airing"),
            door("SetNotInterested", f"{{anilist_id: {ferns}, not_interested: true}}"),
            {"eval": AIRING, "as": "marked"},
        ]
        ran, v = run(bed, steps, root, "airing")
        again = [page_shot("airing", "airing-after-restart"), {"eval": AIRING, "as": "again"},
                 {"eval": "Door.call('ListNotInterested', {}).reply.shows.map(function(s){ return s.title })",
                  "as": "listed"},
                 {"page": "settings", "props": {"tab": "browse"}, "shot": "not-interested", "timeout": 30000}]
        ran2, v2 = run(bed, again, root, "again")
        first = v["first"]
        titles = [x["title"] for x in first["shows"]]
        bed.note(f"Airing now: {titles}; just aired: {first['aired']}")
        want = ["Velvet Signal", "Thousand Ferns", "Clockwork Meadow", "Night Tram Diaries"]
        expect(titles == want, f"Airing now lists {titles}, wanted the shows on air most popular first: {want}")
        owned = {x["title"]: x["owned"] for x in first["shows"]}
        expect(owned["Clockwork Meadow"] and not owned["Velvet Signal"],
               f"only Clockwork Meadow is in the library, and Airing now says {owned}")
        nxt = {x["title"]: x["next"] for x in first["shows"]}
        expect(nxt["Clockwork Meadow"] == 9 and nxt["Velvet Signal"] == 11, f"next episodes read {nxt}")
        expect("Thousand Ferns 9" in first["aired"], f"Thousand Ferns 9 aired two hours ago and the strip shows {first['aired']}")
        for label, val in (("at once", v["marked"]), ("after a restart", v2["again"])):
            gone = [x["title"] for x in val["shows"]]
            expect("Thousand Ferns" not in gone and val["not_interested"] == 1,
                   f"Not interested on Thousand Ferns, {label}: Airing now lists {gone}, {val['not_interested']} marked")
        expect(v2["listed"] == ["Thousand Ferns"], f"Settings lists {v2['listed']} as not interested")
        expect(not ran.warnings + ran2.warnings, "errors in the log:\n" + "\n".join((ran.warnings + ran2.warnings)[:10]))


# The calendar ----------------------------------------------------------------------------------

def unfold(text):
    return re.sub(r"\r\n[ \t]", "", text)


def ical_problems(raw: bytes):
    """What RFC 5545 asks of a file a calendar app subscribes to, as far as the feed uses it."""
    out = []
    text = raw.decode("utf-8")
    if "\n" in text.replace("\r\n", ""):
        out.append("a line ends in a bare LF, not CRLF")
    for i, line in enumerate(text.split("\r\n")):
        if len(line.encode("utf-8")) > 75:
            out.append(f"line {i + 1} is {len(line.encode('utf-8'))} octets, over the 75 RFC 5545 allows")
    lines = unfold(text).split("\r\n")
    if lines[0] != "BEGIN:VCALENDAR" or lines[-2:] != ["END:VCALENDAR", ""]:
        out.append(f"it does not start and end as a VCALENDAR: {lines[:1]} ... {lines[-2:]}")
    for need in ("VERSION:2.0", "PRODID:"):
        if not any(l.startswith(need) for l in lines):
            out.append(f"no {need} line")
    events, cur = [], None
    for l in lines:
        if l == "BEGIN:VEVENT":
            cur = {}
        elif l == "END:VEVENT":
            events.append(cur)
            cur = None
        elif cur is not None and ":" in l:
            k, _, val = l.partition(":")
            cur[k.split(";")[0]] = val
    uids = [e.get("UID") for e in events]
    if len(set(uids)) != len(uids):
        out.append("two events share a UID")
    for e in events:
        missing = [k for k in ("UID", "DTSTAMP", "DTSTART", "SUMMARY") if k not in e]
        if missing or not ("DTEND" in e or "DURATION" in e):
            out.append(f"an event lacks {missing or 'DTEND or DURATION'}: {e}")
        if "DTSTART" in e and not re.fullmatch(r"\d{8}T\d{6}Z", e["DTSTART"]):
            out.append(f"DTSTART {e['DTSTART']} is not a UTC date-time")
    return out, events


@check("discover.calendar", parts=["discover.calendar"], timeout=1200)
def calendar(bed):
    """The calendar feed is a valid iCalendar file of what airs next on the person's lists, kept in step with the lists, and goes when switched off"""
    w = World()
    with StandIn(bed, w) as s:
        root = bed.root()
        feed = pathlib.Path(root) / "data" / "anibeam.ics"
        steps = [
            *seed(bed.library(shows={"Clockwork Meadow": 2, "Lantern Harbor": 1, "Night Tram Diaries": 1})), ids(),
            door("SetListStatus", f"{{series: {sid('Clockwork Meadow')}, status: 'Watching'}}"), jobs_done(),
            door("SetListStatus", f"{{series: {sid('Lantern Harbor')}, status: 'Watching'}}"), jobs_done(),
            door("SetListStatus", f"{{series: {sid('Night Tram Diaries')}, status: 'Dropped'}}"), jobs_done(),
            pref(calendar_feed=True), jobs_done(),
            {"wait": 2500},
            page_shot("feed", "calendar"),
        ]
        run(bed, steps, root, "calendar")
        expect(feed.exists(), f"the feed is switched on and there is no {feed.name} in the data folder")
        raw = feed.read_bytes()
        (bed.out / "anibeam.ics").write_bytes(raw)
        problems, events = ical_problems(raw)
        clock = w.show("Clockwork Meadow")
        times = dict(s.anilist.airing_times(clock))
        now = datetime.datetime.now(datetime.timezone.utc).timestamp()
        due = {n for n, t in times.items() if t >= now - 3 * DAY}
        got = {}
        for e in events:
            m = re.search(r"anilist-(\d+)-(\d+)@", e.get("UID", ""))
            if m:
                got.setdefault(int(m.group(1)), {})[int(m.group(2))] = e["DTSTART"]
        bed.note(f"{len(events)} events; Clockwork Meadow episodes {sorted(got.get(clock.id, {}))}")
        if set(got) - {clock.id}:
            problems.append(f"events for shows not Watching or Planning, or not on air: {sorted(set(got) - {clock.id})}")
        if set(got.get(clock.id, {})) != due:
            problems.append(f"Clockwork Meadow's events are {sorted(got.get(clock.id, {}))}, wanted {sorted(due)}")
        for n, start in got.get(clock.id, {}).items():
            want = datetime.datetime.fromtimestamp(times[n], datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
            if start != want:
                problems.append(f"episode {n} starts {start} in the feed and airs {want}")
        # Off the list, off the calendar; the switch off, the file gone
        steps2 = [ids(), door("SetListStatus", f"{{series: {sid('Clockwork Meadow')}, status: 'Dropped'}}"), jobs_done(),
                  {"wait": 2500}]
        run(bed, steps2, root, "dropped")
        left = feed.read_text("utf-8") if feed.exists() else ""
        if "BEGIN:VEVENT" in left:
            problems.append("Clockwork Meadow was dropped and its episodes are still in the feed")
        run(bed, [pref(calendar_feed=False), jobs_done()], root, "off")
        if feed.exists():
            problems.append("the feed was switched off and the file is still there")
        expect(not problems, "\n".join(problems))


# Recommended -----------------------------------------------------------------------------------

SEA_PICKS = ("Quiet Orbit", "Tidewater Letters")
STEEL_PICKS = ("Iron Thicket", "Rust Choir")


def rec_world(loves_sea: bool):
    w = World()
    sea = [s.id for s in w.shows.values() if s.studio == "Harbor Lights"]
    steel = [s.id for s in w.shows.values() if s.studio == "Ironworks Example"]
    for group in (sea, steel):
        for sid_ in group:
            w.shows[sid_].similar = [x for x in group if x != sid_]
    hi, lo = (95, 30) if loves_sea else (30, 95)
    w.put_anilist("Lantern Harbor", "COMPLETED", progress=12, score=hi)
    w.put_anilist("Clockwork Meadow", "CURRENT", progress=8, score=hi - 10)
    w.put_anilist("Salt and Static", "COMPLETED", progress=13, score=lo)
    w.put_anilist("Paper Comet", "COMPLETED", progress=1, score=60)
    return w


RECS = ("(function(){ var r = Door.call('ListRecommended', {scope: 'All'}).reply.recommended;"
        " return {state: r.state, shows: r.shows.map(function(s){ return {title: s.title, forecast: s.forecast,"
        " because: s.because.map(function(b){ return b.title })} })} })()")


@check("discover.recommended", parts=["discover.recommended"], timeout=1800)
def recommended(bed):
    """Recommendations are ranked from the person's own ratings: love one kind of show and that kind comes first, love the other and the order turns"""
    results = {}
    for loves_sea in (True, False):
        w = rec_world(loves_sea)
        with StandIn(bed, w) as s:
            root = bed.root("sea" if loves_sea else "steel")
            name = "loves-sea" if loves_sea else "loves-steel"
            steps = [*seed(bed.library(name=f"lib-{name}", shows=LIBRARY)), *sign_in(s, "Anilist"),
                     door("RefreshRecommended", "{force: true}", ok=False), jobs_done(300),
                     {"eval": RECS, "as": "recs"}, page_shot("recommended", name)]
            ran, v = run(bed, steps, root, name)
            results[loves_sea] = v["recs"]
            bed.note(f"{name}: {v['recs']['state']}, " + ", ".join(
                f"{x['title']} {x['forecast']}" for x in v["recs"]["shows"]))
    for loves_sea, rec in results.items():
        expect(rec["state"] == "Ready", f"the fit for {'sea' if loves_sea else 'steel'} ended {rec['state']}")
        order = [x["title"] for x in rec["shows"]]
        first, second = (SEA_PICKS, STEEL_PICKS) if loves_sea else (STEEL_PICKS, SEA_PICKS)
        missing = [t for t in first + second if t not in order]
        expect(not missing, f"{missing} are not recommended at all: {order}")
        worst_loved = max(order.index(t) for t in first)
        best_other = min(order.index(t) for t in second)
        expect(worst_loved < best_other,
               f"rated {'Harbor Lights' if loves_sea else 'Ironworks'} shows high, and the ranking is {order}")
        top = rec["shows"][order.index(first[0])]
        loved = "Lantern Harbor" if loves_sea else "Salt and Static"
        expect(loved in top["because"], f"{first[0]} is recommended because of {top['because']}, not {loved}")


# A show outside the library --------------------------------------------------------------------

@check("discover.show", parts=["discover.show"], timeout=1200)
def show(bed):
    """A show the library does not have opens on its own page with its studio, genres and what AniList recommends beside it"""
    w = World()
    orbit = w.show("Quiet Orbit")
    orbit.similar = [w.show("Tidewater Letters").id, w.show("Velvet Signal").id]
    with StandIn(bed, w) as s:
        root = bed.root()
        get = f"Door.call('GetShowPage', {{anilist_id: {orbit.id}}}).reply"
        steps = [
            *seed(bed.library(shows={"Lantern Harbor": 1})),
            {"eval": f"{get}.reading", "as": "reading"}, jobs_done(),
            {"eval": f"(function(){{ var p = {get}.page; return {{title: p.title, known: p.known, owned: p.owned,"
                     " studios: p.studios, genres: p.genres, episodes: p.episodes, poster: !!p.poster,"
                     " recs: p.recommendations.map(function(r){ return r.title || (r.media && r.media.title) }) } })()",
             "as": "page"},
            {"eval": f"frame.item.go('show', {{anilist: {orbit.id}}}, 'Quiet Orbit'); true"},
            {"until": "driver.item.pageReady('show')", "timeout": 30000},
            {"wait": 1500},
            {"eval": "driver.item.findWords('Quiet Orbit').length", "as": "seen"},
            {"shot": "show-page"},
        ]
        ran, v = run(bed, steps, root, "show")
        p = v["page"]
        bed.note(json.dumps(p))
        expect(p["known"] and p["title"] == "Quiet Orbit" and p["owned"] is None,
               f"the page for a show outside the library reads {p}")
        expect(p["studios"] == ["Harbor Lights"] and "Drama" in p["genres"] and p["episodes"] == 12,
               f"studio, genres and episodes read {p['studios']}, {p['genres']}, {p['episodes']}")
        expect(p["poster"], "the page has no poster")
        expect(v["seen"] > 0, "the words Quiet Orbit are not on the screen of its page")
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


# Stats and Home --------------------------------------------------------------------------------

STATS = ("(function(){ var s = Door.call('GetStats', {year: null, utc_offset: 0, month_starts: []}).reply.stats;"
         " return {year: s.year, years: s.years, minutes: s.minutes, episodes: s.episodes,"
         " completed: s.series_completed, month: s.months[new Date().getUTCMonth()],"
         " genres: s.genres, studios: s.studios, seasons: s.seasons,"
         " top: s.top_series.map(function(t){ return [t.title, t.episodes, t.minutes] }),"
         " scores: s.scores, average: s.average_score} })()")


@check("discover.stats", parts=["discover.stats"], timeout=1500)
def stats(bed):
    """Stats and the year's recap add up to an invented watch history whose totals are known, and a hand-marked episode is not counted"""
    with StandIn(bed) as s:
        root = bed.root()
        steps = [
            *seed(bed.library(shows=LIBRARY)), ids(),
            *play("Lantern Harbor", 1), *play("Lantern Harbor", 2), *play("Lantern Harbor", 3),
            *play("Salt and Static", 1), *play("Salt and Static", 2),
            *play("Paper Comet", 1),
            door("MarkEpisode", f"{{series: {sid('Clockwork Meadow')}, episode: 2}}", ok=False), jobs_done(),
            door("SetScore", f"{{series: {sid('Lantern Harbor')}, score: 8}}"), jobs_done(),
            door("SetScore", f"{{series: {sid('Salt and Static')}, score: 6}}"), jobs_done(),
            {"eval": STATS, "as": "stats"},
            page_shot("stats", "stats"),
            {"wheel": [800, 600, -1200]}, {"wait": 600}, {"shot": "stats-lower"},
        ]
        ran, v = run(bed, steps, root, "stats")
        st = v["stats"]
        (bed.out / "stats.json").write_text(json.dumps(st, indent=1), encoding="utf-8")
        problems = []
        year = datetime.datetime.now(datetime.timezone.utc).year

        def want(label, got, wanted):
            if got != wanted:
                problems.append(f"{label}: {got}, wanted {wanted}")

        want("year", st["year"], year)
        want("years", st["years"], [year])
        want("episodes", st["episodes"], 6)
        want("minutes", st["minutes"], 3 * 24 + 2 * 24 + 100)
        want("series completed", st["completed"], 1)
        want("this month", (st["month"]["episodes"], st["month"]["minutes"]), (6, 220))
        want("top shows", st["top"], [["Paper Comet", 1, 100], ["Lantern Harbor", 3, 72], ["Salt and Static", 2, 48]])
        counts = lambda rows: {r["name"]: (r["episodes"], r["series"]) for r in rows}
        want("genres", counts(st["genres"]), {"Drama": (4, 2), "Slice of Life": (3, 1), "Action": (2, 1), "Mecha": (2, 1)})
        want("studios", counts(st["studios"]), {"Harbor Lights": (3, 1), "Ironworks Example": (2, 1), "Studio Example": (1, 1)})
        want("seasons", counts(st["seasons"]), {"Spring 2024": (3, 1), "Fall 2023": (2, 1), "Summer 2025": (1, 1)})
        want("scores", sorted((x["score"], x["series"]) for x in st["scores"] if x["series"]), [(6, 1), (8, 1)])
        want("average score", st["average"], 7.0)
        expect(not problems, "\n".join(problems))


def home_read(as_):
    return {"eval": "Door.homeView().continues.map(function(c){ return {id: c.id, episode: c.episode && c.episode.number,"
                    " partial: c.partial} })", "as": as_}


def stop_at(title, number, at, duration=1440):
    """Plays an episode a stretch at a time to `at` seconds of `duration`, then stops."""
    js = (
        "(function(){ var d = Door.call('GetSeries', {series: %s}).reply.detail;"
        " var ep = d.episodes.filter(function(e){ return e.number === %d })[0];"
        " var s = Door.call('OpenPlayback', {file: ep.file}).reply.session.session;"
        " Door.call('ReportChapters', {session: s, chapters: [], duration: %d});"
        " for (var p = 0; p <= %d; p += 1.25) Door.call('Tick', {session: s, position: p, paused: false});"
        " var r = Door.call('ClosePlayback', {session: s, position: %d, reason: 'Stopped'});"
        " return r.error ? r.error : true })()"
    ) % (sid(title), number, duration, at, at)
    return [{"eval": js, "expect": True}, jobs_done()]


@check("discover.home", parts=["discover.home"], timeout=1200)
def home(bed):
    """Home's Continue offers the episode to go on with: the one stopped half way, else the next, latest watched first"""
    with StandIn(bed) as s:
        root = bed.root()
        steps = [
            *seed(bed.library(shows=LIBRARY)), ids(),
            *play("Lantern Harbor", 1),
            *stop_at("Lantern Harbor", 2, 600),
            *play("Salt and Static", 1),
            home_read("first"), page_shot("home", "home-first"),
            *play("Lantern Harbor", 2),
            home_read("second"), page_shot("home", "home-second"),
        ]
        ran, v = run(bed, steps, root, "home")
        ids_ = v["ids"]
        name = {i: t for t, i in ids_.items()}
        first = [(name.get(c["id"]), c["episode"], bool(c["partial"])) for c in v["first"]]
        second = [(name.get(c["id"]), c["episode"], bool(c["partial"])) for c in v["second"]]
        bed.note(f"Continue at first: {first}; after Lantern Harbor 2 was finished: {second}")
        expect(first[:2] == [("Salt and Static", 2, False), ("Lantern Harbor", 2, True)],
               f"Continue reads {first}, wanted Salt and Static 2, then Lantern Harbor 2 where it stopped")
        expect(second[:2] == [("Lantern Harbor", 3, False), ("Salt and Static", 2, False)],
               f"after finishing Lantern Harbor 2, Continue reads {second}, wanted Lantern Harbor 3 first")


# The real providers ----------------------------------------------------------------------------

REAL = {"Sousou no Frieren": 3, "Cowboy Bebop": 2}


def reached(reply):
    return isinstance(reply, dict) and not reply.get("error")


@check("discover.providers", parts=["discover.providers"], timeout=1500)
def providers(bed):
    """Matched on the real AniList, a show fills in its episode titles and stills, and TVmaze and TMDB answer a search by hand"""
    root = bed.root()
    # A search by hand is a job whose results come back as a signal, as the match panel hears them
    listen = {"eval": "(function(){ vars.found = {}; Door.searchFinished.connect(function(job, res){"
                      " vars.found[job] = res }); return true })()"}

    def search(p, q):
        return [{"eval": f"(function(){{ var r = Door.call('SearchProvider', {{provider: '{p}', query: {json.dumps(q)},"
                         f" limit: 5}}); vars.job_{p} = r.reply ? r.reply.job : null; return r }})()"},
                {"until": f"vars.job_{p} === null || vars.found[vars.job_{p}] !== undefined", "timeout": 60000},
                {"eval": f"vars.job_{p} === null ? null : vars.found[vars.job_{p}]", "as": f"search_{p}"}]
    steps = [
        *seed(bed.library(shows=REAL)), ids(),
        door("RefreshSeries", f"{{series: {sid('Sousou no Frieren')}}}", ok=False), jobs_done(300),
        {"eval": "(function(){ var d = Door.call('GetSeries', {series: %s}).reply.detail; return {"
                 " title: d.card.title, community: d.card.community_score, imdb: d.card.imdb_score,"
                 " episodes: d.episodes.map(function(e){ return {n: e.number, title: e.title, still: !!e.still} })} })()"
                 % sid("Sousou no Frieren"), "as": "frieren"},
        listen, *search("Tvmaze", "Cowboy Bebop"), *search("Tmdb", "Cowboy Bebop"),
        {"eval": f"frame.item.go('series', {{id: {sid('Sousou no Frieren')}}}); true"},
        {"until": "driver.item.pageReady('series')", "timeout": 30000}, {"wait": 2500}, {"shot": "frieren"},
    ]
    ran, v = run(bed, steps, root, "providers", timeout=1200)
    fr = v["frieren"]
    (bed.out / "providers.json").write_text(json.dumps(v, indent=1, default=str)[:200000], encoding="utf-8")
    if fr["title"] not in ("Sousou no Frieren", "Frieren: Beyond Journey's End"):
        raise Blocked(f"AniList did not match Frieren (it reads {fr['title']!r}); is AniList reachable?")
    titled = [e["n"] for e in fr["episodes"] if e["title"]]
    stills = [e["n"] for e in fr["episodes"] if e["still"]]
    bed.note(f"Frieren: titles for {titled}, stills for {stills}, community score {fr['community']}")
    problems = []
    if len(titled) < 3:
        problems.append(f"episode titles for only {titled} of 1 to 3")
    if len(stills) < 3:
        problems.append(f"stills for only {stills} of 1 to 3")
    for p in ("Tvmaze", "Tmdb"):
        said = v.get(f"search_{p}")
        text = json.dumps(said)
        bed.note(f"{p} search: {text[:400]}")
        if said is None:
            problems.append(f"{p} search did not start")
        elif "Cowboy Bebop" not in text:
            problems.append(f"{p} search found nothing named Cowboy Bebop: {text[:400]}")
    expect(not problems, "\n".join(problems))
