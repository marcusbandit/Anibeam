"""An invented tailnet and home network on one Linux runner, and a phone that speaks the host's
protocol (crates/host-api) from any of their addresses.

Addresses live on dummy interfaces: `tailscale0` holds the tailnet's of the Anibeams here, which
the host finds on its own as it finds Tailscale's, `lan0` the home network's, and `bedout0` a
public address no tailnet or home network owns. The other tailnet devices' are routed here and on
no interface, since a host takes an address on one for its own computer. A request picks where it comes from with its source address.
`ANIBEAM_TAILSCALE_STATUS` names a file that stands in for `tailscale status --json`."""

import hashlib
import http.client
import json
import pathlib
import secrets
import subprocess
import sys
import time
import urllib.parse

from .checks import Blocked, Failed

PORT = 8790
DESK = "100.64.0.1"      # the host
LAPTOP = "100.64.0.3"    # a second Anibeam on the tailnet
PHONE = "100.64.0.2"     # the phone, on the tailnet
TV = "100.64.0.9"        # another device on the tailnet, switched off later
FRIEND = "100.64.0.5"    # another person's device on the tailnet
NOBODY = "100.64.0.77"   # a tailnet address the status does not name
# The home network in a unique-local IPv6 prefix, private as a router's own LAN is
HOME = "fd42:bed::1"     # the host on the home network
HOME_PHONE = "fd42:bed::20"
HOME_OTHER = "fd42:bed::21"   # another device in the phone's /64
HOME_AWAY = "fd42:bed:1::21"  # another device in another /64 of the home network
PUBLIC = "198.51.100.7"  # somewhere on the internet

_ready = False


def sudo(*args):
    done = subprocess.run(["sudo", "-n", *map(str, args)], capture_output=True, text=True)
    if done.returncode:
        raise Blocked(f"sudo {' '.join(map(str, args))}: {done.stderr.strip()}")
    return done


def network():
    """The interfaces and addresses, once per job."""
    global _ready
    if _ready:
        return
    if not sys.platform.startswith("linux"):
        raise Blocked("the invented networks are made with Linux dummy interfaces")
    for a in (PHONE, TV, FRIEND, NOBODY):
        sudo("ip", "route", "replace", "local", f"{a}/32", "dev", "lo")
    for name, addrs in (("tailscale0", [DESK, LAPTOP]),
                        ("lan0", [HOME, HOME_PHONE, HOME_OTHER, HOME_AWAY]),
                        ("bedout0", [PUBLIC])):
        have = subprocess.run(["ip", "link", "show", name], capture_output=True).returncode == 0
        if not have:
            sudo("ip", "link", "add", name, "type", "dummy")
        sudo("ip", "link", "set", name, "up")
        for a in addrs:
            six = ":" in a
            prefix = ("64" if a == HOME else "128") if six else "32"
            subprocess.run(["sudo", "-n", "ip", *(["-6"] if six else []), "addr", "add", f"{a}/{prefix}", "dev", name,
                            *(["nodad"] if six else [])], capture_output=True)
    _ready = True


def again():
    """Makes the interfaces anew, after a check took one away."""
    global _ready
    _ready = False
    network()


def status(self_ip, self_name, peers, user=100):
    """`tailscale status --json` as the host reads it. `peers` is (id, name, os, ip, online)."""
    return {
        "BackendState": "Running",
        "Self": {"ID": f"n{self_name}", "HostName": self_name, "UserID": user, "TailscaleIPs": [self_ip]},
        "Peer": {
            f"nodekey:{i:02x}": {"ID": pid, "HostName": name, "OS": os_, "Online": online, "UserID": user,
                                 "TailscaleIPs": [ip]}
            for i, (pid, name, os_, ip, online) in enumerate(peers)
        },
        "User": {str(user): {"ID": user, "LoginName": "alex@example.com", "DisplayName": "Alex Example"}},
    }


def desk_status():
    return status(DESK, "desk", [
        ("nLaptop", "laptop", "linux", LAPTOP, True),
        ("nPhone", "pixel", "android", PHONE, True),
        ("nTv", "tv", "android", TV, True),
    ])


def laptop_status():
    return status(LAPTOP, "laptop", [
        ("nDesk", "desk", "linux", DESK, True),
        ("nPhone", "pixel", "android", PHONE, True),
    ])


def write_status(folder: pathlib.Path, name, value) -> pathlib.Path:
    f = folder / f"tailscale-{name}.json"
    f.write_text(json.dumps(value, indent=1), encoding="utf-8")
    return f


# ---- the phone

def _crypto():
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey  # noqa: F401
    except ImportError:
        done = subprocess.run([sys.executable, "-m", "pip", "install", "--quiet", "--break-system-packages",
                               "cryptography"], capture_output=True, text=True)
        if done.returncode:
            raise Blocked(f"no ed25519 for the phone's key: {done.stderr[-500:]}")
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    from cryptography.hazmat.primitives import serialization
    return Ed25519PrivateKey, serialization


def sha(*parts, head: bytes) -> bytes:
    h = hashlib.sha256(head)
    for p in parts:
        h.update(p.lower().encode() + b"\n")
    return h.digest()


def pair_commit(device_key, host_key, nonce):
    return sha(device_key, host_key, nonce, head=b"anibeam-pair-commit v1\n").hex()


def pair_code(device_key, host_key, device_nonce, host_nonce):
    d = sha(device_key, host_key, device_nonce, host_nonce, head=b"anibeam-pair-code v1\n")
    return f"{int.from_bytes(d[:8], 'big') % 10**6:06d}"


class Answer:
    def __init__(self, status, headers, body: bytes):
        self.status, self.headers, self.body = status, headers, body

    @property
    def text(self):
        return self.body.decode("utf-8", "replace")

    def json(self):
        try:
            return json.loads(self.body)
        except ValueError:
            return None

    def __repr__(self):
        return f"{self.status} {self.text[:160]!r}"


def request(method, host, port, path, *, source=None, headers=None, body=b"", timeout=30) -> Answer:
    c = http.client.HTTPConnection(host, port, timeout=timeout, source_address=(source, 0) if source else None)
    try:
        h = {"Host": f"[{host}]:{port}" if ":" in host else f"{host}:{port}", **(headers or {})}
        if body:
            h.setdefault("Content-Type", "application/json")
        c.request(method, path, body=body or None, headers=h)
        r = c.getresponse()
        return Answer(r.status, dict(r.getheaders()), r.read())
    except (ConnectionError, OSError) as e:
        return Answer(0, {}, str(e).encode())
    finally:
        c.close()


class Phone:
    """A device with a key of its own, asking the host at `host`:`port` from `source`."""

    def __init__(self, host, port=PORT, source=None, seed: bytes | None = None, name="Pixel Example"):
        key_class, self._ser = _crypto()
        self.key = key_class.from_private_bytes(seed or secrets.token_bytes(32))
        self.host, self.port, self.source, self.name = host, port, source, name
        self.host_key = ""
        self.n = 0
        self.last = None

    @property
    def public(self):
        raw = self.key.public_key().public_bytes(self._ser.Encoding.Raw, self._ser.PublicFormat.Raw)
        return raw.hex()

    def at(self, host, port=PORT, source=None):
        """The same device asking another address."""
        other = Phone.__new__(Phone)
        other.__dict__.update(self.__dict__)
        other.host, other.port, other.source = host, port, source if source is not None else self.source
        return other

    def plain(self, method, path, **more) -> Answer:
        return request(method, self.host, self.port, path, source=self.source, **more)

    def hello(self) -> Answer:
        a = self.plain("GET", "/api/v1/hello")
        if a.status == 200 and a.json():
            self.host_key = a.json().get("key", "")
        return a

    def sent_to(self, path):
        sep = "&" if "?" in path else "?"
        return f"{path}{sep}at={self.host}-{self.port}"

    def proof(self, method, path, *, when=None, nonce=None):
        self.n += 1
        nonce = nonce or f"n{secrets.token_hex(6)}{self.n}"
        when = int(time.time()) if when is None else when
        msg = f"anibeam-proof v1\n{self.host_key}\n{self.public}\n{when}\n{nonce}\n{method.upper()}\n{path}".encode()
        sig = self.key.sign(msg).hex()
        return f"v1 {self.public} {when} {nonce} {sig}"

    def signed(self, method, path, body=b"", *, address=True, header=None, headers=None, **more) -> Answer:
        """A request as the phone signs it. Keeps what it sent in `last`, for a replay."""
        if address:
            path = self.sent_to(path)
        if body:
            sep = "&" if "?" in path else "?"
            path = f"{path}{sep}body={hashlib.sha256(body).hexdigest()}"
        header = header or self.proof(method, path)
        self.last = (method, path, header, body, dict(headers or {}))
        return self.plain(method, path, headers={**(headers or {}), "anibeam-proof": header}, body=body, **more)

    def replay(self, **more) -> Answer:
        method, path, header, body, headers = self.last
        return self.plain(method, path, headers={**headers, "anibeam-proof": header}, body=body, **more)

    def call(self, call: dict) -> Answer:
        return self.signed("POST", "/api/v1/call", json.dumps(call).encode())

    def pair_start(self):
        self.nonce = secrets.token_hex(32)
        commit = pair_commit(self.public, self.host_key, self.nonce)
        a = self.signed("POST", f"/api/v1/pair/start?commit={commit}&name={urllib.parse.quote(self.name, safe='')}")
        if a.status == 200:
            self.host_nonce = a.json()["host_nonce"]
        return a

    def pair_reveal(self):
        return self.signed("POST", f"/api/v1/pair/reveal?nonce={self.nonce}")

    def pair_answer(self, trust=True):
        return self.signed("POST", f"/api/v1/pair/answer?host_nonce={self.host_nonce}&trust={int(trust)}")

    def code(self):
        return pair_code(self.public, self.host_key, self.nonce, self.host_nonce)


def refused(a: Answer) -> bool:
    return a.status in (401, 403, 404, 405, 421, 423, 429) or a.status == 0


def wait(fn, timeout=30, what="it"):
    end = time.monotonic() + timeout
    last = None
    while time.monotonic() < end:
        last = fn()
        if last:
            return last
        time.sleep(0.5)
    raise Failed(f"{what} did not happen in {timeout} s (last: {last!r})")


def env_for(status_file=None, bind=None):
    env = {"ANIBEAM_TAILSCALE_STATUS": status_file, "ANIBEAM_HOST_BIND": bind}
    return {k: (str(v) if v is not None else None) for k, v in env.items()}


__all__ = ["network", "Phone", "request", "refused", "wait", "write_status", "desk_status", "laptop_status",
           "DESK", "LAPTOP", "PHONE", "TV", "FRIEND", "NOBODY", "HOME", "HOME_PHONE", "HOME_OTHER", "HOME_AWAY", "PUBLIC", "PORT",
           "env_for", "os"]
