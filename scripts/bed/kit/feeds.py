"""A release search on loopback that answers as RSS, as Torznab and as JSON, over invented
releases of clips made on the runner, and serves the .torrent files and signed source lists
too. It counts every request, so a check can tell which source was asked."""

import base64
import email.utils
import json
import re
import ssl
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from xml.sax.saxutils import escape

from . import ed25519

NS = "https://feed.example/ns"
TORZNAB = "http://torznab.com/schemas/2015/feed"


class Release:
    """One entry of the search. `torrent` is a kit.torrents.Torrent, or None for an entry with
    nothing behind it (a link nobody seeds)."""

    def __init__(self, title, torrent=None, *, size=None, seeders=10, leechers=1, downloads=100,
                 published=None, magnet=False):
        self.title, self.torrent = title, torrent
        self.size = size if size is not None else (torrent.size if torrent else 300 * 2**20)
        self.seeders, self.leechers, self.downloads = seeders, leechers, downloads
        self.published = published or time.time()
        self.magnet = magnet
        self.hash = torrent.hash if torrent else re.sub(r"[^0-9a-f]", "", (title.encode().hex() * 2))[:40]


def fetch_js(url: str, into: str) -> list:
    """Drive steps that GET `url` and leave its body in vars[into]."""
    return [{"eval": f"(function(){{ vars[{json.dumps(into)}] = undefined; var x = new XMLHttpRequest();"
                     f" x.onreadystatechange = function() {{ if (x.readyState === 4) vars[{json.dumps(into)}] = x.status + ' ' + x.responseText }};"
                     f" x.open('GET', {json.dumps(url)}); x.send(); return true }})()"},
            {"until": f"vars[{json.dumps(into)}] !== undefined", "timeout": 10000}]


def words(text: str) -> list[str]:
    return [w for w in re.split(r"[^0-9a-z]+", text.lower()) if w]


class Feeds:
    def __init__(self, tls=None):
        self.releases: list[Release] = []
        self.known: dict[str, Release] = {}
        self.hits: list[tuple[str, str]] = []
        self.files: dict[str, bytes] = {}
        self.pending: dict[str, Release] = {}
        self.serving: dict[str, bytes] = {}
        self.down = False
        self.lock = threading.Lock()
        feeds = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def reply(self, body, kind, code=200):
                body = body.encode("utf-8") if isinstance(body, str) else body
                self.send_response(code)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def control(self, what, q):
                """What a drive step asks of the world: how often a path was asked, a
                release posted now, the search down or up."""
                if what == "hits":
                    self.reply(str(feeds.asked(q.get("path", ""))), "text/plain")
                elif what == "post" and q.get("key") in feeds.pending:
                    r = feeds.pending.pop(q["key"])
                    r.published = time.time()
                    feeds.add(r)
                    self.reply("posted", "text/plain")
                elif what == "serve" and q.get("which") in feeds.serving:
                    feeds.files["list.json"] = feeds.serving[q["which"]]
                    self.reply("ok", "text/plain")
                elif what == "down":
                    feeds.down = q.get("on") == "1"
                    self.reply("ok", "text/plain")
                else:
                    self.send_error(404)

            def do_GET(self):
                url = urllib.parse.urlsplit(self.path)
                q = dict(urllib.parse.parse_qsl(url.query, keep_blank_values=True))
                if url.path.startswith("/bed/"):
                    self.control(url.path[5:], q)
                    return
                with feeds.lock:
                    feeds.hits.append((url.path, q.get("q", "")))
                if feeds.down and not url.path.startswith("/t/"):
                    self.reply("down", "text/plain", 503)
                    return
                if url.path == "/rss":
                    self.reply(feeds.rss(feeds.find(q.get("q", ""))), "application/rss+xml")
                elif url.path == "/torznab/api":
                    if q.get("t") == "caps":
                        self.reply(CAPS, "application/xml")
                    elif q.get("apikey") != "bedkey":
                        self.reply('<?xml version="1.0"?><error code="100" description="Wrong API key"/>', "application/xml")
                    else:
                        self.reply(feeds.torznab(feeds.find(q.get("q", ""))), "application/rss+xml")
                elif url.path == "/json":
                    self.reply(feeds.json(feeds.find(q.get("q", ""))), "application/json")
                elif url.path.startswith("/t/") and url.path.endswith(".torrent"):
                    h = url.path[3:-8]
                    with feeds.lock:
                        r = feeds.known.get(h) or next((r for r in feeds.releases if r.hash == h and r.torrent), None)
                    if r:
                        self.reply(r.torrent.meta, "application/x-bittorrent")
                    else:
                        self.send_error(404)
                elif url.path.startswith("/repo/") and url.path[6:] in feeds.files:
                    self.reply(feeds.files[url.path[6:]], "application/json")
                else:
                    self.send_error(404)

        self.http = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.http.daemon_threads = True
        self.base = f"http://127.0.0.1:{self.http.server_address[1]}"
        threading.Thread(target=self.http.serve_forever, daemon=True).start()
        self.secure = None
        if tls:
            self.https = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
            self.https.daemon_threads = True
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(*tls)
            self.https.socket = context.wrap_socket(self.https.socket, server_side=True)
            self.secure = f"https://127.0.0.1:{self.https.server_address[1]}"
            threading.Thread(target=self.https.serve_forever, daemon=True).start()

    # The addresses a source is added with
    @property
    def rss_url(self):
        return f"{self.base}/rss?q={{query}}"

    @property
    def torznab_url(self):
        return f"{self.base}/torznab/api?t=search&apikey=bedkey&q={{query}}"

    def know(self, r: Release):
        """Serves the release's .torrent without posting it, for a link handed over directly."""
        if r.torrent:
            with self.lock:
                self.known[r.hash] = r

    def add(self, *releases: Release):
        with self.lock:
            self.releases.extend(releases)
        return releases[-1] if releases else None

    def hold(self, key: str, r: Release):
        """A release to post later, from a drive step: `fetch_js(feeds.control('post', key))`."""
        self.pending[key] = r

    def control(self, what: str, **q) -> str:
        return f"{self.base}/bed/{what}?" + urllib.parse.urlencode(q)

    def asked(self, path: str) -> int:
        with self.lock:
            return sum(1 for p, _ in self.hits if p == path)

    def find(self, query: str) -> list[Release]:
        want = words(query)
        with self.lock:
            found = [r for r in self.releases if all(w in words(r.title) for w in want)]
        return sorted(found, key=lambda r: -r.published)

    def link(self, r: Release) -> str:
        if r.torrent and r.magnet:
            return r.torrent.magnet(r.title)
        return f"{self.base}/t/{r.hash}.torrent"

    def rss(self, found) -> str:
        items = "".join(
            f"<item><title>{escape(r.title)}</title><link>{escape(self.link(r))}</link>"
            f"<guid isPermaLink=\"false\">{r.hash}</guid>"
            f"<pubDate>{email.utils.formatdate(r.published, usegmt=True)}</pubDate>"
            + (f"<enclosure url=\"{escape(self.link(r))}\" type=\"application/x-bittorrent\" length=\"{r.size}\"/>"
               if not r.magnet else "")
            + f"<x:seeders>{r.seeders}</x:seeders><x:leechers>{r.leechers}</x:leechers>"
            f"<x:downloads>{r.downloads}</x:downloads><x:infoHash>{r.hash}</x:infoHash>"
            f"<x:size>{size_text(r.size)}</x:size></item>"
            for r in found
        )
        return (f'<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:x="{NS}"><channel>'
                f"<title>Releases</title><link>{self.base}/</link><description>Invented releases</description>"
                f"{items}</channel></rss>")

    def torznab(self, found) -> str:
        items = "".join(
            f"<item><title>{escape(r.title)}</title><guid>{r.hash}</guid><link>{escape(self.link(r))}</link>"
            f"<pubDate>{email.utils.formatdate(r.published, usegmt=True)}</pubDate><size>{r.size}</size>"
            f"<enclosure url=\"{escape(self.link(r))}\" length=\"{r.size}\" type=\"application/x-bittorrent\"/>"
            f"<torznab:attr name=\"category\" value=\"5070\"/><torznab:attr name=\"seeders\" value=\"{r.seeders}\"/>"
            f"<torznab:attr name=\"peers\" value=\"{r.seeders + r.leechers}\"/>"
            f"<torznab:attr name=\"grabs\" value=\"{r.downloads}\"/><torznab:attr name=\"infohash\" value=\"{r.hash}\"/></item>"
            for r in found
        )
        return (f'<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:torznab="{TORZNAB}"><channel>'
                f"<title>Indexer</title>{items}</channel></rss>")

    def json(self, found) -> str:
        return json.dumps({"results": [
            {"name": r.title, "link": r.torrent.magnet(r.title) if r.torrent else f"magnet:?xt=urn:btih:{r.hash}",
             "bytes": r.size, "seeders": r.seeders} for r in found
        ]})

    def close(self):
        self.http.shutdown()
        if self.secure:
            self.https.shutdown()


def size_text(n: int) -> str:
    for unit, step in (("GiB", 2**30), ("MiB", 2**20), ("KiB", 2**10)):
        if n >= step:
            return f"{n / step:.1f} {unit}"
    return f"{n} B"


CAPS = """<?xml version="1.0" encoding="UTF-8"?><caps><server title="Indexer"/>
<searching><search available="yes" supportedParams="q"/><tv-search available="yes" supportedParams="q,season,ep"/></searching>
<categories><category id="5000" name="TV"><subcat id="5070" name="Anime"/></category></categories></caps>"""


# Signed source lists -----------------------------------------------------------------------

class Signer:
    """A key a source list is signed with. Two signers are two publishers."""

    def __init__(self, seed: bytes):
        self.seed = seed
        self.key = "ed25519:" + base64.b64encode(ed25519.public_key(seed)).decode()

    def repo(self, name: str, serial: int, endpoints: list, *, key: str | None = None) -> bytes:
        """A list as a publisher puts it out. `key` names another key in the payload than
        the one that signs it."""
        payload = json.dumps({"name": name, "nsfw": False, "key": key or self.key, "serial": serial,
                              "endpoints": endpoints}).encode()
        return json.dumps({"format": "anibeam-endpoint-repo", "version": 1,
                           "payload": base64.b64encode(payload).decode(),
                           "signature": base64.b64encode(ed25519.sign(self.seed, payload)).decode()}).encode()


def tampered(repo: bytes) -> bytes:
    """The same list with one byte of its payload changed after it was signed."""
    env = json.loads(repo)
    payload = bytearray(base64.b64decode(env["payload"]))
    at = payload.index(b'"name": "') + 9
    payload[at] = ord("X") if payload[at] != ord("X") else ord("Y")
    env["payload"] = base64.b64encode(bytes(payload)).decode()
    return json.dumps(env).encode()
