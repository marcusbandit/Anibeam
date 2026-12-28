"""Stand-ins for the services Anibeam signs in to and reads from: AniList (its GraphQL, its
sign-in page and its picture host) and MyAnimeList (OAuth with plain PKCE, token refresh and the
list API), under their real names and over TLS. The metadata hosts beside them answer 404, so a
check that uses the stand-in sends nothing anywhere else.

    with StandIn(bed) as s:          # a CA made here and trusted, the hosts file pointed home
        bed.drive([...s.sign_in("Anilist")...])
        s.writes("anilist")          # every SaveMediaListEntry, with its variables
        s.fault("mal", "limit", count=1, retry_after=3)

The shows and people are invented (`World`). Nothing here is committed but code: the CA and its
key are made on the runner, in the check's own folder, and taken out of the trust store after.
"""

from __future__ import annotations

import atexit
import http.server
import json
import os
import pathlib
import platform
import secrets
import shutil
import socket
import socketserver
import ssl
import struct
import subprocess
import tempfile
import threading
import time
import urllib.parse
import zlib

from . import graphql
from .checks import Blocked

ANILIST_HOSTS = ("graphql.anilist.co", "anilist.co", "s4.anilist.co")
MAL_HOSTS = ("myanimelist.net", "api.myanimelist.net")
# Asked by the metadata fetch after a match; answered 404 so nothing leaves the runner
QUIET_HOSTS = (
    "api.jikan.moe", "api.ani.zip", "api.tvmaze.com", "api.aniskip.com", "query.wikidata.org",
    "datasets.imdbws.com", "webservice.fanart.tv", "api.themoviedb.org", "thetvdb.com",
)
HOSTS = ANILIST_HOSTS + MAL_HOSTS + QUIET_HOSTS
MARK = "# anibeam-testbed"
CA_NAME = "Anibeam testbed CA"
# The port Anibeam's sign-in listens on, which the apps are registered with
OAUTH_PORT = 53682
DAY = 86400


# The invented world ---------------------------------------------------------------------------

class Show:
    def __init__(self, id, title, *, mal, episodes, status="FINISHED", season="SPRING", year=2024,
                 format="TV", duration=24, genres=(), tags=(), studio="Studio Example", score=70,
                 popularity=1000, aired=None, next_in=None, color="#5d8ae4", english=None,
                 relations=(), similar=()):
        self.id, self.title, self.mal, self.episodes = id, title, mal, episodes
        self.status, self.season, self.year, self.format = status, season, year, format
        self.duration, self.genres, self.tags, self.studio = duration, list(genres), list(tags), studio
        self.score, self.popularity, self.color, self.english = score, popularity, color, english
        # A show on air: how many are out, and when the next one comes, in seconds from the start
        self.aired, self.next_in = aired, next_in
        self.relations, self.similar = list(relations), list(similar)


SEA = dict(genres=["Drama", "Slice of Life"], tags=["Iyashikei", "Coastal"], studio="Harbor Lights")
STEEL = dict(genres=["Action", "Mecha"], tags=["Robots", "Military"], studio="Ironworks Example")

# In the library: folders named after these. The rest are on lists, on air or recommended.
LIBRARY = {"Lantern Harbor": 3, "Clockwork Meadow": 3, "Salt and Static": 2, "Paper Comet": 1}


def catalogue():
    return [
        Show(910001, "Lantern Harbor", mal=810001, episodes=12, season="SPRING", year=2024, score=82,
             popularity=9000, color="#e4a15d", **SEA),
        Show(910002, "Clockwork Meadow", mal=810002, episodes=24, status="RELEASING", season="FALL", year=2026,
             aired=8, next_in=2 * DAY, score=78, popularity=12000, color="#5de4a1", **SEA),
        Show(910003, "Salt and Static", mal=810003, episodes=13, season="FALL", year=2023, score=74,
             popularity=7000, color="#a15de4", **STEEL),
        Show(910004, "Paper Comet", mal=810004, episodes=1, format="MOVIE", duration=100, season="SUMMER",
             year=2025, score=80, popularity=5000, color="#e45d8a", genres=["Drama"], tags=["Space"]),
        Show(910005, "Quiet Orbit", mal=810005, episodes=12, season="WINTER", year=2025, score=79,
             popularity=4000, color="#5d8ae4", **SEA),
        Show(910006, "Tidewater Letters", mal=810006, episodes=11, season="SUMMER", year=2023, score=76,
             popularity=3500, color="#5dc8e4", **SEA),
        Show(910007, "Iron Thicket", mal=810007, episodes=12, season="SPRING", year=2022, score=73,
             popularity=3000, color="#8a8a8a", **STEEL),
        Show(910008, "Rust Choir", mal=810008, episodes=10, season="FALL", year=2021, score=71,
             popularity=2500, color="#c8705d", **STEEL),
        Show(910009, "Velvet Signal", mal=810009, episodes=12, status="RELEASING", season="FALL", year=2026,
             aired=10, next_in=3 * DAY, score=81, popularity=20000, color="#8a5de4", **SEA),
        Show(910010, "Thousand Ferns", mal=810010, episodes=13, status="RELEASING", season="FALL", year=2026,
             aired=9, next_in=4 * DAY + 3600, score=69, popularity=15000, color="#70c85d", **STEEL),
        Show(910011, "Night Tram Diaries", mal=810011, episodes=12, status="RELEASING", season="FALL",
             year=2026, aired=11, next_in=1 * DAY, score=75, popularity=11000, color="#5d5de4", **SEA),
    ]


class World:
    """The shows, the people and their lists, as the stand-ins hold them. A check sets the lists
    it starts from and reads them back after."""

    def __init__(self):
        self.start = int(time.time())
        self.shows = {s.id: s for s in catalogue()}
        self.by_mal = {s.mal: s for s in self.shows.values()}
        self.viewer = {"id": 7001, "name": "Alex Example"}
        self.mal_user = {"id": 8001, "name": "alex_example"}
        # AniList, by media id: status, progress, score100, notes, repeat, startedAt, completedAt
        self.anilist = {}
        # MyAnimeList, by its own id, in its own words
        self.mal = {}
        # Other AniList users' scores out of 100, for the recommender's neighbours
        self.others = {}

    def show(self, title):
        return next(s for s in self.shows.values() if s.title == title)

    def put_anilist(self, title, status, progress=0, score=0, notes=None, repeat=0, started=None, completed=None):
        self.anilist[self.show(title).id] = {
            "status": status, "progress": progress, "score": score, "notes": notes, "repeat": repeat,
            "startedAt": started, "completedAt": completed, "updatedAt": int(time.time()) - 3600,
        }

    def put_mal(self, title, status, watched=0, score=0, comments="", rewatching=False, times=0):
        self.mal[self.show(title).mal] = {
            "status": status, "num_episodes_watched": watched, "score": score, "comments": comments,
            "is_rewatching": rewatching, "num_times_rewatched": times, "start_date": "", "finish_date": "",
            "updated_at": _rfc3339(time.time() - 3600),
        }


def _rfc3339(t):
    return time.strftime("%Y-%m-%dT%H:%M:%S+00:00", time.gmtime(t))


def _fuzzy(d):
    return {"year": None, "month": None, "day": None} if not d else {
        "year": d.get("year"), "month": d.get("month"), "day": d.get("day")}


def _words(text):
    return "".join(c.lower() if c.isalnum() else " " for c in text or "").split()


# AniList ---------------------------------------------------------------------------------------

class AniList:
    def __init__(self, stand):
        self.stand, self.w = stand, stand.world

    def cover(self, s, size="large"):
        return f"https://s4.anilist.co/file/anilistcdn/media/anime/cover/{size}/bx{s.id}.png"

    def airing_times(self, s):
        if s.next_in is None:
            return []
        nxt = self.w.start + s.next_in
        return [(n, nxt + (n - s.aired - 1) * 7 * DAY) for n in range(1, s.episodes + 1)]

    def media(self, s):
        """One show as AniList's Media type has it."""
        times = self.airing_times(s)
        nxt = next(({"episode": n, "airingAt": at, "timeUntilAiring": at - int(time.time())}
                    for n, at in times if at > time.time()), None)
        title = {"romaji": s.title, "english": s.english or s.title, "native": None}
        studio = {"id": zlib.crc32(s.studio.encode()) % 100000, "name": s.studio, "isAnimationStudio": True}
        month = {"WINTER": 1, "SPRING": 4, "SUMMER": 7, "FALL": 10}[s.season]
        tags = [{"name": t, "rank": 90 - 5 * i, "category": "Setting", "isMediaSpoiler": False,
                 "isGeneralSpoiler": False, "isAdult": False} for i, t in enumerate(s.tags)]
        staff = [{"role": "Director", "node": {"id": 50000 + (1 if s.studio == SEA["studio"] else 2),
                                               "name": {"full": "Sam Example"}}}]

        def recs(args):
            nodes = [{"rating": 100 - 10 * i, "mediaRecommendation": self.media(self.w.shows[r])}
                     for i, r in enumerate(s.similar) if r in self.w.shows][: args.get("perPage", 10)]
            return {"nodes": nodes, "edges": [{"node": n} for n in nodes]}

        def relations(args):
            edges = [{"relationType": kind, "node": self.media(self.w.shows[r])} for kind, r in s.relations]
            return {"edges": edges, "nodes": [e["node"] for e in edges]}

        def studios(args):
            return {"nodes": [studio], "edges": [{"isMain": True, "node": studio}]}

        return {
            "id": s.id, "idMal": s.mal, "type": "ANIME", "format": s.format, "status": s.status,
            "episodes": s.episodes, "duration": s.duration, "season": s.season, "seasonYear": s.year,
            "averageScore": s.score, "meanScore": s.score, "popularity": s.popularity, "trending": s.popularity // 100,
            "favourites": s.popularity // 10, "isAdult": False, "genres": s.genres, "synonyms": [],
            "siteUrl": f"https://anilist.co/anime/{s.id}", "title": title,
            "description": lambda args: f"{s.title} is an invented show for Anibeam's testbed.",
            "coverImage": {"large": self.cover(s), "extraLarge": self.cover(s, "extraLarge"), "medium": self.cover(s),
                           "color": s.color},
            "bannerImage": None, "startDate": {"year": s.year, "month": month, "day": 3},
            "endDate": {"year": s.year, "month": month + 2, "day": 20} if s.status == "FINISHED" else _fuzzy(None),
            "nextAiringEpisode": nxt,
            "airingSchedule": lambda args: {"nodes": [{"episode": n, "airingAt": at} for n, at in times]},
            "studios": studios, "tags": tags, "staff": lambda args: {"edges": staff},
            "characters": lambda args: {"edges": []}, "streamingEpisodes": [], "trailer": None,
            "recommendations": recs, "relations": relations,
        }

    def entry(self, media_id, e, user=None):
        s = self.w.shows[media_id]

        def score(args):
            fmt = args.get("format", "POINT_10_DECIMAL")
            return e["score"] if fmt == "POINT_100" else round(e["score"] / 10, 1)

        return {
            "id": media_id * 10 + 1, "mediaId": media_id, "userId": user or self.w.viewer["id"],
            "status": e["status"], "progress": e["progress"], "repeat": e["repeat"], "notes": e["notes"],
            "score": score, "updatedAt": e["updatedAt"], "startedAt": _fuzzy(e["startedAt"]),
            "completedAt": _fuzzy(e["completedAt"]), "media": self.media(s),
        }

    def viewer(self, token):
        if token is None or token not in self.stand.tokens["anilist"]:
            raise graphql.Error("Invalid token", 400)
        return self.w.viewer

    def answer(self, body, token):
        query, variables = body.get("query", ""), body.get("variables") or {}
        authed = token is not None and token in self.stand.tokens["anilist"]
        if token is not None and not authed:
            # A token AniList took back answers 401; one it never issued, 400
            status = 401 if token in self.stand.revoked else 400
            return status, {"data": None, "errors": [{"message": "Invalid token", "status": status}]}, [], "query"

        def need_user(args):
            if not authed:
                raise graphql.Error("Unauthorized.", 401)

        def media_list(args):
            need_user(args)
            if args.get("userId") != self.w.viewer["id"]:
                raise graphql.Error("Private User", 404)
            e = self.w.anilist.get(args.get("mediaId"))
            if e is None:
                raise graphql.Error("Not Found.", 404)
            return self.entry(args["mediaId"], e)

        def collection(args):
            uid = args.get("userId")
            if uid == self.w.viewer["id"]:
                need_user(args)
                entries = [self.entry(m, e) for m, e in self.w.anilist.items()]
            elif uid in self.w.others:
                entries = [{"mediaId": m, "status": "COMPLETED", "repeat": 0, "score": (lambda v: lambda a: v)(v),
                            "media": self.media(self.w.shows[m])} for m, v in self.w.others[uid].items()]
            else:
                raise graphql.Error("Private User", 404)
            groups = {}
            for e in entries:
                groups.setdefault(e["status"], []).append(e)
            return {"lists": [{"name": k.title(), "isCustomList": False, "status": k, "entries": v}
                              for k, v in groups.items()]}

        def one_media(args):
            s = None
            if args.get("id") is not None:
                s = self.w.shows.get(args["id"])
            elif args.get("idMal") is not None:
                s = self.w.by_mal.get(args["idMal"])
            if s is None:
                raise graphql.Error("Not Found.", 404)
            return self.media(s)

        def page(args):
            per = args.get("perPage", 50)
            at = args.get("page", 1)

            def cut(items):
                return items[(at - 1) * per: at * per], len(items) > at * per

            def media(a):
                found = list(self.w.shows.values())
                if a.get("search"):
                    want = set(_words(a["search"]))
                    found = [s for s in found if want and want <= set(_words(s.title))]
                if a.get("id_in") is not None:
                    found = [s for s in found if s.id in a["id_in"]]
                if a.get("status"):
                    found = [s for s in found if s.status == a["status"]]
                if a.get("season"):
                    found = [s for s in found if s.season == a["season"]]
                if a.get("seasonYear"):
                    found = [s for s in found if s.year == a["seasonYear"]]
                if a.get("format_in"):
                    found = [s for s in found if s.format in a["format_in"]]
                if "POPULARITY_DESC" in str(a.get("sort", "")):
                    found.sort(key=lambda s: -s.popularity)
                return [self.media(s) for s in cut(found)[0]]

            def schedules(a):
                rows = []
                for s in self.w.shows.values():
                    for n, t in self.airing_times(s):
                        if a.get("airingAt_greater", 0) < t < a.get("airingAt_lesser", 1 << 40):
                            rows.append({"episode": n, "airingAt": t, "mediaId": s.id, "media": self.media(s)})
                rows.sort(key=lambda r: -r["airingAt"])
                return cut(rows)[0]

            def raters(a):
                rows = [{"userId": u, "score": (lambda v: lambda x: v)(v[a["mediaId"]]), "status": "COMPLETED"}
                        for u, v in self.w.others.items() if a.get("mediaId") in v]
                return rows[:per]

            return {"pageInfo": {"hasNextPage": False, "total": 0, "currentPage": at, "perPage": per},
                    "media": media, "airingSchedules": schedules, "mediaList": raters}

        def save(args):
            need_user(args)
            mid = args.get("mediaId")
            if mid not in self.w.shows:
                raise graphql.Error("validation", 400)
            e = self.w.anilist.setdefault(mid, {"status": "CURRENT", "progress": 0, "score": 0, "notes": None,
                                                "repeat": 0, "startedAt": None, "completedAt": None, "updatedAt": 0})
            for key in ("status", "progress", "notes", "repeat", "startedAt", "completedAt"):
                if key in args:
                    e[key] = args[key]
            if "scoreRaw" in args:
                e["score"] = args["scoreRaw"] or 0
            e["updatedAt"] = int(time.time())
            return self.entry(mid, e)

        roots = {"Viewer": lambda a: self.viewer(token), "MediaList": media_list, "MediaListCollection": collection,
                 "Media": one_media, "Page": page, "SaveMediaListEntry": save}
        try:
            kind, ops, data, errors = graphql.execute(query, variables, roots)
        except graphql.Error as e:
            return 400, {"data": None, "errors": [{"message": str(e.args[0]), "status": 400}]}, [], "query"
        if errors:
            status = errors[0].get("status", 400)
            return (status if status >= 400 else 400), {"data": data, "errors": errors}, ops, kind
        return 200, {"data": data}, ops, kind


# MyAnimeList -----------------------------------------------------------------------------------

MAL_STATUS = {"FINISHED": "finished_airing", "RELEASING": "currently_airing", "NOT_YET_RELEASED": "not_yet_aired"}


class Mal:
    def __init__(self, stand):
        self.stand, self.w = stand, stand.world

    def list_status(self, e):
        return dict(e)

    def anime(self, s, fields):
        out = {"id": s.mal, "title": s.title, "num_episodes": s.episodes, "status": MAL_STATUS[s.status],
               "mean": s.score / 10, "main_picture": {"medium": None, "large": None}}
        e = self.w.mal.get(s.mal)
        if e is not None and "my_list_status" in fields:
            out["my_list_status"] = self.list_status(e)
        return out

    def token(self, form):
        """The code exchange and the refresh, checked the way MyAnimeList checks them."""
        stand = self.stand
        grant = form.get("grant_type")
        if grant == "authorization_code":
            code = stand.codes.pop(form.get("code"), None)
            if code is None:
                return 400, {"error": "invalid_grant", "message": "The authorization code is wrong or used"}
            for key, want in (("client_id", code["client_id"]), ("redirect_uri", code["redirect_uri"]),
                              ("code_verifier", code["challenge"])):
                if form.get(key) != want:
                    stand.problem(f"token exchange: {key} was {form.get(key)!r}, the authorize step had {want!r}")
                    return 400, {"error": "invalid_grant", "message": f"{key} does not match"}
        elif grant == "refresh_token":
            if form.get("refresh_token") not in stand.refresh_tokens:
                return 400, {"error": "invalid_grant", "message": "The refresh token is invalid"}
            stand.refresh_tokens.discard(form["refresh_token"])
            # A refresh ends the old access token, as MyAnimeList's does
            stand.tokens["mal"].clear()
        else:
            return 400, {"error": "unsupported_grant_type"}
        access, refresh = "mal-" + secrets.token_hex(16), "malr-" + secrets.token_hex(16)
        stand.tokens["mal"].add(access)
        stand.refresh_tokens.add(refresh)
        return 200, {"token_type": "Bearer", "expires_in": stand.mal_expires_in.pop(0) if stand.mal_expires_in else 2678400,
                     "access_token": access, "refresh_token": refresh}

    def api(self, method, path, query, form, token):
        if token not in self.stand.tokens["mal"]:
            return 401, {"error": "invalid_token", "message": "The access token is invalid"}
        parts = path.strip("/").split("/")  # v2, ...
        fields = query.get("fields", "")
        if parts[1:3] == ["users", "@me"] and len(parts) == 3:
            return 200, dict(self.w.mal_user)
        if parts[1:4] == ["users", "@me", "animelist"]:
            data = [{"node": {"id": m, "title": self.w.by_mal[m].title}, "list_status": self.list_status(e)}
                    for m, e in self.w.mal.items()]
            return 200, {"data": data, "paging": {}}
        if parts[1] == "anime" and len(parts) >= 3 and parts[2].isdigit():
            s = self.w.by_mal.get(int(parts[2]))
            if s is None:
                return 404, {"error": "not_found"}
            if len(parts) == 3 and method == "GET":
                return 200, self.anime(s, fields)
            if parts[3:] == ["my_list_status"] and method == "PATCH":
                e = self.w.mal.setdefault(s.mal, {
                    "status": "watching", "num_episodes_watched": 0, "score": 0, "comments": "",
                    "is_rewatching": False, "num_times_rewatched": 0, "start_date": "", "finish_date": ""})
                for key, value in form.items():
                    if key in ("num_watched_episodes", "num_episodes_watched"):
                        e["num_episodes_watched"] = int(value)
                    elif key in ("score", "num_times_rewatched", "priority", "rewatch_value"):
                        e[key] = int(value)
                    elif key == "is_rewatching":
                        e[key] = value == "true"
                    else:
                        e[key] = value
                e["updated_at"] = _rfc3339(time.time())
                return 200, self.list_status(e)
            if parts[3:] == ["my_list_status"] and method == "DELETE":
                self.w.mal.pop(s.mal, None)
                return 200, []
        return 404, {"error": "not_found"}


# Pictures --------------------------------------------------------------------------------------

def png(width, height, colour):
    """A poster: the show's colour with a lighter band across it."""
    r, g, b = (int(colour[i:i + 2], 16) for i in (1, 3, 5))
    rows = []
    for y in range(height):
        row = bytearray([0])
        for x in range(width):
            light = abs((x + y) % 120 - 60) < 14
            row += bytes((min(255, r + 60), min(255, g + 60), min(255, b + 60)) if light else (r, g, b))
        rows.append(bytes(row))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"".join(rows), 6)) + chunk(b"IEND", b""))


# The servers -----------------------------------------------------------------------------------

class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    timeout = 90
    stand = None  # set on the subclass each StandIn makes

    def setup(self):
        super().setup()
        if isinstance(self.request, ssl.SSLSocket):
            self.request.do_handshake()

    def log_message(self, *args):
        pass

    def do_GET(self):
        self.serve()

    def do_POST(self):
        self.serve()

    def do_PATCH(self):
        self.serve()

    def do_DELETE(self):
        self.serve()

    def send(self, status, body, kind="application/json", headers=()):
        data = body if isinstance(body, bytes) else (json.dumps(body) if not isinstance(body, str) else body).encode()
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        for k, v in headers:
            self.send_header(k, str(v))
        self.end_headers()
        self.wfile.write(data)

    def serve(self):
        stand = self.stand
        host = (self.headers.get("Host") or "").split(":")[0].lower()
        url = urllib.parse.urlsplit(self.path)
        query = dict(urllib.parse.parse_qsl(url.query))
        raw = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        auth = self.headers.get("Authorization") or ""
        token = auth[7:] if auth.lower().startswith("bearer ") else None
        service = "anilist" if host in ("graphql.anilist.co", "anilist.co") else "mal" if host in MAL_HOSTS else (
            "picture" if host == "s4.anilist.co" else "quiet")
        rec = {"at": time.monotonic(), "wall": time.time(), "service": service, "host": host,
               "method": self.command, "path": url.path, "query": query, "token": token}
        try:
            if self.headers.get("Content-Type", "").startswith("application/json") and raw:
                rec["body"] = json.loads(raw)
            elif raw:
                rec["form"] = dict(urllib.parse.parse_qsl(raw.decode()))
        except ValueError:
            rec["body"] = raw[:500].decode("utf-8", "replace")
        fault = stand.take_fault(service)
        if fault:
            rec["fault"] = fault["mode"]
            stand.record(rec)
            mode = fault["mode"]
            if mode == "down":
                self.close_connection = True
                self.connection.shutdown(socket.SHUT_RDWR)
                return
            if mode == "slow":
                time.sleep(fault.get("delay", 20))
            elif mode == "limit":
                rec["status"] = 429
                body = {"data": None, "errors": [{"message": "Too Many Requests.", "status": 429}]}
                return self.send(429, body, headers=[("Retry-After", fault.get("retry_after", 2)),
                                                     ("X-RateLimit-Remaining", 0)])
            elif mode == "error":
                rec["status"] = fault.get("status", 502)
                return self.send(rec["status"], "<html><body><h1>Bad gateway</h1></body></html>", "text/html")
            elif mode == "garbage":
                rec["status"] = 200
                return self.send(200, "<html>{ this is not json", "application/json")
            elif mode == "signed_out":
                stand.revoked |= stand.tokens[service]
                stand.tokens[service].clear()
        else:
            stand.record(rec)
        try:
            status, body, headers, kind = self.route(service, host, url.path, query, rec, token)
        except Exception as e:  # the stand-in's own fault: say so loudly
            stand.problem(f"the stand-in broke on {host}{url.path}: {e!r}")
            status, body, headers, kind = 500, {"error": repr(e)}, [], "application/json"
        rec["status"] = status
        self.send(status, body, kind, headers)

    def route(self, service, host, path, query, rec, token):
        stand = self.stand
        if service == "anilist" and host == "graphql.anilist.co" and self.command == "POST":
            body = rec.get("body") if isinstance(rec.get("body"), dict) else {}
            limit = stand.anilist_limit
            since = max(rec["at"] - 60, stand.limit_since)
            recent = [r for r in stand.log if r["service"] == "anilist" and r["at"] > since and not r.get("fault")]
            if len(recent) > limit:
                stand.over_limit.append(rec["at"])
                rec["over_limit"] = True
                wait = max(1, int(60 - (rec["at"] - recent[0]["at"])))
                return 429, {"data": None, "errors": [{"message": "Too Many Requests.", "status": 429}]}, [
                    ("Retry-After", wait), ("X-RateLimit-Limit", limit), ("X-RateLimit-Remaining", 0)], "application/json"
            with stand.lock:
                status, answer, ops, kind = stand.anilist.answer(body, token)
            rec["ops"], rec["kind"] = ops, kind
            rec["variables"] = body.get("variables") or {}
            if answer.get("errors"):
                rec["errors"] = answer["errors"]
            headers = [("X-RateLimit-Limit", limit), ("X-RateLimit-Remaining", max(0, limit - len(recent)))]
            return status, answer, headers, "application/json"
        if service == "anilist":
            return 404, "<html>Not here</html>", [], "text/html"
        if service == "picture":
            name = path.rsplit("/", 1)[-1]
            sid = int("".join(c for c in name if c.isdigit()) or 0)
            show = stand.world.shows.get(sid)
            if show is None:
                return 404, b"", [], "image/png"
            return 200, stand.picture(show.color), [], "image/png"
        if service == "mal":
            with stand.lock:
                if host == "myanimelist.net" and path == "/v1/oauth2/token" and self.command == "POST":
                    rec["grant"] = rec.get("form", {}).get("grant_type")
                    status, body = stand.mal.token(rec.get("form", {}))
                else:
                    status, body = stand.mal.api(self.command, path, query, rec.get("form", {}), token)
            return status, body, [], "application/json"
        return 404, {"error": "not here"}, [], "application/json"


class Control(http.server.BaseHTTPRequestHandler):
    """Plain HTTP on 127.0.0.1 for what a drive script cannot do in the app: the person's part of
    a sign-in in a browser, and turning faults on and off at the right step."""
    protocol_version = "HTTP/1.1"
    stand = None

    def log_message(self, *args):
        pass

    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        q = dict(urllib.parse.parse_qsl(url.query))
        status, body = 404, {"error": "unknown"}
        if url.path == "/approve":
            status, body = self.stand.approve(q.get("url", ""), deny=q.get("deny") == "1")
        elif url.path == "/fault":
            self.stand.fault(q["service"], q["mode"], count=int(q["count"]) if q.get("count") else None,
                             retry_after=float(q.get("retry_after", 2)), delay=float(q.get("delay", 20)),
                             status=int(q.get("status", 502)), after=int(q.get("after", 0)))
            status, body = 200, {"ok": True}
        elif url.path == "/clear":
            self.stand.clear()
            status, body = 200, {"ok": True}
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


class TLSServer(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, address, handler, context, family):
        self.address_family = family
        self.context = context
        super().__init__(address, handler)

    def server_bind(self):
        if self.address_family == socket.AF_INET6:
            # The IPv4 server holds the other half on a wildcard address
            self.socket.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
        super().server_bind()

    def get_request(self):
        sock, addr = self.socket.accept()
        # The handshake runs in the request's own thread, so a client that stalls holds only that
        return self.context.wrap_socket(sock, server_side=True, do_handshake_on_connect=False), addr

    def handle_error(self, request, client_address):
        pass


class PlainServer(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True


# Setting the runner up -------------------------------------------------------------------------

def _run(args, sudo=False, check=True, input=None):
    if sudo and platform.system() != "Windows":
        args = ["sudo", "-n", *args]
    env = dict(os.environ, MSYS_NO_PATHCONV="1", MSYS2_ARG_CONV_EXCL="*")
    try:
        done = subprocess.run([str(a) for a in args], capture_output=True, text=True, input=input, env=env, timeout=120)
    except subprocess.TimeoutExpired:
        if not check:
            return None
        raise Blocked(f"{' '.join(map(str, args))[:200]} did not finish in two minutes")
    if check and done.returncode:
        raise Blocked(f"{' '.join(map(str, args))[:200]} failed: {(done.stdout + done.stderr)[-800:]}")
    return done


def make_certs(folder: pathlib.Path):
    """A CA and one server certificate for every host, made with the runner's openssl."""
    if not shutil.which("openssl"):
        raise Blocked("this runner has no openssl to make a certificate with")
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "ca.cnf").write_text(
        "[req]\nprompt = no\ndistinguished_name = dn\nx509_extensions = v3_ca\n"
        f"[dn]\nCN = {CA_NAME}\nO = Anibeam testbed\n"
        "[v3_ca]\nbasicConstraints = critical, CA:TRUE\nkeyUsage = critical, keyCertSign, cRLSign\n"
        "subjectKeyIdentifier = hash\n", encoding="utf-8")
    sans = ",".join(f"DNS:{h}" for h in HOSTS)
    (folder / "leaf.cnf").write_text(
        "[req]\nprompt = no\ndistinguished_name = dn\n[dn]\nCN = graphql.anilist.co\nO = Anibeam testbed\n"
        "[v3_leaf]\nbasicConstraints = critical, CA:FALSE\nkeyUsage = critical, digitalSignature, keyEncipherment\n"
        f"extendedKeyUsage = serverAuth\nsubjectAltName = {sans}\nsubjectKeyIdentifier = hash\n"
        "authorityKeyIdentifier = keyid\n", encoding="utf-8")
    f = {n: str(folder / n) for n in ("ca.cnf", "ca.key", "ca.pem", "leaf.cnf", "leaf.key", "leaf.csr", "leaf.pem")}
    _run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-sha256", "-days", "7", "-config", f["ca.cnf"],
          "-keyout", f["ca.key"], "-out", f["ca.pem"]])
    _run(["openssl", "req", "-new", "-newkey", "rsa:2048", "-nodes", "-sha256", "-config", f["leaf.cnf"],
          "-keyout", f["leaf.key"], "-out", f["leaf.csr"]])
    _run(["openssl", "x509", "-req", "-sha256", "-days", "7", "-in", f["leaf.csr"], "-CA", f["ca.pem"], "-CAkey",
          f["ca.key"], "-set_serial", str(secrets.randbits(63)), "-extfile", f["leaf.cnf"], "-extensions", "v3_leaf",
          "-out", f["leaf.pem"]])
    return folder / "ca.pem", folder / "leaf.pem", folder / "leaf.key"


def trust(ca: pathlib.Path):
    system = platform.system()
    if system == "Linux":
        _run(["cp", ca, "/usr/local/share/ca-certificates/anibeam-testbed.crt"], sudo=True)
        _run(["update-ca-certificates"], sudo=True)
    elif system == "Darwin":
        # Without this, changing trust settings waits for a password dialog nobody can answer
        _run(["security", "authorizationdb", "write", "com.apple.trust-settings.admin", "allow"], sudo=True,
             check=False)
        _run(["security", "add-trusted-cert", "-d", "-r", "trustRoot", "-k", "/Library/Keychains/System.keychain",
              ca], sudo=True)
    else:
        _run(["certutil", "-addstore", "-f", "Root", ca])


def untrust(ca: pathlib.Path):
    system = platform.system()
    if system == "Linux":
        _run(["rm", "-f", "/usr/local/share/ca-certificates/anibeam-testbed.crt"], sudo=True, check=False)
        _run(["update-ca-certificates", "--fresh"], sudo=True, check=False)
    elif system == "Darwin":
        _run(["security", "remove-trusted-cert", "-d", ca], sudo=True, check=False)
        _run(["security", "delete-certificate", "-c", CA_NAME, "/Library/Keychains/System.keychain"], sudo=True,
             check=False)
    else:
        _run(["certutil", "-delstore", "Root", CA_NAME], check=False)


_runner_certs: tuple | None = None


def runner_certs():
    """One CA a runner, trusted once and taken back when the run ends: macOS is slow to change trust."""
    global _runner_certs
    if _runner_certs is None:
        ca, cert, key = make_certs(pathlib.Path(tempfile.mkdtemp(prefix="anibeam-standin-")))
        trust(ca)
        atexit.register(untrust, ca)
        _runner_certs = (ca, cert, key)
    return _runner_certs


def hosts_file() -> pathlib.Path:
    if platform.system() == "Windows":
        return pathlib.Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "drivers" / "etc" / "hosts"
    return pathlib.Path("/etc/hosts")


def write_hosts(text: str, scratch: pathlib.Path):
    target = hosts_file()
    if platform.system() == "Windows":
        target.write_text(text, encoding="utf-8")
        _run(["ipconfig", "/flushdns"], check=False)
        return
    scratch.write_text(text, encoding="utf-8")
    _run(["cp", scratch, target], sudo=True)
    flush_dns()


def resolver_state():
    """What the resolver and the hosts file say, for a Blocked line."""
    try:
        said = socket.getaddrinfo("graphql.anilist.co", 443, type=socket.SOCK_STREAM)
        said = sorted({a[4][0] for a in said})
    except OSError as e:
        said = str(e)
    ours = [l for l in hosts_file().read_text("utf-8", "replace").splitlines() if l.endswith(MARK)]
    text = f"getaddrinfo says {said}; the hosts file has {len(ours)} of our lines"
    if platform.system() == "Darwin":
        done = _run(["dscacheutil", "-q", "host", "-a", "name", "graphql.anilist.co"], check=False)
        if done is not None:
            text += f"; dscacheutil says {' '.join(done.stdout.split())[:200]}"
    return text


def flush_dns():
    if platform.system() == "Darwin":
        _run(["dscacheutil", "-flushcache"], sudo=True, check=False)
        _run(["killall", "-HUP", "mDNSResponder"], sudo=True, check=False)


def point_hosts(scratch: pathlib.Path, on: bool):
    lines = [l for l in hosts_file().read_text("utf-8", "replace").splitlines() if not l.endswith(MARK)]
    if on:
        lines += [f"127.0.0.1 {h} {MARK}" for h in HOSTS] + [f"::1 {h} {MARK}" for h in HOSTS]
    write_hosts("\n".join(lines) + "\n", scratch)


# The stand-in ----------------------------------------------------------------------------------

class StandIn:
    def __init__(self, bed, world: World | None = None):
        self.bed, self.world = bed, world or World()
        self.folder = bed.work / "standin"
        self.lock = threading.RLock()
        self.log, self.problems, self.over_limit = [], [], []
        self.faults = {"anilist": [], "mal": [], "picture": [], "quiet": []}
        self.tokens = {"anilist": set(), "mal": set(), "picture": set(), "quiet": set()}
        self.codes, self.refresh_tokens, self.revoked = {}, set(), set()
        self.authorized = []
        self.anilist_limit, self.limit_since = 90, 0.0
        # What MyAnimeList's token replies say about expiry, in turn; a month after these
        self.mal_expires_in = []
        self.anilist, self.mal = AniList(self), Mal(self)
        self._pictures, self.servers = {}, []

    # set-up
    def __enter__(self):
        try:
            self.start()
        except BaseException:
            self.stop()
            raise
        return self

    def __exit__(self, *exc):
        self.stop()

    def start(self):
        self.folder.mkdir(parents=True, exist_ok=True)
        ca, cert, key = runner_certs()
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        handler = type("Bound", (Handler,), {"stand": self})
        if platform.system() == "Linux":
            _run(["sysctl", "-w", "net.ipv4.ip_unprivileged_port_start=0"], sudo=True)
        # macOS lets a user take a low port only on the wildcard address
        wild = platform.system() == "Darwin"
        families = [(socket.AF_INET, "0.0.0.0" if wild else "127.0.0.1")]
        if socket.has_ipv6:
            families.append((socket.AF_INET6, "::" if wild else "::1"))
        for family, address in families:
            try:
                server = TLSServer((address, 443), handler, context, family)
            except OSError as e:
                if family == socket.AF_INET:
                    raise Blocked(f"the stand-in could not listen on {address}:443: {e}")
                continue
            self.servers.append(server)
            threading.Thread(target=server.serve_forever, daemon=True).start()
        control = PlainServer(("127.0.0.1", 0), type("BoundControl", (Control,), {"stand": self}))
        self.servers.append(control)
        threading.Thread(target=control.serve_forever, daemon=True).start()
        self.control = f"http://127.0.0.1:{control.server_address[1]}"
        point_hosts(self.folder / "hosts", True)
        self.pointed = True
        # macOS's resolver can read the hosts file mid-write and keep that; write it again every few seconds
        began = time.monotonic()
        nudged = began
        while time.monotonic() < began + 90:
            try:
                if socket.gethostbyname("graphql.anilist.co") == "127.0.0.1":
                    break
            except OSError:
                pass
            if time.monotonic() - nudged > 5:
                point_hosts(self.folder / "hosts", True)
                nudged = time.monotonic()
            time.sleep(0.5)
        else:
            raise Blocked("the hosts file did not take: graphql.anilist.co is not 127.0.0.1 here; " + resolver_state())
        if time.monotonic() - began > 3:
            self.bed.note(f"the hosts file took {time.monotonic() - began:.0f} s to take")
        if platform.system() == "Linux":
            # Python reads the same bundle as the app here, so this is the trust the app will meet
            try:
                with socket.create_connection(("graphql.anilist.co", 443), timeout=10) as raw:
                    with ssl.create_default_context().wrap_socket(raw, server_hostname="graphql.anilist.co"):
                        pass
            except (OSError, ssl.SSLError) as e:
                raise Blocked(f"the system does not trust the stand-in's CA: {e}")
        self.log.clear()

    def stop(self):
        for server in self.servers:
            server.shutdown()
            server.server_close()
        self.servers = []
        if getattr(self, "pointed", False):
            point_hosts(self.folder / "hosts", False)
            self.pointed = False
        (self.bed.out / "standin.json").write_text(json.dumps(self.public_log(), indent=1, default=str),
                                                    encoding="utf-8")

    # what was received
    def record(self, rec):
        with self.lock:
            self.log.append(rec)

    def problem(self, text):
        with self.lock:
            self.problems.append(text)

    def public_log(self):
        """The log as the check's folder keeps it: tokens shortened."""
        out = []
        for r in self.log:
            r = dict(r)
            if r.get("token"):
                r["token"] = r["token"][:8] + "..."
            out.append(r)
        return {"requests": out, "problems": self.problems, "over_limit": len(self.over_limit),
                "anilist": {str(k): v for k, v in self.world.anilist.items()},
                "mal": {str(k): v for k, v in self.world.mal.items()}}

    def requests(self, service, since=0):
        return [r for r in self.log[since:] if r["service"] == service]

    def writes(self, service, since=0):
        """Every write that reached the list and was answered 200: AniList's SaveMediaListEntry
        with its variables, MyAnimeList's PATCH with its form."""
        if service == "anilist":
            return [r["variables"] for r in self.requests("anilist", since)
                    if "SaveMediaListEntry" in r.get("ops", ()) and r.get("status") == 200]
        return [dict(r.get("form", {}), _anime=int(r["path"].split("/")[3])) for r in self.requests("mal", since)
                if r["method"] == "PATCH" and r.get("status") == 200]

    def mark(self):
        """Where the log is now, for `since=`."""
        return len(self.log)

    # what the person and the network do
    def fault(self, service, mode, count=None, retry_after=2.0, delay=20.0, status=502, after=0):
        """The next `count` requests to the service (every one, with None) go wrong this way:
        down, slow, limit, error, garbage, or signed_out, once `after` more have gone through.
        `ok` clears it."""
        with self.lock:
            self.faults[service] = [] if mode == "ok" else [
                {"mode": mode, "left": count, "retry_after": retry_after, "delay": delay, "status": status,
                 "after": after}]

    def take_fault(self, service):
        with self.lock:
            queue = self.faults.get(service) or []
            if not queue:
                return None
            f = queue[0]
            if f["after"] > 0:
                f["after"] -= 1
                return None
            if f["left"] is not None:
                f["left"] -= 1
                if f["left"] <= 0:
                    queue.pop(0)
            return dict(f)

    def set_limit(self, per_minute):
        """AniList's limit a minute from now on, as its headers will say: 90, or 30 degraded."""
        with self.lock:
            self.anilist_limit, self.limit_since = per_minute, time.monotonic()

    def clear(self):
        with self.lock:
            for k in self.faults:
                self.faults[k] = []

    def picture(self, colour):
        if colour not in self._pictures:
            self._pictures[colour] = png(230, 325, colour)
        return self._pictures[colour]

    def approve(self, open_url, deny=False):
        """The person at the sign-in page signs in and allows Anibeam. Answers where the browser
        goes next, as the provider's redirect would."""
        url = urllib.parse.urlsplit(open_url)
        q = dict(urllib.parse.parse_qsl(url.query))
        self.authorized.append({"host": url.hostname, "path": url.path, "params": sorted(q)})
        if url.hostname == "anilist.co" and url.path == "/api/v2/oauth/authorize":
            extra = sorted(set(q) - {"client_id", "response_type"})
            if extra:
                self.problem(f"AniList's authorize page refuses {extra}, and the app sent them")
            if q.get("response_type") != "token" or not q.get("client_id"):
                self.problem(f"AniList's implicit grant wants response_type=token and a client_id: {sorted(q)}")
                return 400, {"error": "unsupported_grant_type"}
            redirect = f"http://127.0.0.1:{OAUTH_PORT}/callback"
            if deny:
                return 200, {"location": f"{redirect}?error=access_denied"}
            token = "al-" + secrets.token_hex(24)
            with self.lock:
                self.tokens["anilist"].add(token)
            return 200, {"location": f"{redirect}#access_token={token}&token_type=Bearer&expires_in=31536000"}
        if url.hostname == "myanimelist.net" and url.path == "/v1/oauth2/authorize":
            for key in ("response_type", "client_id", "redirect_uri", "state", "code_challenge"):
                if not q.get(key):
                    self.problem(f"MyAnimeList's authorize step has no {key}")
                    return 400, {"error": "invalid_request", "missing": key}
            if q.get("code_challenge_method", "plain") != "plain":
                self.problem(f"MyAnimeList only takes plain PKCE and the app asked {q['code_challenge_method']}")
            if q["response_type"] != "code":
                self.problem(f"MyAnimeList wants response_type=code, not {q['response_type']}")
            challenge = q["code_challenge"]
            if not 43 <= len(challenge) <= 128:
                self.problem(f"a PKCE verifier is 43 to 128 characters and this one is {len(challenge)}")
            if deny:
                return 200, {"location": f"{q['redirect_uri']}?error=access_denied&state={q['state']}"}
            code = "code-" + secrets.token_hex(12)
            with self.lock:
                self.codes[code] = {"client_id": q["client_id"], "redirect_uri": q["redirect_uri"],
                                    "challenge": challenge}
            sep = "&" if "?" in q["redirect_uri"] else "?"
            return 200, {"location": f"{q['redirect_uri']}{sep}code={code}&state={urllib.parse.quote(q['state'])}"}
        self.problem(f"the app opened a sign-in page nobody knows: {url.hostname}{url.path}")
        return 404, {"error": "unknown page"}

    # drive steps
    def http(self, url_js: str, as_: str) -> list:
        """Steps that GET a URL (a JS expression) from inside the app, as a browser tab would, and
        wait for the answer: vars[as_] = {status, body}."""
        return [
            {"eval": f"(function(){{ vars.{as_} = null; var x = new XMLHttpRequest();"
                     f" x.onreadystatechange = function(){{ if (x.readyState === 4) vars.{as_} ="
                     f" {{status: x.status, body: String(x.responseText).slice(0, 4000)}} }};"
                     f" x.open('GET', {url_js}); x.send(); return true }})()"},
            {"until": f"vars.{as_} !== null", "timeout": 60000},
        ]

    def set_fault(self, service, mode, count=None, retry_after=2, delay=20, status=502, after=0) -> list:
        """Steps that turn a fault on (or off, with "ok") at this point of a drive script."""
        args = urllib.parse.urlencode({k: v for k, v in dict(service=service, mode=mode, count=count, after=after,
                                       retry_after=retry_after, delay=delay, status=status).items() if v is not None})
        return self.http(json.dumps(f"{self.control}/fault?{args}"), "faultset")

    def sign_in(self, tracker: str, deny=False) -> list:
        """The whole sign-in as a person does it: Settings, Accounts, the tracker's Link button,
        then the browser part (the provider's page approved, its redirect followed back into the
        app's own listener). Ends with vars.signin = {stage, status, body} from the last tab."""
        approve = f"{self.control}/approve?deny={'1' if deny else '0'}&url="
        browser = (
            "(function(){ vars.signin = null; var t = %s;"
            " function get(u, done){ var x = new XMLHttpRequest(); x.onreadystatechange = function(){"
            "   if (x.readyState === 4) done(x.status, String(x.responseText)) }; x.open('GET', u); x.send() }"
            " var open = frame.item.signInUrls[t];"
            " get(%s + encodeURIComponent(open), function(s, b){"
            "   if (s !== 200) { vars.signin = {stage: 'approve', status: s, body: b}; return }"
            "   var loc = JSON.parse(b).location, hash = loc.indexOf('#');"
            "   if (hash < 0) { get(loc, function(s2, b2){ vars.signin = {stage: 'done', status: s2, body: b2.slice(0, 3000)} }); return }"
            "   var base = loc.slice(0, hash);"
            "   get(base, function(s1, b1){"
            "     if (b1.indexOf('location.replace') < 0) { vars.signin = {stage: 'forwarder', status: s1, body: b1.slice(0, 600)}; return }"
            "     get(base + '?' + loc.slice(hash + 1), function(s2, b2){ vars.signin = {stage: 'done', status: s2, body: b2.slice(0, 3000)} })"
            "   }) });"
            " return open })()"
        ) % (json.dumps(tracker), json.dumps(approve))
        return [
            {"page": "settings", "props": {"tab": "tracking"}, "shot": f"{tracker.lower()}-before", "timeout": 30000},
            {"click": f"tracker-{tracker}-connect"},
            {"until": f"!!frame.item.signInUrls[{json.dumps(tracker)}]", "timeout": 20000},
            {"wait": 400},
            {"shot": f"{tracker.lower()}-waiting"},
            {"eval": browser, "as": "opened"},
            {"until": "vars.signin !== null", "timeout": 90000},
            {"eval": "vars.signin", "as": "tab"},
        ]


def credentials_step(tracker: str) -> dict:
    """A build made without the project's own app registration needs an id pasted first; one
    with it uses its own. Either way the stand-in takes it."""
    key = tracker.lower()
    return {"eval": (
        "(function(){ var a = Door.call('GetTrackers', {}).reply.state.%s;"
        " if (!a.bundled_credentials && !a.client_id)"
        "   Door.call('SetTrackerCredentials', {tracker: %s, client_id: 'bed-%s-app', client_secret: null});"
        " a = Door.call('GetTrackers', {}).reply.state.%s; return a.bundled_credentials || a.client_id !== '' })()"
    ) % (key, json.dumps(tracker), key, key), "expect": True}
