"""qBittorrent from the check's side: its Web API, to see what the client really holds without
asking Anibeam, the person's own qbittorrent-nox on a Linux runner, and the profile of
Anibeam's own client kept off the DHT."""

import base64
import hashlib
import http.cookiejar
import json
import os
import pathlib
import platform
import shutil
import socket
import subprocess
import time
import urllib.parse
import urllib.request

from .checks import Blocked, Failed

USER, PASSWORD = "alex", "bed-secret-1"


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Api:
    def __init__(self, url: str, user: str = "", password: str = ""):
        self.url = url.rstrip("/")
        self.user, self.password = user, password
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
        self.logged = False

    def _send(self, path, form=None, files=None, timeout=20):
        data, headers = None, {"Referer": self.url}
        if files:
            boundary = "bedboundary7f3a"
            parts = []
            for k, v in (form or {}).items():
                parts.append(f"--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n".encode())
            for name, blob in files.items():
                parts.append(f"--{boundary}\r\nContent-Disposition: form-data; name=\"torrents\"; filename=\"{name}\"\r\n"
                             "Content-Type: application/x-bittorrent\r\n\r\n".encode() + blob + b"\r\n")
            data = b"".join(parts) + f"--{boundary}--\r\n".encode()
            headers["Content-Type"] = f"multipart/form-data; boundary={boundary}"
        elif form is not None:
            data = urllib.parse.urlencode(form).encode()
        req = urllib.request.Request(f"{self.url}/api/v2/{path}", data=data, headers=headers)
        with self.opener.open(req, timeout=timeout) as r:
            return r.read()

    def call(self, path, form=None, files=None):
        if self.user and not self.logged:
            said = self._send("auth/login", {"username": self.user, "password": self.password})
            if said.strip() != b"Ok.":
                raise Failed(f"qBittorrent refused the check's own login: {said[:100]!r}")
            self.logged = True
        return self._send(path, form, files)

    def up(self) -> bool:
        try:
            self.call("app/version")
            return True
        except OSError:
            return False

    def torrents(self) -> list[dict]:
        return json.loads(self.call("torrents/info"))

    def torrent(self, h: str) -> dict | None:
        return next((t for t in self.torrents() if t["hash"] == h), None)

    def files(self, h: str) -> list[dict]:
        return json.loads(self.call(f"torrents/files?hash={h}"))

    def add_file(self, name: str, meta: bytes, save: str, **more):
        self.call("torrents/add", {"savepath": save, **more}, files={name: meta})

    def rules(self) -> dict:
        return json.loads(self.call("rss/rules"))

    def feeds(self) -> dict:
        return json.loads(self.call("rss/items?withData=false"))

    def wait(self, test, timeout=120, what="the client"):
        end = time.monotonic() + timeout
        last = None
        while time.monotonic() < end:
            try:
                last = test()
                if last:
                    return last
            except OSError as e:
                last = e
            time.sleep(1)
        raise Failed(f"{what} did not get there in {timeout} s, last seen: {str(last)[:600]}")


def _ini(profile: pathlib.Path) -> pathlib.Path:
    name = "qBittorrent.conf" if platform.system() == "Linux" else "qBittorrent.ini"
    return profile / "qBittorrent" / "config" / name


QUIET = {
    "BitTorrent": {
        "Session\\DHTEnabled": "false", "Session\\PeXEnabled": "false", "Session\\LSDEnabled": "false",
        "Session\\Interface": "", "Session\\InterfaceAddress": "",
    },
    "Network": {"PortForwardingEnabled": "false"},
    # qBittorrent reads a feed every 30 minutes by default; a check waits for one minute
    "RSS": {"Session\\RefreshInterval": "1"},
}


def write_ini(file: pathlib.Path, sections: dict):
    file.parent.mkdir(parents=True, exist_ok=True)
    text = "".join(f"[{s}]\n" + "".join(f"{k}={v}\n" for k, v in keys.items()) + "\n" for s, keys in sections.items())
    file.write_text(text, encoding="utf-8")


def quiet_own(profile: pathlib.Path):
    """Keeps Anibeam's own qBittorrent, whose profile is `profile` (<data folder>/qbittorrent),
    off the DHT, peer exchange, local discovery and port mapping, and has it read feeds each
    minute. Anibeam writes its own keys beside these when it sets the client up, and keeps
    every other key as it finds it."""
    write_ini(_ini(profile), QUIET)


def own_port(profile: pathlib.Path) -> int | None:
    """The Web UI port Anibeam wrote into its own client's profile."""
    try:
        text = _ini(profile).read_text("utf-8")
    except OSError:
        return None
    for line in text.splitlines():
        if line.strip().startswith("WebUI\\Port="):
            return int(line.split("=", 1)[1])
    return None


# Anibeam's own client only: its profile is <data folder>/qbittorrent, under <root>/data or the
# anibeam data folder; the person's own client is elsewhere
OWN_PATTERN = "qbittorrent-nox --profile=.*(data|anibeam)/qbittorrent"


def stop_own():
    """Ends every qbittorrent-nox Anibeam left running: it outlives the app on purpose."""
    if platform.system() == "Windows":
        subprocess.run(["taskkill", "/F", "/T", "/IM", "qbittorrent-nox.exe"], capture_output=True)
    else:
        subprocess.run(["pkill", "-9", "-f", OWN_PATTERN], capture_output=True)
    time.sleep(1)


def own_address(status: dict) -> str:
    return status["settings"]["torrent_url"]


# The person's own client ------------------------------------------------------------------

def _pbkdf2(password: str) -> str:
    salt = os.urandom(16)
    key = hashlib.pbkdf2_hmac("sha512", password.encode(), salt, 100000, 64)
    return f"@ByteArray({base64.b64encode(salt).decode()}:{base64.b64encode(key).decode()})"


def install_nox():
    if shutil.which("qbittorrent-nox"):
        return shutil.which("qbittorrent-nox")
    if platform.system() != "Linux":
        raise Blocked("the person's own qbittorrent-nox is set up on Linux runners only")
    done = subprocess.run("sudo apt-get install -y -qq qbittorrent-nox", shell=True, capture_output=True, text=True, timeout=600)
    if done.returncode or not shutil.which("qbittorrent-nox"):
        raise Blocked(f"apt could not install qbittorrent-nox: {done.stderr[-600:]}")
    return shutil.which("qbittorrent-nox")


class OwnClient:
    """The person's own qbittorrent-nox, as somebody runs it: a Web UI with a login, a save
    folder of its own, running before Anibeam is ever opened."""

    def __init__(self, folder: pathlib.Path, save: pathlib.Path):
        self.exe = install_nox()
        self.folder, self.save = folder, save
        self.port = free_port()
        self.url = f"http://127.0.0.1:{self.port}"
        self.process = None

    def start(self):
        sections = {k: dict(v) for k, v in QUIET.items()}
        sections["LegalNotice"] = {"Accepted": "true"}
        sections["BitTorrent"]["Session\\DefaultSavePath"] = self.save.as_posix()
        sections["BitTorrent"]["Session\\Port"] = str(free_port())
        sections["Preferences"] = {
            "WebUI\\Address": "127.0.0.1", "WebUI\\Port": str(self.port), "WebUI\\LocalHostAuth": "true",
            "WebUI\\Username": USER, "WebUI\\Password_PBKDF2": _pbkdf2(PASSWORD), "WebUI\\CSRFProtection": "true",
        }
        sections["RSS"].update({"Session\\EnableProcessing": "true", "AutoDownloader\\EnableProcessing": "true"})
        write_ini(_ini(self.folder), sections)
        self.save.mkdir(parents=True, exist_ok=True)
        self.log = open(self.folder / "nox.log", "ab")
        args = [self.exe, f"--profile={self.folder}"]
        helps = subprocess.run([self.exe, "--help"], capture_output=True, text=True, timeout=30)
        if "--confirm-legal-notice" in helps.stdout + helps.stderr:
            args.append("--confirm-legal-notice")
        self.process = subprocess.Popen(args, stdout=self.log, stderr=self.log, stdin=subprocess.DEVNULL)
        api = self.api()

        def answers():
            if self.process.poll() is not None:
                raise Failed(f"qbittorrent-nox exited with {self.process.returncode}: {self.log_tail()}")
            api.call("app/version")
            return True
        try:
            api.wait(answers, 60, "the person's own qBittorrent")
        except Failed as e:
            raise Failed(f"{e} | log: {self.log_tail()}") from None
        return self

    def log_tail(self) -> str:
        self.log.flush()
        return (self.folder / "nox.log").read_text(errors="replace")[-800:]

    def api(self) -> Api:
        return Api(self.url, USER, PASSWORD)

    def stop(self):
        if self.process and self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(20)
            except subprocess.TimeoutExpired:
                self.process.kill()
        self.process = None
