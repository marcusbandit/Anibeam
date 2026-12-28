"""A torrent swarm of one, on loopback: a tracker that answers every announce with everyone
who announced, a seeder (libtorrent's Python binding) and the .torrent served over HTTP. For a
check that needs a library file that came from a torrent, as a room's Get media does."""

import hashlib
import http.server
import pathlib
import subprocess
import sys
import threading
import time
import urllib.parse

from .checks import Blocked
from .tools import free_port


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


def make_torrent(file: pathlib.Path, announce: str, piece=256 * 1024):
    """A single-file .torrent: its bytes and its info hash in hex."""
    pieces = b""
    with open(file, "rb") as f:
        while chunk := f.read(piece):
            pieces += hashlib.sha1(chunk).digest()
    info = {"name": file.name, "length": file.stat().st_size, "piece length": piece, "pieces": pieces}
    raw = bencode({"announce": announce, "info": info})
    return raw, hashlib.sha1(bencode(info)).hexdigest()


class Swarm:
    def __init__(self, folder: pathlib.Path, file: pathlib.Path):
        self.folder, self.file = folder, file
        self.port = free_port()
        self.announce = f"http://127.0.0.1:{self.port}/announce"
        self.torrent, self.hash = make_torrent(file, self.announce)
        self.peers = {}
        self.announces = 0
        swarm = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                url = urllib.parse.urlparse(self.path)
                if url.path == "/announce":
                    q = urllib.parse.parse_qs(url.query)
                    swarm.announces += 1
                    port = int(q.get("port", ["0"])[0])
                    if port:
                        swarm.peers[(self.client_address[0], port)] = time.time()
                    compact = b"".join(bytes(map(int, ip.split("."))) + p.to_bytes(2, "big")
                                       for (ip, p) in swarm.peers if ip.count(".") == 3)
                    body = bencode({"interval": 15, "peers": compact})
                elif url.path == "/episode.torrent":
                    body = swarm.torrent
                else:
                    self.send_response(404)
                    self.end_headers()
                    return
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", self.port), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.link = f"http://127.0.0.1:{self.port}/episode.torrent"
        self.seeder = None

    def seed(self):
        try:
            import libtorrent as lt
        except ImportError:
            subprocess.run(["sudo", "-n", "apt-get", "install", "-y", "-qq", "python3-libtorrent"], capture_output=True)
            sys.path.append("/usr/lib/python3/dist-packages")
            try:
                import libtorrent as lt
            except ImportError as e:
                raise Blocked(f"no libtorrent to seed with: {e}")
        port = free_port()
        self.session = lt.session({"listen_interfaces": f"127.0.0.1:{port}", "enable_dht": False,
                                   "enable_lsd": False, "enable_upnp": False, "enable_natpmp": False,
                                   "allow_multiple_connections_per_ip": True,
                                   "enable_outgoing_utp": False, "enable_incoming_utp": False,
                                   # What the peers did, for a check that waits in vain
                                   "alert_mask": int(lt.alert.category_t.error_notification
                                                     | lt.alert.category_t.peer_notification
                                                     | lt.alert.category_t.connect_notification)})
        info = lt.torrent_info(lt.bdecode(self.torrent))
        self.handle = self.session.add_torrent({"ti": info, "save_path": str(self.file.parent),
                                                "flags": lt.torrent_flags.seed_mode})
        self.seeder = port
        return self

    def connect(self, port: int):
        """Dials a client on loopback, for one that does not dial the seed itself."""
        if self.seeder and getattr(self, "handle", None) is not None:
            self.handle.connect_peer(("127.0.0.1", int(port)))

    def status(self) -> str:
        """What the seed and the tracker know, for a check that waits in vain."""
        said = f"tracker peers {sorted(self.peers)}"
        if self.seeder and getattr(self, "handle", None) is not None:
            st = self.handle.status()
            said += (f"; seed state {st.state}, peers {st.num_peers}, uploaded {st.total_upload} bytes, "
                     f"error {st.errc.message() if st.errc.value() else 'none'}")
            try:
                said += "; seed saw: " + " | ".join(a.message() for a in self.session.pop_alerts()[-30:])
            except Exception as e:  # noqa: BLE001
                said += f"; no alerts ({e})"
        return said

    def stop(self):
        if self.server is not None:
            self.server.shutdown()
            self.server = None
        if self.seeder:
            self.seeder = None
            self.session = None
