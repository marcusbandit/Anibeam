"""An iPhone simulator on a Mac runner: simctl installs, starts and photographs the app, idb
taps the native tab bar and menu by their accessibility labels, and the Mac's own text
recognition reads what Slint draws, which hands iOS no accessibility tree. One simulator a
job, booted at the first check that asks for it."""

import json
import os
import pathlib
import plistlib
import shutil
import subprocess
import time

from .checks import Blocked, Failed

HERE = pathlib.Path(__file__).resolve().parent
OCR = r"""
import Foundation
import Vision
let url = URL(fileURLWithPath: CommandLine.arguments[1])
let handler = VNImageRequestHandler(url: url)
let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.usesLanguageCorrection = false
try handler.perform([request])
var out: [[String: Any]] = []
for r in request.results ?? [] {
    guard let c = r.topCandidates(1).first else { continue }
    let b = r.boundingBox
    out.append(["text": c.string, "x": b.minX, "y": 1 - b.maxY, "w": b.width, "h": b.height])
}
print(String(data: try JSONSerialization.data(withJSONObject: out), encoding: .utf8)!)
"""


def run(*args, timeout=300, check=True, env=None):
    try:
        done = subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=timeout,
                              env={**os.environ, **(env or {})})
    except subprocess.TimeoutExpired:
        raise Failed(f"{' '.join(map(str, args))[:160]} ran past {timeout} s")
    if check and done.returncode:
        raise Failed(f"{' '.join(map(str, args))[:160]} exited {done.returncode}: {(done.stdout + done.stderr)[-1500:]}")
    return done.stdout


class Sim:
    _one = None

    def __init__(self):
        self.home = pathlib.Path(os.environ.get("RUNNER_TEMP") or "/tmp") / "bed-sim"
        self.home.mkdir(parents=True, exist_ok=True)

    @classmethod
    def get(cls, bed=None) -> "Sim":
        if cls._one is None:
            sim = cls()
            sim.boot()
            cls._one = sim
        if bed is not None:
            bed.note(cls._one.about)
        return cls._one

    def boot(self):
        if not shutil.which("xcrun"):
            raise Blocked("this runner has no Xcode")
        listed = json.loads(run("xcrun", "simctl", "list", "devices", "available", "-j"))
        phones = []
        for runtime, devices in listed["devices"].items():
            if "iOS" not in runtime:
                continue
            version = tuple(int(x) for x in runtime.rsplit("iOS-", 1)[-1].split("-") if x.isdigit())
            for d in devices:
                if d["name"].startswith("iPhone") and "Pro Max" not in d["name"] and "SE" not in d["name"]:
                    phones.append((version, d["name"], d["udid"]))
        if not phones:
            raise Blocked("this runner has no iPhone simulator")
        version, name, self.udid = sorted(phones)[-1]
        run("xcrun", "simctl", "boot", self.udid, check=False)
        run("xcrun", "simctl", "bootstatus", self.udid, "-b", timeout=600)
        self.about = f"{name}, iOS {'.'.join(map(str, version))}"
        # Light, English, and a status bar that does not change between pictures
        run("xcrun", "simctl", "ui", self.udid, "appearance", "dark", check=False)
        run("xcrun", "simctl", "status_bar", self.udid, "override", "--time", "9:41", "--batteryLevel", "100", check=False)
        # idb's first look starts its companion, which can take a slow runner a minute or more. It
        # is made here, at the home screen, so no app is blamed for it. The first iPhone check of a
        # run pays for the time, so each check's own limit has room for it.
        if shutil.which("idb"):
            started = time.monotonic()
            try:
                self.idb("ui", "describe-all", "--json", timeout=300)
                self.about += f", idb ready after {time.monotonic() - started:.0f} s"
            except Failed as e:
                self.about += f", {e}"

    # The app

    def install(self, app):
        run("xcrun", "simctl", "install", self.udid, app, timeout=300)

    def uninstall(self, bundle):
        run("xcrun", "simctl", "uninstall", self.udid, bundle, check=False)

    def installed(self, bundle):
        out = run("xcrun", "simctl", "listapps", self.udid, check=False)
        return f'"{bundle}"' in out or f"{bundle} =" in out

    def launch(self, bundle, name="app", env=None, args=()):
        """Starts the app with its output in files; returns its pid."""
        self.out_file = self.home / f"{name}.out"
        self.err_file = self.home / f"{name}.err"
        extra = {f"SIMCTL_CHILD_{k}": str(v) for k, v in (env or {}).items()}
        said = run("xcrun", "simctl", "launch", "--terminate-running-process",
                   f"--stdout={self.out_file}", f"--stderr={self.err_file}", self.udid, bundle, *args, env=extra)
        return said.strip().rsplit(" ", 1)[-1]

    def terminate(self, bundle):
        run("xcrun", "simctl", "terminate", self.udid, bundle, check=False)

    def running(self, bundle):
        out = run("xcrun", "simctl", "spawn", self.udid, "launchctl", "list", check=False)
        return any(bundle in line and not line.split()[0] == "-" for line in out.splitlines())

    def cpu(self, pid) -> float:
        """The seconds of processor time an app has used: a simulator's apps are the Mac's own."""
        said = run("ps", "-o", "time=", "-p", pid, check=False).strip()
        if not said:
            raise Failed("the app was gone while nobody touched it")
        total = 0.0
        for part in said.replace("-", ":").split(":"):
            total = total * 60 + float(part)
        return total

    def container(self, bundle, kind="data") -> pathlib.Path:
        return pathlib.Path(run("xcrun", "simctl", "get_app_container", self.udid, bundle, kind).strip())

    def output(self) -> str:
        text = ""
        for f in (getattr(self, "out_file", None), getattr(self, "err_file", None)):
            if f and f.exists():
                text += f.read_text("utf-8", "replace")
        return text

    def open_url(self, url):
        run("xcrun", "simctl", "openurl", self.udid, url, check=False)

    # Pictures and words

    def shot(self, file) -> pathlib.Path:
        file = pathlib.Path(file)
        file.parent.mkdir(parents=True, exist_ok=True)
        run("xcrun", "simctl", "io", self.udid, "screenshot", "--type=png", file, timeout=60)
        return file

    def read(self, png) -> list:
        """The words on a picture, with their place as fractions of it."""
        exe = self.home / "ocr"
        if not exe.exists():
            src = self.home / "ocr.swift"
            src.write_text(OCR)
            run("swiftc", "-O", "-o", exe, src, timeout=600)
        return json.loads(run(exe, png, timeout=120))

    def words(self, png) -> str:
        return " ".join(w["text"] for w in self.read(png))

    # Touch, by accessibility, through idb

    def idb(self, *args, timeout=60, check=True):
        if not shutil.which("idb"):
            raise Blocked("idb is not installed on this runner")
        return run("idb", *args, "--udid", self.udid, timeout=timeout, check=check)

    def tree(self) -> list:
        out = self.idb("ui", "describe-all", "--json", check=False).strip()
        try:
            data = json.loads(out)
        except ValueError:
            data = [json.loads(line) for line in out.splitlines() if line.startswith("{")]
        return data if isinstance(data, list) else [data]

    def labels(self) -> list:
        return [e.get("AXLabel") for e in self.tree() if e.get("AXLabel")]

    def tap(self, label, timeout=150):
        end = time.monotonic() + timeout
        seen, slow = [], ""
        while time.monotonic() < end:
            try:
                seen, slow = self.tree(), ""
            except Failed as e:  # one slow look on a busy runner is not the app's fault
                slow = f"; the last look failed: {e}"
                continue
            for e in seen:
                if e.get("AXLabel") == label:
                    f = e["frame"]
                    self.tap_at(f["x"] + f["width"] / 2, f["y"] + f["height"] / 2)
                    return e
            time.sleep(1)
        raise Failed(f"no {label!r} to tap; there is {[e.get('AXLabel') for e in seen if e.get('AXLabel')][:40]}{slow}")

    def tap_at(self, x, y):
        self.idb("ui", "tap", str(int(x)), str(int(y)))

    def swipe(self, x1, y1, x2, y2):
        self.idb("ui", "swipe", *map(lambda v: str(int(v)), (x1, y1, x2, y2)))


def info(app: pathlib.Path) -> dict:
    with open(pathlib.Path(app) / "Info.plist", "rb") as f:
        return plistlib.load(f)


def macho(data: bytes) -> dict:
    """The CPU and the platform a Mach-O file is built for."""
    import struct

    magic = struct.unpack("<I", data[:4])[0]
    if magic in (0xBEBAFECA, 0xCAFEBABE):
        n = struct.unpack(">I", data[4:8])[0]
        cpus = [struct.unpack(">I", data[8 + 20 * i:12 + 20 * i])[0] for i in range(n)]
        return {"fat": True, "cpus": cpus, "platform": None}
    if magic != 0xFEEDFACF:
        return {"fat": False, "cpus": [], "platform": None, "magic": hex(magic)}
    cpu, _, _, ncmds = struct.unpack("<iiII", data[4:20])
    off, platform, minos = 32, None, None
    for _ in range(ncmds):
        cmd, size = struct.unpack("<II", data[off:off + 8])
        if cmd == 0x32:  # LC_BUILD_VERSION
            platform, minos = struct.unpack("<II", data[off + 8:off + 16])
        off += size
    return {"fat": False, "cpus": [cpu & 0xFFFFFFFF], "platform": platform,
            "minos": f"{minos >> 16}.{(minos >> 8) & 0xFF}" if minos else None}
