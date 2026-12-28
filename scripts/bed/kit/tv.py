"""Stand-in TVs on this machine: a Chromecast that speaks Google Cast (CASTV2) over TLS and a
DLNA renderer that answers SSDP and SOAP. Each really fetches what it is handed, the HLS
playlist and the pieces at the place it is told to play from, or the file, and looks at the
bytes with ffprobe and at the frame with picture.py, so a check knows what the TV would show.
Anibeam finds them through the file ANIBEAM_CAST_DEV names (`dev_file`), and the renderer
through SSDP as well."""

import asyncio
import json
import pathlib
import re
import shutil
import socket
import ssl
import struct
import subprocess
import threading
import time
import urllib.parse
import urllib.request
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from . import clips, picture
from .checks import Blocked

NS_CONNECTION = "urn:x-cast:com.google.cast.tp.connection"
NS_HEARTBEAT = "urn:x-cast:com.google.cast.tp.heartbeat"
NS_RECEIVER = "urn:x-cast:com.google.cast.receiver"
NS_MEDIA = "urn:x-cast:com.google.cast.media"
MEDIA_RECEIVER = "CC1AD845"


def _varint(v):
    out = bytearray()
    while True:
        b = v & 0x7F
        v >>= 7
        if v:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def encode(source, destination, namespace, payload: dict) -> bytes:
    def field(n, s):
        b = s.encode()
        return _varint(n << 3 | 2) + _varint(len(b)) + b

    body = (_varint(1 << 3) + _varint(0) + field(2, source) + field(3, destination) + field(4, namespace)
            + _varint(5 << 3) + _varint(0) + field(6, json.dumps(payload)))
    return struct.pack(">I", len(body)) + body


def decode(body: bytes) -> dict:
    out, i = {}, 0

    def varint():
        nonlocal i
        v, shift = 0, 0
        while True:
            b = body[i]
            i += 1
            v |= (b & 0x7F) << shift
            shift += 7
            if not b & 0x80:
                return v

    while i < len(body):
        key = varint()
        if key & 7 == 0:
            varint()
        elif key & 7 == 2:
            n = varint()
            out[key >> 3] = body[i:i + n]
            i += n
        else:
            break
    text = lambda k: out.get(k, b"").decode("utf-8", "replace")  # noqa: E731
    return {"source": text(2), "destination": text(3), "namespace": text(4), "payload": text(6)}


def fetch(url, headers=None, timeout=30) -> bytes:
    req = urllib.request.Request(url, headers=headers or {})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read()


def certificate(folder: pathlib.Path):
    """A certificate of the TV's own making, as every Chromecast has."""
    if not shutil.which("openssl"):
        raise Blocked("this runner has no openssl to make the stand-in TV's certificate")
    key, cert = folder / "tv.key", folder / "tv.crt"
    done = subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", str(key), "-out",
                           str(cert), "-days", "2", "-subj", "/CN=Living room TV"], capture_output=True, text=True)
    if done.returncode:
        raise Blocked(f"openssl would not make a certificate: {done.stderr[-400:]}")
    return cert, key


class Watcher:
    """What a TV does with an address it is handed: reads the playlist, fetches the pieces
    around a place, checks them with ffprobe and reads the second off the frame."""

    def __init__(self, folder: pathlib.Path, log):
        self.folder, self.log, self.n = folder, log, 0

    def hls(self, url: str, at: float) -> dict:
        seen = {"url": url, "at": at}
        master = fetch(url).decode("utf-8", "replace")
        seen["master"] = master
        base = url.rsplit("/", 1)[0] + "/"
        subs, media, codecs = [], None, None
        lines = master.splitlines()
        for k, line in enumerate(lines):
            if line.startswith("#EXT-X-MEDIA:TYPE=SUBTITLES"):
                attrs = dict(re.findall(r'([A-Z-]+)=("[^"]*"|[^,]*)', line[len("#EXT-X-MEDIA:"):]))
                subs.append({k2: v.strip('"') for k2, v in attrs.items()})
            if line.startswith("#EXT-X-STREAM-INF"):
                m = re.search(r'CODECS="([^"]*)"', line)
                codecs = m.group(1) if m else None
                media = lines[k + 1].strip()
        seen["codecs"], seen["subtitles"] = codecs, subs
        if media is None:
            media, text = url, master
        else:
            text = fetch(urllib.parse.urljoin(base, media)).decode("utf-8", "replace")
        mbase = urllib.parse.urljoin(base, media).rsplit("/", 1)[0] + "/"
        init = re.search(r'#EXT-X-MAP:URI="([^"]+)"', text)
        pieces, t = [], 0.0
        for k, line in enumerate(text.splitlines()):
            if line.startswith("#EXTINF:"):
                d = float(line[8:].split(",")[0])
                name = text.splitlines()[k + 1].strip()
                pieces.append((t, d, name))
                t += d
        seen["pieces"], seen["length"] = len(pieces), round(t, 2)
        if not pieces:
            seen["error"] = "a playlist with no pieces"
            return seen
        start, length, name = next((p for p in pieces if p[0] <= at < p[0] + p[1]), pieces[-1])
        body = (fetch(urllib.parse.urljoin(mbase, init.group(1))) if init else b"") + fetch(urllib.parse.urljoin(mbase, name))
        self.n += 1
        file = self.folder / f"piece-{self.n}.mp4"
        file.write_bytes(body)
        seen.update(self.look(file, at - start, f"piece-{self.n}"))
        seen["piece"] = {"name": name, "start": start, "length": length, "bytes": len(body)}
        return seen

    def subtitle(self, url: str, index: int, at: float) -> dict:
        """The words of one of the master playlist's subtitle tracks around `at`."""
        master = fetch(url).decode("utf-8", "replace")
        uris = re.findall(r'#EXT-X-MEDIA:TYPE=SUBTITLES[^\n]*URI="([^"]+)"', master)
        if index >= len(uris):
            return {"error": f"no subtitle number {index} in {len(uris)}"}
        base = url.rsplit("/", 1)[0] + "/"
        text = fetch(urllib.parse.urljoin(base, uris[index])).decode("utf-8", "replace")
        sbase = urllib.parse.urljoin(base, uris[index]).rsplit("/", 1)[0] + "/"
        pieces, t = [], 0.0
        for k, line in enumerate(text.splitlines()):
            if line.startswith("#EXTINF:"):
                d = float(line[8:].split(",")[0])
                pieces.append((t, d, text.splitlines()[k + 1].strip()))
                t += d
        piece = next((p for p in pieces if p[0] <= at < p[0] + p[1]), None)
        if not piece:
            return {"error": "no piece of words there"}
        vtt = fetch(urllib.parse.urljoin(sbase, piece[2])).decode("utf-8", "replace")
        return {"index": index, "vtt": vtt[:2000]}

    def file(self, url: str, at: float) -> dict:
        self.n += 1
        target = self.folder / f"file-{self.n}"
        target.write_bytes(fetch(url, timeout=120))
        seen = {"url": url, "at": at, "bytes": target.stat().st_size}
        seen.update(self.look(target, at, f"file-{self.n}"))
        return seen

    def look(self, file, at, name) -> dict:
        p = clips.probe(file)
        if "error" in p:
            return {"ffprobe": p["error"]}
        streams = [{"type": s["codec_type"], "codec": s["codec_name"], "lang": s.get("tags", {}).get("language")}
                   for s in p.get("streams", [])]
        out = {"streams": streams, "duration": float(p.get("format", {}).get("duration", 0) or 0)}
        png = self.folder / f"{name}.png"
        try:
            clips.frame_at(file, max(0.0, at), png)
            out["second"] = picture.second(png)["second"]
            out["frame"] = str(png)
        except Exception as e:  # a frame that would not come is what the TV shows: nothing
            out["second"] = None
            out["frame_error"] = str(e)[:300]
        return out


class Chromecast:
    """A Chromecast with the Default Media Receiver. `events` is everything it heard and did,
    in order; `media` is what plays."""

    def __init__(self, folder: pathlib.Path, name="Living room TV"):
        self.folder = folder
        folder.mkdir(parents=True, exist_ok=True)
        self.cert, self.key = certificate(folder)
        self.events, self.lock = [], threading.Lock()
        self.watcher = Watcher(folder, self.events)
        self.app = None            # {"sessionId", "transportId"} while the media receiver is up
        self.volume = {"level": 0.6, "muted": False}
        self.media = None          # what plays
        self.next_media = 1
        self.writers = set()
        self.refusing = False
        self.loop = asyncio.new_event_loop()
        self.server = None
        self.port = None
        ready = threading.Event()
        self.thread = threading.Thread(target=self._run, args=(ready,), daemon=True)
        self.thread.start()
        if not ready.wait(15):
            raise Blocked("the stand-in Chromecast did not start")

    # ---- what a check reads

    def note(self, kind, **more):
        with self.lock:
            self.events.append({"at": round(time.monotonic(), 2), "kind": kind, **more})

    def heard(self, kind=None):
        with self.lock:
            return [e for e in self.events if kind is None or e["kind"] == kind]

    def position(self):
        m = self.media
        if not m:
            return None
        if m["state"] == "PLAYING":
            return min(m["duration"] or 1e9, m["pos"] + time.monotonic() - m["since"])
        return m["pos"]

    def wait(self, test, timeout=30.0):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            got = test()
            if got:
                return got
            time.sleep(0.2)
        return test()

    # ---- the connection

    def _run(self, ready):
        asyncio.set_event_loop(self.loop)
        self.ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.ctx.load_cert_chain(self.cert, self.key)
        self.loop.run_until_complete(self._listen())
        ready.set()
        self.loop.run_forever()

    async def _listen(self):
        self.server = await asyncio.start_server(self._client, "127.0.0.1", self.port or 0, ssl=self.ctx)
        self.port = self.server.sockets[0].getsockname()[1]

    def drop(self, seconds: float):
        """The TV goes off the network for `seconds`, playing on, then comes back."""
        async def go():
            self.server.close()
            for w in list(self.writers):
                w.transport.abort()
            self.note("dropped", seconds=seconds)
            await asyncio.sleep(seconds)
            await self._listen()
            self.note("back")
        asyncio.run_coroutine_threadsafe(go(), self.loop)

    def close(self):
        def stop():
            if self.server:
                self.server.close()
            for w in list(self.writers):
                w.transport.abort()
            self.loop.stop()
        self.loop.call_soon_threadsafe(stop)

    async def _client(self, reader, writer):
        self.writers.add(writer)
        self.note("connected")
        try:
            while True:
                head = await reader.readexactly(4)
                body = await reader.readexactly(struct.unpack(">I", head)[0])
                m = decode(body)
                try:
                    p = json.loads(m["payload"] or "{}")
                except ValueError:
                    continue
                await self._hear(writer, m, p)
        except (asyncio.IncompleteReadError, ConnectionError, ssl.SSLError, OSError):
            pass
        finally:
            self.writers.discard(writer)
            self.note("disconnected")

    async def _say(self, writer, source, dest, ns, payload):
        writer.write(encode(source, dest, ns, payload))
        await writer.drain()

    def _receiver_status(self, request=0):
        apps = [{"appId": MEDIA_RECEIVER, "displayName": "Default Media Receiver", "sessionId": self.app["sessionId"],
                 "transportId": self.app["transportId"], "namespaces": [{"name": NS_MEDIA}]}] if self.app else []
        return {"type": "RECEIVER_STATUS", "requestId": request,
                "status": {"applications": apps, "volume": {"controlType": "attenuation", **self.volume}}}

    def _media_status(self, request=0):
        m = self.media
        if not m:
            return {"type": "MEDIA_STATUS", "requestId": request, "status": []}
        s = {"mediaSessionId": m["id"], "playerState": m["state"], "currentTime": self.position(),
             "playbackRate": 1, "activeTrackIds": m["active"], "volume": self.volume,
             "media": {"contentId": m["url"], "contentType": m["type"], "duration": m["duration"], "tracks": m["tracks"]}}
        if m["state"] == "IDLE":
            s["idleReason"] = m.get("idle", "FINISHED")
        return {"type": "MEDIA_STATUS", "requestId": request, "status": [s]}

    async def _hear(self, w, m, p):
        kind, ns, src = p.get("type"), m["namespace"], m["source"]
        req = p.get("requestId", 0)
        if ns == NS_HEARTBEAT:
            if kind == "PING":
                await self._say(w, m["destination"], src, NS_HEARTBEAT, {"type": "PONG"})
            return
        if ns == NS_CONNECTION:
            self.note(kind.lower() if kind else "connection", to=m["destination"])
            return
        if kind not in ("GET_STATUS",):
            self.note(kind, ns=ns.rsplit(".", 1)[-1], payload=p)
        if ns == NS_RECEIVER:
            if kind == "LAUNCH" and p.get("appId") == MEDIA_RECEIVER:
                self.app = {"sessionId": str(uuid.uuid4()), "transportId": "web-" + uuid.uuid4().hex[:6]}
                self.media = None
            elif kind == "STOP":
                self.app, self.media = None, None
            elif kind == "SET_VOLUME":
                self.volume.update({k: v for k, v in p.get("volume", {}).items() if k in ("level", "muted")})
            await self._say(w, "receiver-0", src, NS_RECEIVER, self._receiver_status(req))
            return
        if ns == NS_MEDIA:
            if kind == "LOAD":
                await self._load(w, src, p)
                return
            m2 = self.media
            if m2 and kind in ("PLAY", "PAUSE"):
                m2["pos"], m2["since"] = self.position(), time.monotonic()
                m2["state"] = "PLAYING" if kind == "PLAY" else "PAUSED"
            elif m2 and kind == "SEEK":
                m2["pos"], m2["since"] = float(p.get("currentTime", 0)), time.monotonic()
                self._watch(m2, m2["pos"], "seek")
            elif m2 and kind == "STOP":
                m2["state"], m2["idle"] = "IDLE", "CANCELLED"
            elif m2 and kind == "EDIT_TRACKS_INFO":
                m2["active"] = list(p.get("activeTrackIds", []))
                self._words(m2)
            if m2 and m2["state"] == "PLAYING" and m2["duration"] and self.position() >= m2["duration"]:
                m2["pos"], m2["state"], m2["idle"] = m2["duration"], "IDLE", "FINISHED"
            await self._say(w, self.app["transportId"] if self.app else "receiver-0", src, NS_MEDIA, self._media_status(req))

    async def _load(self, w, src, p):
        media = p.get("media", {})
        url, start = media.get("contentId"), float(p.get("currentTime", 0) or 0)
        m = {"id": self.next_media, "url": url, "type": media.get("contentType"), "duration": media.get("duration"),
             "state": "BUFFERING", "pos": start, "since": time.monotonic(), "active": [], "tracks": [],
             "metadata": media.get("metadata"), "autoplay": p.get("autoplay", True)}
        self.next_media += 1
        self.media = m
        if m["type"] == "image/jpeg":
            m["state"] = "PLAYING"
            self.note("picture", url=url)
            await self._say(w, self.app["transportId"], src, NS_MEDIA, self._media_status(p.get("requestId", 0)))
            return
        seen = await asyncio.get_running_loop().run_in_executor(None, self._watch, m, start, "load")
        if seen.get("error") or seen.get("ffprobe") or not seen.get("streams"):
            m["state"], m["idle"] = "IDLE", "ERROR"
            await self._say(w, self.app["transportId"], src, NS_MEDIA,
                            {"type": "LOAD_FAILED", "requestId": p.get("requestId", 0)})
            return
        m["tracks"] = [{"trackId": i + 1, "type": "TEXT", "language": s.get("LANGUAGE"), "name": s.get("NAME")}
                       for i, s in enumerate(seen.get("subtitles") or [])]
        if not m["duration"]:
            m["duration"] = seen.get("length")
        m["state"] = "PLAYING" if m["autoplay"] else "PAUSED"
        m["since"] = time.monotonic()
        await self._say(w, self.app["transportId"], src, NS_MEDIA, self._media_status(p.get("requestId", 0)))

    def _watch(self, m, at, why):
        try:
            hls = "mpegurl" in (m["type"] or "") or (m["url"] or "").split("?")[0].endswith(".m3u8")
            seen = self.watcher.hls(m["url"], at) if hls else self.watcher.file(m["url"], at)
        except Exception as e:
            seen = {"error": f"{type(e).__name__}: {e}"[:400], "url": m["url"], "at": at}
        self.note("fetched", why=why, **{k: v for k, v in seen.items() if k != "master"}, master=seen.get("master", "")[:1500])
        return seen

    def _words(self, m):
        def go():
            try:
                ids = m["active"]
                if not ids:
                    self.note("words", off=True)
                    return
                got = self.watcher.subtitle(m["url"], ids[0] - 1, self.position() or 0)
                self.note("words", **got)
            except Exception as e:
                self.note("words", error=str(e)[:300])
        threading.Thread(target=go, daemon=True).start()


# ---- DLNA

DESCRIPTION = """<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0"><specVersion><major>1</major><minor>0</minor></specVersion><device>
<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType><friendlyName>{name}</friendlyName>
<manufacturer>Example</manufacturer><modelName>Example Screen</modelName><UDN>uuid:{udn}</UDN><serviceList>
<service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><serviceId>urn:upnp-org:serviceId:AVTransport</serviceId>
<controlURL>/control</controlURL><eventSubURL>/events</eventSubURL><SCPDURL>/avt.xml</SCPDURL></service>
</serviceList></device></root>"""


class Dlna:
    """A DLNA renderer: its description, AVTransport's SOAP actions, and an SSDP answer."""

    def __init__(self, folder: pathlib.Path, name="Den TV", refuse_matroska=False):
        self.folder, self.name, self.refuse_matroska = folder, name, refuse_matroska
        folder.mkdir(parents=True, exist_ok=True)
        self.events, self.lock = [], threading.Lock()
        self.watcher = Watcher(folder, self.events)
        self.uri, self.meta, self.state, self.pos, self.since, self.duration = None, None, "NO_MEDIA_PRESENT", 0.0, 0.0, 0.0
        self.udn = str(uuid.uuid4())
        tv = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                if self.path.startswith("/about.xml"):
                    tv.note("described", by=self.client_address[0])
                    body = DESCRIPTION.format(name=tv.name, udn=tv.udn).encode()
                    self.send_response(200)
                    self.send_header("Content-Type", "text/xml")
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                else:
                    self.send_error(404)

            def do_POST(self):
                body = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode("utf-8", "replace")
                action = (self.headers.get("SOAPAction") or "").strip('"').rsplit("#", 1)[-1]
                code, reply = tv.act(action, body)
                out = (f'<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body>'
                       f'{reply}</s:Body></s:Envelope>').encode()
                self.send_response(code)
                self.send_header("Content-Type", 'text/xml; charset="utf-8"')
                self.send_header("Content-Length", str(len(out)))
                self.end_headers()
                self.wfile.write(out)

        self.http = ThreadingHTTPServer(("0.0.0.0", 0), Handler)
        self.port = self.http.server_address[1]
        threading.Thread(target=self.http.serve_forever, daemon=True).start()
        self.ssdp_thread = None

    def location(self, host="127.0.0.1"):
        return f"http://{host}:{self.port}/about.xml"

    def note(self, kind, **more):
        with self.lock:
            self.events.append({"at": round(time.monotonic(), 2), "kind": kind, **more})

    def heard(self, kind=None):
        with self.lock:
            return [e for e in self.events if kind is None or e["kind"] == kind]

    def position(self):
        if self.state == "PLAYING":
            return min(self.duration or 1e9, self.pos + time.monotonic() - self.since)
        return self.pos

    def wait(self, test, timeout=30.0):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            got = test()
            if got:
                return got
            time.sleep(0.2)
        return test()

    def act(self, action, body):
        def arg(name):
            m = re.search(rf"<{name}>(.*?)</{name}>", body, re.S)
            return m.group(1) if m else None

        def hms(t):
            t = int(max(0, t))
            return f"{t // 3600}:{t // 60 % 60:02d}:{t % 60:02d}"

        if not action.startswith("Get"):
            self.note(action, body=body[:3000])
        if action == "SetAVTransportURI":
            uri = (arg("CurrentURI") or "").replace("&amp;", "&")
            if self.refuse_matroska and not ("stream.mp4" in uri or "stream.ts" in uri):
                return 500, "<s:Fault><detail><UPnPError><errorCode>714</errorCode><errorDescription>Illegal MIME-type</errorDescription></UPnPError></detail></s:Fault>"
            self.uri, self.meta, self.state, self.pos = uri, arg("CurrentURIMetadata"), "STOPPED", 0.0
            meta = (self.meta or "").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", '"').replace("&amp;", "&")
            caption = re.search(r"<sec:CaptionInfoEx[^>]*>([^<]+)<", meta)
            if caption:
                threading.Thread(target=self._captions, args=(caption.group(1).replace("&amp;", "&"),), daemon=True).start()
        elif action == "Play":
            if self.state != "PLAYING":
                self.since = time.monotonic()
                first = self.state == "STOPPED"
                self.state = "PLAYING"
                if first:
                    threading.Thread(target=self._watch, args=(self.pos, "play"), daemon=True).start()
        elif action == "Pause":
            self.pos, self.state = self.position(), "PAUSED_PLAYBACK"
        elif action == "Stop":
            self.pos, self.state = 0.0, "STOPPED"
        elif action == "Seek":
            t = arg("Target") or "0:00:00"
            h, mnt, sec = (float(x) for x in t.split(":"))
            self.pos, self.since = h * 3600 + mnt * 60 + sec, time.monotonic()
            threading.Thread(target=self._watch, args=(self.pos, "seek"), daemon=True).start()
        if self.state == "PLAYING" and self.duration and self.position() >= self.duration:
            self.pos, self.state = self.duration, "STOPPED"
        u = "urn:schemas-upnp-org:service:AVTransport:1"
        if action == "GetTransportInfo":
            return 200, (f'<u:GetTransportInfoResponse xmlns:u="{u}"><CurrentTransportState>{self.state}</CurrentTransportState>'
                         "<CurrentTransportStatus>OK</CurrentTransportStatus><CurrentSpeed>1</CurrentSpeed></u:GetTransportInfoResponse>")
        if action == "GetPositionInfo":
            return 200, (f'<u:GetPositionInfoResponse xmlns:u="{u}"><Track>1</Track><TrackDuration>{hms(self.duration)}</TrackDuration>'
                         f"<RelTime>{hms(self.position())}</RelTime><AbsTime>{hms(self.position())}</AbsTime></u:GetPositionInfoResponse>")
        return 200, f'<u:{action}Response xmlns:u="{u}"></u:{action}Response>'

    def _watch(self, at, why):
        uri = self.uri
        try:
            if "stream.mp4" in uri or "stream.ts" in uri:
                self.watcher.n += 1
                file = self.folder / f"stream-{self.watcher.n}.mp4"
                with urllib.request.urlopen(uri, timeout=30) as r:
                    file.write_bytes(r.read(4_000_000))
                seen = {"url": uri, "at": at, "bytes": file.stat().st_size, **self.watcher.look(file, 0.5, file.stem)}
            else:
                seen = self.watcher.file(uri, at)
            self.duration = self.duration or seen.get("duration") or 0.0
        except Exception as e:
            seen = {"error": f"{type(e).__name__}: {e}"[:400], "url": uri}
        self.note("fetched", why=why, **seen)

    def _captions(self, url):
        try:
            self.note("captions", url=url, text=fetch(url).decode("utf-8", "replace")[:1500])
        except Exception as e:
            self.note("captions", url=url, error=str(e)[:300])

    def answer_ssdp(self):
        """Answers SSDP searches for a renderer, as a TV on the network does."""
        def run():
            s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, socket.IPPROTO_UDP)
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            if hasattr(socket, "SO_REUSEPORT"):
                try:
                    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
                except OSError:
                    pass
            try:
                s.bind(("", 1900))
            except OSError as e:
                self.note("ssdp-error", error=f"bind: {e!r}")
                return
            group = socket.inet_aton("239.255.255.250")
            for iface in sorted(addresses()):
                try:
                    s.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP, group + socket.inet_aton(iface))
                    self.note("ssdp-joined", on=iface)
                except OSError as e:
                    self.note("ssdp-error", error=f"join on {iface}: {e!r}")
            while True:
                data, addr = s.recvfrom(4096)
                text = data.decode("utf-8", "replace")
                if not text.startswith("M-SEARCH"):
                    continue
                self.note("searched", by=addr[0], port=addr[1], st=re.search(r"ST:\s*(\S+)", text, re.I).group(1) if "ST:" in text.upper() else "")
                reply = ("HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nEXT:\r\n"
                         f"LOCATION: {self.location(local_ip(addr[0]))}\r\nSERVER: Example/1.0 UPnP/1.0\r\n"
                         "ST: urn:schemas-upnp-org:service:AVTransport:1\r\n"
                         f"USN: uuid:{self.udn}::urn:schemas-upnp-org:service:AVTransport:1\r\n\r\n")
                s.sendto(reply.encode(), addr)
        self.ssdp_thread = threading.Thread(target=run, daemon=True)
        self.ssdp_thread.start()

    def close(self):
        self.http.shutdown()


def addresses() -> set:
    """This machine's IPv4 addresses, the way out to a multicast group and to the world among them."""
    found = {"0.0.0.0", "127.0.0.1"}
    try:
        found |= {a[4][0] for a in socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET)}
    except OSError:
        pass
    for peer in ("239.255.255.250", "198.51.100.1"):
        ip = local_ip(peer)
        if ip:
            found.add(ip)
    return found


def search_once():
    """An SSDP search sent the way the app sends one: from any port, to the group, on the
    default way out. Whether the stand-in hears it says whether this runner loops multicast back."""
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        s.bind(("0.0.0.0", 0))
        port = s.getsockname()[1]
        s.sendto(b"M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\n"
                 b"ST: urn:schemas-upnp-org:service:AVTransport:1\r\n\r\n", ("239.255.255.250", 1900))
        return port, None
    except OSError as e:
        return None, repr(e)
    finally:
        s.close()


def local_ip(peer: str) -> str:
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        s.connect((peer, 9))
        return s.getsockname()[0]
    except OSError:
        return "127.0.0.1"
    finally:
        s.close()


def dev_file(folder: pathlib.Path, chromecast=None, renderer=None) -> pathlib.Path:
    """The file ANIBEAM_CAST_DEV names: what discovery cannot see."""
    lines = []
    if chromecast:
        lines.append(f"chromecast=127.0.0.1:{chromecast.port}")
    if renderer:
        lines.append(f"renderer={renderer.location()}")
    file = folder / "cast-dev"
    file.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return file
