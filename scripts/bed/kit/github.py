"""A stand-in for api.github.com's release list, the one thing the in-app updater asks, so a
released build is offered exactly the releases a check names. Over TLS under its real name: a
CA made on the runner goes into the system's trust store and the hosts file points the name
home, both taken back after. The files the releases list are still fetched from github.com.

    lists = github.releases(["v2.7.0-nightly...", "v2.6.0"])   # before the name is moved
    with github.StandIn(bed, lists) as s:
        ...                                                    # s.asked: what the app asked
"""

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
import subprocess
import threading
import time

from .checks import Blocked

HOST = "api.github.com"
MARK = "# anibeam-testbed-github"
CA_NAME = "Anibeam testbed GitHub stand-in"
REPO = os.environ.get("GITHUB_REPOSITORY", "marcusbandit/Anibeam")


def releases(tags) -> list:
    """The releases as GitHub lists them, read before the stand-in takes the name."""
    out = []
    for tag in tags:
        done = subprocess.run(["gh", "api", f"repos/{REPO}/releases/tags/{tag}"], capture_output=True, text=True, timeout=120)
        if done.returncode:
            raise Blocked(f"GitHub did not list {tag}: {done.stderr[-300:]}")
        out.append(json.loads(done.stdout))
    return out


def made_up(tag: str, like: dict) -> dict:
    """A release nobody published, shaped like `like`, for the track checks. Its files point
    at nothing; only the offer is looked at."""
    r = json.loads(json.dumps(like))
    r["tag_name"], r["name"] = tag, f"Anibeam {tag.lstrip('v')} · Example"
    r["html_url"] = f"https://github.com/{REPO}/releases/tag/{tag}"
    r["prerelease"] = "nightly" in tag
    for a in r.get("assets", []):
        a["browser_download_url"] = "https://example.com/none/" + a["name"]
    return r


def _run(args, sudo=False, check=True):
    if sudo and platform.system() != "Windows":
        args = ["sudo", "-n", *args]
    env = dict(os.environ, MSYS_NO_PATHCONV="1", MSYS2_ARG_CONV_EXCL="*")
    done = subprocess.run([str(a) for a in args], capture_output=True, text=True, env=env, timeout=120)
    if check and done.returncode:
        raise Blocked(f"{' '.join(map(str, args))[:200]} failed: {(done.stdout + done.stderr)[-800:]}")
    return done


def openssl() -> str:
    found = shutil.which("openssl")
    if not found and platform.system() == "Windows":
        git = pathlib.Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Git" / "usr" / "bin" / "openssl.exe"
        found = str(git) if git.exists() else None
    if not found:
        raise Blocked("this runner has no openssl to make a certificate with")
    return found


def certs(folder: pathlib.Path):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "ca.cnf").write_text(
        f"[req]\nprompt = no\ndistinguished_name = dn\nx509_extensions = v3_ca\n[dn]\nCN = {CA_NAME}\n"
        "[v3_ca]\nbasicConstraints = critical, CA:TRUE\nkeyUsage = critical, keyCertSign, cRLSign\nsubjectKeyIdentifier = hash\n",
        encoding="utf-8")
    (folder / "leaf.cnf").write_text(
        f"[req]\nprompt = no\ndistinguished_name = dn\n[dn]\nCN = {HOST}\n"
        "[v3_leaf]\nbasicConstraints = critical, CA:FALSE\nkeyUsage = critical, digitalSignature, keyEncipherment\n"
        f"extendedKeyUsage = serverAuth\nsubjectAltName = DNS:{HOST}\nsubjectKeyIdentifier = hash\nauthorityKeyIdentifier = keyid\n",
        encoding="utf-8")
    f = {n: str(folder / n) for n in ("ca.cnf", "ca.key", "ca.pem", "leaf.cnf", "leaf.key", "leaf.csr", "leaf.pem")}
    o = openssl()
    _run([o, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-sha256", "-days", "7", "-config", f["ca.cnf"],
          "-keyout", f["ca.key"], "-out", f["ca.pem"]])
    _run([o, "req", "-new", "-newkey", "rsa:2048", "-nodes", "-sha256", "-config", f["leaf.cnf"],
          "-keyout", f["leaf.key"], "-out", f["leaf.csr"]])
    _run([o, "x509", "-req", "-sha256", "-days", "7", "-in", f["leaf.csr"], "-CA", f["ca.pem"], "-CAkey", f["ca.key"],
          "-set_serial", str(secrets.randbits(63)), "-extfile", f["leaf.cnf"], "-extensions", "v3_leaf", "-out", f["leaf.pem"]])
    return folder / "ca.pem", folder / "leaf.pem", folder / "leaf.key"


def trust(ca: pathlib.Path, on: bool):
    system = platform.system()
    if system == "Linux":
        if on:
            _run(["cp", ca, "/usr/local/share/ca-certificates/anibeam-testbed-github.crt"], sudo=True)
            _run(["update-ca-certificates"], sudo=True)
        else:
            _run(["rm", "-f", "/usr/local/share/ca-certificates/anibeam-testbed-github.crt"], sudo=True, check=False)
            _run(["update-ca-certificates", "--fresh"], sudo=True, check=False)
    elif system == "Darwin":
        if on:
            _run(["security", "add-trusted-cert", "-d", "-r", "trustRoot", "-k", "/Library/Keychains/System.keychain", ca], sudo=True)
        else:
            _run(["security", "delete-certificate", "-c", CA_NAME, "/Library/Keychains/System.keychain"], sudo=True, check=False)
    else:
        if on:
            _run(["certutil", "-addstore", "-f", "Root", ca])
        else:
            _run(["certutil", "-delstore", "Root", CA_NAME], check=False)


def hosts_file() -> pathlib.Path:
    if platform.system() == "Windows":
        return pathlib.Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "drivers" / "etc" / "hosts"
    return pathlib.Path("/etc/hosts")


def point(scratch: pathlib.Path, on: bool):
    lines = [l for l in hosts_file().read_text("utf-8", "replace").splitlines() if not l.endswith(MARK)]
    if on:
        lines += [f"127.0.0.1 {HOST} {MARK}", f"::1 {HOST} {MARK}"]
    text = "\n".join(lines) + "\n"
    if platform.system() == "Windows":
        hosts_file().write_text(text, encoding="utf-8")
        _run(["ipconfig", "/flushdns"], check=False)
        return
    scratch.write_text(text, encoding="utf-8")
    _run(["cp", scratch, hosts_file()], sudo=True)
    if platform.system() == "Darwin":
        _run(["dscacheutil", "-flushcache"], sudo=True, check=False)
        _run(["killall", "-HUP", "mDNSResponder"], sudo=True, check=False)


def resolved() -> set:
    try:
        return {a[4][0] for a in socket.getaddrinfo(HOST, 443, proto=socket.IPPROTO_TCP)}
    except OSError as e:
        return {str(e)}


class _Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, address, handler, context, family):
        self.address_family, self.context = family, context
        super().__init__(address, handler)

    def get_request(self):
        sock, addr = self.socket.accept()
        return self.context.wrap_socket(sock, server_side=True, do_handshake_on_connect=False), addr

    def handle_error(self, request, client_address):
        pass


class StandIn:
    def __init__(self, bed, listed: list):
        self.bed, self.listed = bed, listed
        self.folder = bed.work / "github-standin"
        self.asked, self.servers, self.lock = [], [], threading.Lock()

    def __enter__(self):
        try:
            self.start()
        except BaseException:
            self.stop()
            raise
        return self

    def __exit__(self, *exc):
        self.stop()

    def answer(self, path: str):
        if path.split("?")[0].rstrip("/") == f"/repos/{REPO}/releases":
            return 200, self.listed
        return 404, {"message": "Not Found"}

    def start(self):
        ca, cert, key = certs(self.folder)
        self.ca = ca
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        context.set_alpn_protocols(["http/1.1"])
        stand = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def do_GET(self):
                with stand.lock:
                    stand.asked.append(self.path)
                status, body = stand.answer(self.path)
                data = json.dumps(body).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json; charset=utf-8")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def log_message(self, *a):
                pass

        if platform.system() == "Linux":
            _run(["sysctl", "-w", "net.ipv4.ip_unprivileged_port_start=0"], sudo=True)
        families = [(socket.AF_INET, "127.0.0.1")] + ([(socket.AF_INET6, "::1")] if socket.has_ipv6 else [])
        if platform.system() == "Darwin":
            # macOS lets a user bind a low port on every address, but not on one of them
            families = [(socket.AF_INET, "0.0.0.0")] + ([(socket.AF_INET6, "::")] if socket.has_ipv6 else [])
        for family, address in families:
            try:
                server = _Server((address, 443), Handler, context, family)
            except OSError as e:
                if family == socket.AF_INET:
                    raise Blocked(f"port 443 could not be had for the stand-in: {e}")
                continue
            threading.Thread(target=server.serve_forever, daemon=True).start()
            self.servers.append(server)
        trust(ca, True)
        point(self.folder / "hosts", True)
        # The resolver takes the hosts file up a moment later on a Mac
        end, nudged = time.monotonic() + 120, time.monotonic()
        while time.monotonic() < end:
            found = resolved()
            if found and found <= {"127.0.0.1", "::1"}:
                break
            if platform.system() == "Darwin" and time.monotonic() - nudged > 10:
                # A resolver that kept its answer is started again
                _run(["dscacheutil", "-flushcache"], sudo=True, check=False)
                _run(["killall", "mDNSResponder"], sudo=True, check=False)
                nudged = time.monotonic()
            time.sleep(0.5)
        else:
            lines = [l for l in hosts_file().read_text("utf-8", "replace").splitlines() if HOST in l]
            raise Blocked(f"{HOST} still resolves to {sorted(found)} after the hosts file points it here: {lines}")

    def stop(self):
        for s in self.servers:
            s.shutdown()
            s.server_close()
        self.servers = []
        try:
            point(self.folder / "hosts", False)
        finally:
            if getattr(self, "ca", None):
                trust(self.ca, False)
