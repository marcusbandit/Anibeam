#!/usr/bin/env python3
"""A page to watch the film on, draw a box around what is wrong and write a note beside it.

It answers on this machine's Tailscale address, or on localhost without Tailscale. Notes land in
build/review/ as they are typed (build/review-<film>/ with FILM set). Sending hands the new ones to the T3 Code thread named in
T3CODE_THREAD_ID, each with its time, scene, box in film pixels and a still with the box drawn on it.

Whoever fixes a note sets its "state" to "fixed" in notes.json; the page follows, and picks up a new
render by itself."""
import http.server, json, os, pathlib, re, shutil, subprocess, sys, threading, urllib.parse

here = pathlib.Path(__file__).resolve().parent
which = os.environ.get("FILM", "story")
if which not in ("story", "beams", "diorama"): sys.exit("FILM is story, beams or diorama")
sys.path.insert(0, str(here / ("diorama" if which == "diorama" else "story")))
import timeline as T
from timeline import SCENES

film = here / f"build/{which}/anibeam-{which}.mp4"
if which == "diorama" and not film.exists(): film = film.with_stem(film.stem + "-draft")
out = here / ("build/review" if which == "story" else f"build/review-{which}")
store = out / "notes.json"
fonts = here.parent / "apps/desktop/assets/fonts"
PORT = int(os.environ.get("PORT", 8799))
FILES = {"/": (here / "review.html", "text/html; charset=utf-8"), "/film.mp4": (film, "video/mp4"),
         "/logo.png": (here.parent / "assets/logo/logo.png", "image/png"),
         "/archivo.ttf": (fonts / "Archivo-Variable-Regular.ttf", "font/ttf"), "/b612.ttf": (fonts / "B612-Regular.ttf", "font/ttf")}
lock, sending = threading.Lock(), threading.Lock()


def address():
    if shutil.which("tailscale"):
        said = subprocess.run(["tailscale", "status", "--self", "--json"], capture_output=True, text=True)
        if said.returncode == 0 and (net := json.loads(said.stdout))["BackendState"] == "Running" and (me := net["Self"])["TailscaleIPs"]:
            return me["TailscaleIPs"][0], me["DNSName"].rstrip(".")
    return "127.0.0.1", "localhost"


def notes(): return json.loads(store.read_text()) if store.exists() else []


def keep(all_):
    out.mkdir(parents=True, exist_ok=True)
    tmp = store.with_suffix(".tmp")
    tmp.write_text(json.dumps(all_, indent=1, ensure_ascii=False))
    tmp.replace(store)


def clean(raw):
    """Only what a note is made of, in range, whatever was posted."""
    box = raw.get("box")
    if box is not None:
        x, y, w, h = (min(1.0, max(0.0, float(v))) for v in box)
        box = [x, y, min(w, 1 - x), min(h, 1 - y)]
    if not re.fullmatch(r"[a-z0-9]{1,32}", raw["id"]): raise ValueError("id")
    return {"id": raw["id"], "t": min(T.LENGTH, max(0.0, float(raw["t"]))), "box": box, "text": str(raw["text"]).strip()[:4000]}


def pixels(box): return [round(v * (T.W, T.H)[i % 2]) for i, v in enumerate(box)]


def still(note):
    """The very frame the note is about, its box drawn on."""
    path = out / f"{note['id']}.png"
    mark = f"scale={T.W}:{T.H}"         # a draft is smaller than the film it stands for
    if note["box"]:
        x, y, w, h = pixels(note["box"])
        mark += f",drawbox={x}:{y}:{max(4, w)}:{max(4, h)}:red:4"
    frame = min(int(note["t"] * T.FPS + .01), int(T.LENGTH * T.FPS) - 1)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(max(0, (frame - .5) / T.FPS)), "-i", str(film), "-vf", mark, "-frames:v", "1", str(path)], check=True)
    return path


def brief(new):
    lines = [f"Notes on the promo video, from the review page ({len(new)}). Set a note's state to \"fixed\" in {store} once it is dealt with.", ""]
    for i, n in enumerate(sorted(new, key=lambda n: n["t"]), 1):
        scene = [name for name, at in SCENES if at <= n["t"]][-1]
        where = "box x={} y={} w={} h={} of {}x{}".format(*pixels(n["box"]), T.W, T.H) if n["box"] else "whole picture"
        lines += [f"{i}. {n['t']:.2f} s, {scene}, {where} (note {n['id']})", *("   " + line for line in n["text"].splitlines()), f"   Still: {still(n)}", ""]
    return "\n".join(lines)


def send():
    with lock:
        new = [n for n in notes() if n["state"] == "new"]
    if not new: return
    subprocess.run(["t3", "thread", "send", os.environ["T3CODE_THREAD_ID"], "-"], input=brief(new), text=True, check=True, timeout=60, stdout=subprocess.DEVNULL)
    went = {n["id"]: n for n in new}
    with lock:
        # One rewritten while it was on its way still has to go
        keep([{**n, "state": "sent"} if n["state"] == "new" and n == went.get(n["id"]) else n for n in notes()])


class Page(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_): pass

    def reply(self, code, body=b"", kind="application/json", **head):
        self.send_response(code)
        for k, v in {"Content-Type": kind, "Content-Length": str(len(body)), "Cache-Control": "no-cache", **head}.items(): self.send_header(k.replace("_", "-"), v)
        self.end_headers()
        self.wfile.write(body)

    def state(self):
        with lock: all_ = notes()
        self.reply(200, json.dumps({"film": film.stat().st_mtime_ns if film.exists() else 0, "length": T.LENGTH, "fps": T.FPS, "scenes": SCENES, "notes": all_}).encode())

    def ours(self):
        """A note becomes a prompt, so only this page may write one: no other site, no rebound name."""
        return self.headers.get("Host") in HOSTS and self.headers.get("Origin") in {f"http://{h}" for h in HOSTS}

    def do_GET(self):
        path = urllib.parse.urlsplit(self.path).path
        if self.headers.get("Host") not in HOSTS: return self.reply(403)
        if path == "/state": return self.state()
        if path not in FILES or not FILES[path][0].exists(): return self.reply(404)
        file, kind = FILES[path]
        with file.open("rb") as f:
            size = os.fstat(f.fileno()).st_size
            asked = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
            a, b = (int(asked[1]), min(int(asked[2] or size), size - 1)) if asked else (0, size - 1)
            if a > b: return self.reply(416, Content_Range=f"bytes */{size}")
            self.send_response(206 if asked else 200)
            if asked: self.send_header("Content-Range", f"bytes {a}-{b}/{size}")
            for k, v in (("Content-Type", kind), ("Content-Length", str(b - a + 1)), ("Accept-Ranges", "bytes"), ("Cache-Control", "no-cache")): self.send_header(k, v)
            self.end_headers()
            f.seek(a)
            left = b - a + 1
            try:
                while left and (piece := f.read(min(left, 1 << 18))):
                    self.wfile.write(piece)
                    left -= len(piece)
            except (BrokenPipeError, ConnectionResetError):   # the browser seeks by hanging up
                self.close_connection = True

    def do_POST(self):
        body = self.rfile.read(min(int(self.headers.get("Content-Length") or 0), 1 << 16))
        if not self.ours(): return self.reply(403)
        try:
            if self.path == "/note":
                note = {**clean(json.loads(body)), "state": "new"}
                with lock:
                    keep(sorted([n for n in notes() if n["id"] != note["id"]] + [note], key=lambda n: n["t"]))
            elif self.path == "/remove":
                gone = json.loads(body)["id"]
                with lock: keep([n for n in notes() if n["id"] != gone])
            elif self.path == "/send":
                with sending: send()         # two open pages may both ask
            else: return self.reply(404)
        except (KeyError, TypeError, ValueError): return self.reply(400)
        except (OSError, subprocess.SubprocessError) as e:
            print("not sent:", e, flush=True)
            return self.reply(502)
        self.state()


if __name__ == "__main__":
    if "T3CODE_THREAD_ID" not in os.environ: sys.exit("set T3CODE_THREAD_ID to the thread that gets the notes")
    ip, name = address()
    HOSTS = {f"{h}:{PORT}" for h in (ip, name)}
    print(f"http://{name}:{PORT}/", flush=True)
    http.server.ThreadingHTTPServer((ip, PORT), Page).serve_forever()
