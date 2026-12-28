"""A feed and a swarm on the runner, for downloads that touch nothing outside it: an RSS feed of
invented releases, the .torrent of each, a tracker that names one seeder, and that seeder,
aria2c, holding clips made by ffmpeg. Everything listens on 0.0.0.0, so an emulator reaches it
at 10.0.2.2.

    with Swarm(folder, {"[Example] Sousou no Frieren - 04 (1080p).mkv": clip}) as s:
        s.feed_url("10.0.2.2")
"""

import hashlib
import http.server
import pathlib
import shutil
import socket
import subprocess
import threading
import time
import urllib.parse
from email.utils import formatdate
from xml.sax.saxutils import escape

from .checks import Blocked

PIECE = 256 * 1024


def bencode(v) -> bytes:
    if isinstance(v, int):
        return b"i%de" % v
    if isinstance(v, str):
        v = v.encode()
    if isinstance(v, bytes):
        return b"%d:%s" % (len(v), v)
    if isinstance(v, list):
        return b"l" + b"".join(map(bencode, v)) + b"e"
    if isinstance(v, dict):
        return b"d" + b"".join(bencode(k) + bencode(v[k]) for k in sorted(v)) + b"e"
    raise TypeError(type(v))


def torrent(file: pathlib.Path, announce: str) -> tuple:
    """A one-file v1 torrent: its bytes and its info hash."""
    data = file.read_bytes()
    pieces = b"".join(hashlib.sha1(data[i:i + PIECE]).digest() for i in range(0, len(data), PIECE))
    info = {"name": file.name, "length": len(data), "piece length": PIECE, "pieces": pieces}
    return bencode({"announce": announce, "info": info}), hashlib.sha1(bencode(info)).digest()


def free_port():
    with socket.socket() as s:
        s.bind(("", 0))
        return s.getsockname()[1]


class Swarm:
    def __init__(self, folder: pathlib.Path, releases: dict, seen_as="10.0.2.2"):
        """`releases` maps a release name to the clip it holds; `seen_as` is the address the
        downloader reaches this machine at."""
        if not shutil.which("aria2c"):
            raise Blocked("this runner has no aria2c to seed with")
        self.folder = pathlib.Path(folder)
        self.seen_as = seen_as
        self.port, self.peer_port = free_port(), free_port()
        self.releases = {}
        self.asked = []
        self.announced = []
        seeds = self.folder / "seeds"
        seeds.mkdir(parents=True, exist_ok=True)
        for name, clip in releases.items():
            target = seeds / name
            shutil.copyfile(clip, target)
            body, info_hash = torrent(target, f"http://{seen_as}:{self.port}/announce")
            slug = info_hash.hex()
            (self.folder / f"{slug}.torrent").write_bytes(body)
            self.releases[name] = {"hash": slug, "size": target.stat().st_size}

    def feed_url(self):
        return f"http://{self.seen_as}:{self.port}/feed.xml"

    def feed(self, query="") -> bytes:
        words = [w for w in query.lower().split() if w]
        items = []
        for i, (name, r) in enumerate(self.releases.items()):
            if words and not all(w in name.lower() for w in words):
                continue
            url = f"http://{self.seen_as}:{self.port}/{r['hash']}.torrent"
            items.append(
                f"<item><title>{escape(name)}</title><link>{url}</link><guid>{r['hash']}</guid>"
                f"<pubDate>{formatdate(time.time() - 3600 * (i + 1))}</pubDate>"
                f"<enclosure url=\"{url}\" length=\"{r['size']}\" type=\"application/x-bittorrent\"/>"
                f"<size>{r['size']}</size><seeders>1</seeders><leechers>0</leechers>"
                f"<infohash>{r['hash']}</infohash></item>"
            )
        return ("<?xml version=\"1.0\" encoding=\"UTF-8\"?><rss version=\"2.0\"><channel>"
                "<title>Example releases</title><link>http://example.com/</link><description>Invented</description>"
                + "".join(items) + "</channel></rss>").encode()

    def __enter__(self):
        swarm = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                url = urllib.parse.urlparse(self.path)
                q = urllib.parse.parse_qs(url.query)
                swarm.asked.append(self.path)
                if url.path == "/feed.xml":
                    body, kind = swarm.feed(" ".join(q.get("q", []) + q.get("term", []))), "application/rss+xml"
                elif url.path.endswith(".torrent") and (swarm.folder / url.path.lstrip("/")).exists():
                    body, kind = (swarm.folder / url.path.lstrip("/")).read_bytes(), "application/x-bittorrent"
                elif url.path == "/announce":
                    swarm.announced.append(self.client_address[0])
                    ip = socket.inet_aton(swarm.seen_as) + swarm.peer_port.to_bytes(2, "big")
                    body, kind = bencode({"interval": 30, "peers": ip}), "text/plain"
                else:
                    self.send_error(404)
                    return
                self.send_response(200)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        self.server = http.server.ThreadingHTTPServer(("0.0.0.0", self.port), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        torrents = [str(p) for p in self.folder.glob("*.torrent")]
        self.log = open(self.folder / "aria2c.log", "ab")
        self.seeder = subprocess.Popen(
            ["aria2c", "--enable-dht=false", "--enable-dht6=false", "--bt-enable-lpd=false",
             "--enable-peer-exchange=false", "--seed-ratio=0.0", "--check-integrity=true",
             f"--listen-port={self.peer_port}", "--bt-require-crypto=false", "--console-log-level=warn",
             "--bt-seed-unverified=false", f"--dir={self.folder / 'seeds'}", *torrents],
            stdout=self.log, stderr=self.log, stdin=subprocess.DEVNULL,
        )
        return self

    def __exit__(self, *exc):
        self.seeder.terminate()
        try:
            self.seeder.wait(10)
        except subprocess.TimeoutExpired:
            self.seeder.kill()
        self.server.shutdown()
        self.log.close()
