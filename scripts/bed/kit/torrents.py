"""Torrents that never leave the runner: .torrent files made of clips ffmpeg drew, a tracker on
loopback, and a seeder that speaks the peer protocol (BEP 3, the extension protocol of BEP 10
and metadata exchange of BEP 9, so magnet links work too). Every torrent is private, so a
client keeps it off the DHT, peer exchange and local discovery."""

import hashlib
import pathlib
import socket
import struct
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PIECE = 64 * 1024
BLOCK = 16 * 1024
UT_METADATA = 3  # the id we give ut_metadata in our extended handshake


# bencode -----------------------------------------------------------------------------------

def bencode(v) -> bytes:
    if isinstance(v, bool):
        v = int(v)
    if isinstance(v, int):
        return b"i%de" % v
    if isinstance(v, str):
        v = v.encode("utf-8")
    if isinstance(v, (bytes, bytearray)):
        return b"%d:%s" % (len(v), bytes(v))
    if isinstance(v, (list, tuple)):
        return b"l" + b"".join(bencode(x) for x in v) + b"e"
    if isinstance(v, dict):
        items = sorted((k.encode("utf-8") if isinstance(k, str) else k, x) for k, x in v.items())
        return b"d" + b"".join(bencode(k) + bencode(x) for k, x in items) + b"e"
    raise TypeError(f"cannot bencode {type(v)}")


def bdecode(data: bytes, at: int = 0):
    """(value, next offset). Strings stay bytes."""
    c = data[at:at + 1]
    if c == b"i":
        end = data.index(b"e", at)
        return int(data[at + 1:end]), end + 1
    if c == b"l":
        out, at = [], at + 1
        while data[at:at + 1] != b"e":
            v, at = bdecode(data, at)
            out.append(v)
        return out, at + 1
    if c == b"d":
        out, at = {}, at + 1
        while data[at:at + 1] != b"e":
            k, at = bdecode(data, at)
            v, at = bdecode(data, at)
            out[k] = v
        return out, at + 1
    colon = data.index(b":", at)
    n = int(data[at:colon])
    return data[colon + 1:colon + 1 + n], colon + 1 + n


# making a torrent --------------------------------------------------------------------------

class Torrent:
    """One torrent: its files on disk (where the seeder reads them), its metainfo and hash."""

    def __init__(self, path: pathlib.Path, announce: str, *, piece=PIECE, private=True):
        self.path = pathlib.Path(path)
        self.name = self.path.name
        if self.path.is_dir():
            self.files = sorted(p for p in self.path.rglob("*") if p.is_file())
            entries = [{"length": p.stat().st_size,
                        "path": list(p.relative_to(self.path).parts)} for p in self.files]
            info = {"name": self.name, "piece length": piece, "files": entries}
        else:
            self.files = [self.path]
            info = {"name": self.name, "piece length": piece, "length": self.path.stat().st_size}
        if private:
            info["private"] = 1
        self.sizes = [p.stat().st_size for p in self.files]
        self.size = sum(self.sizes)
        self.piece = piece
        hashes = []
        buf = b""
        for p in self.files:
            with open(p, "rb") as f:
                while True:
                    chunk = f.read(piece - len(buf))
                    if not chunk:
                        break
                    buf += chunk
                    if len(buf) == piece:
                        hashes.append(hashlib.sha1(buf).digest())
                        buf = b""
        if buf:
            hashes.append(hashlib.sha1(buf).digest())
        info["pieces"] = b"".join(hashes)
        self.count = len(hashes)
        self.info = bencode(info)
        self.hash = hashlib.sha1(self.info).hexdigest()
        self.raw_hash = bytes.fromhex(self.hash)
        self.announce = announce
        self.meta = bencode({"announce": announce, "info": info, "created by": "testbed"})

    def magnet(self, name=None) -> str:
        q = urllib.parse.urlencode({"dn": name or self.name, "tr": self.announce}, quote_via=urllib.parse.quote)
        return f"magnet:?xt=urn:btih:{self.hash}&{q}"

    def read(self, offset: int, length: int) -> bytes:
        out = b""
        for p, size in zip(self.files, self.sizes):
            if offset >= size:
                offset -= size
                continue
            with open(p, "rb") as f:
                f.seek(offset)
                out += f.read(min(length - len(out), size - offset))
            offset = 0
            if len(out) >= length:
                break
        return out


def sha256(path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


# the tracker and the seeder ----------------------------------------------------------------

class Swarm:
    """A tracker at http://127.0.0.1:<port>/announce and one seeder for every torrent added.
    `rate` holds a torrent's upload to so many bytes a second, `stop` takes the seeder away
    from it (the download stalls), `start` brings it back. `announces` keeps every announce."""

    def __init__(self):
        self.torrents: dict[str, Torrent] = {}
        self.rates: dict[str, float] = {}
        self.stopped: set[str] = set()
        self.announces: list[dict] = []
        self.sent: dict[str, int] = {}
        self.lock = threading.Lock()
        self.seed_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.seed_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.seed_sock.bind(("127.0.0.1", 0))
        self.seed_sock.listen(64)
        self.seed_port = self.seed_sock.getsockname()[1]
        swarm = self

        class Announce(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                url = urllib.parse.urlsplit(self.path)
                if url.path != "/announce":
                    self.send_error(404)
                    return
                q = {}
                for pair in url.query.split("&"):
                    k, _, v = pair.partition("=")
                    q[k] = urllib.parse.unquote_to_bytes(v)
                h = q.get("info_hash", b"").hex()
                with swarm.lock:
                    swarm.announces.append({
                        "hash": h, "event": q.get("event", b"").decode(), "port": q.get("port", b"").decode(),
                        "left": q.get("left", b"").decode(), "at": time.time(),
                    })
                    seeded = h in swarm.torrents and h not in swarm.stopped
                peers = socket.inet_aton("127.0.0.1") + struct.pack(">H", swarm.seed_port) if seeded else b""
                body = bencode({"interval": 15, "min interval": 5, "complete": 1 if seeded else 0,
                                "incomplete": 0, "peers": peers})
                self.send_response(200)
                self.send_header("Content-Type", "text/plain")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        self.http = ThreadingHTTPServer(("127.0.0.1", 0), Announce)
        self.http.daemon_threads = True
        self.port = self.http.server_address[1]
        self.announce = f"http://127.0.0.1:{self.port}/announce"
        threading.Thread(target=self.http.serve_forever, daemon=True).start()
        threading.Thread(target=self._accept, daemon=True).start()

    def add(self, path, **more) -> Torrent:
        t = Torrent(path, self.announce, **more)
        with self.lock:
            self.torrents[t.hash] = t
        return t

    def rate(self, t: Torrent, per_second):
        self.rates[t.hash] = per_second

    def stop(self, t: Torrent):
        self.stopped.add(t.hash)

    def start(self, t: Torrent):
        self.stopped.discard(t.hash)

    def asked_for(self, t: Torrent) -> list[dict]:
        with self.lock:
            return [a for a in self.announces if a["hash"] == t.hash]

    def close(self):
        self.http.shutdown()
        self.seed_sock.close()

    # The peer side

    def _accept(self):
        while True:
            try:
                conn, _ = self.seed_sock.accept()
            except OSError:
                return
            threading.Thread(target=self._serve, args=(conn,), daemon=True).start()

    def _serve(self, conn: socket.socket):
        conn.settimeout(120)
        try:
            self._peer(conn)
        except (OSError, ValueError, KeyError, IndexError):
            pass
        finally:
            conn.close()

    @staticmethod
    def _exact(conn, n) -> bytes:
        buf = b""
        while len(buf) < n:
            chunk = conn.recv(n - len(buf))
            if not chunk:
                raise OSError("closed")
            buf += chunk
        return buf

    def _peer(self, conn):
        head = self._exact(conn, 68)
        if head[0] != 19 or head[1:20] != b"BitTorrent protocol":
            return
        h = head[28:48].hex()
        t = self.torrents.get(h)
        if t is None or h in self.stopped:
            return
        their_ext = bool(head[25] & 0x10)
        reserved = bytearray(8)
        reserved[5] |= 0x10
        conn.sendall(bytes([19]) + b"BitTorrent protocol" + bytes(reserved) + t.raw_hash + b"-BD0001-" + b"testbedseed0")
        send = lambda msg_id, payload=b"": conn.sendall(struct.pack(">IB", len(payload) + 1, msg_id) + payload)
        if their_ext:
            send(20, b"\x00" + bencode({"m": {"ut_metadata": UT_METADATA}, "metadata_size": len(t.info), "v": "testbed"}))
        bits = bytearray((t.count + 7) // 8)
        for i in range(t.count):
            bits[i // 8] |= 0x80 >> (i % 8)
        send(5, bytes(bits))
        send(1)  # unchoke
        their_ut = None
        window_start, window_sent = time.monotonic(), 0
        while True:
            if h in self.stopped:
                return
            (length,) = struct.unpack(">I", self._exact(conn, 4))
            if length == 0:
                continue
            body = self._exact(conn, length)
            kind = body[0]
            if kind == 2:  # interested
                send(1)
            elif kind == 6:  # request
                index, begin, size = struct.unpack(">III", body[1:13])
                if size > 2 * BLOCK:
                    return
                rate = self.rates.get(h)
                if rate:
                    window_sent += size
                    due = window_start + window_sent / rate
                    while time.monotonic() < due:
                        if h in self.stopped:
                            return
                        time.sleep(min(0.2, due - time.monotonic()))
                data = t.read(index * t.piece + begin, size)
                send(7, struct.pack(">II", index, begin) + data)
                with self.lock:
                    self.sent[h] = self.sent.get(h, 0) + len(data)
            elif kind == 20:
                ext = body[1]
                msg, end = bdecode(body, 2)
                if ext == 0:
                    their_ut = msg.get(b"m", {}).get(b"ut_metadata")
                elif ext == UT_METADATA and their_ut and msg.get(b"msg_type") == 0:
                    p = msg[b"piece"]
                    chunk = t.info[p * BLOCK:(p + 1) * BLOCK]
                    reply = bencode({"msg_type": 1, "piece": p, "total_size": len(t.info)}) + chunk
                    send(20, bytes([their_ut]) + reply)
