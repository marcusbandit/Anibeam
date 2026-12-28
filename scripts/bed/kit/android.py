"""An Android emulator on the runner, driven over adb: the way a finger and the system use the
phone, read back through uiautomator and screencap. One emulator a job, booted at the first
check that asks for it and kept for the rest. install.sh made its AVD.

    phone = Phone.get(bed)          booted, rooted, the app gone
    phone.install(apk); phone.start()
    phone.tap("Settings"); phone.shot(bed.out / "settings.png")
    expect(not phone.trouble(), ...)   crashes and ANRs since the check began
"""

import json
import os
import pathlib
import re
import shutil
import subprocess
import time
import xml.etree.ElementTree as ET

from .checks import Blocked, Failed

PKG = "com.marcusrosado.anibeam"
AVD = os.environ.get("ANIBEAM_AVD", "bed_fold")
FILES = f"/data/data/{PKG}/files"
REPO = pathlib.Path(__file__).resolve().parents[3]


def sdk() -> pathlib.Path:
    for name in ("ANDROID_SDK_ROOT", "ANDROID_HOME"):
        if os.environ.get(name):
            return pathlib.Path(os.environ[name])
    raise Blocked("this runner has no Android SDK")


def words(lang="en") -> dict:
    """The catalog's simple lines, id to text, as the app shows them in `lang`."""
    out = {}
    for name in ("core", "desktop", "android"):
        file = REPO / "i18n" / lang / f"{name}.ftl"
        if not file.exists():
            continue
        for line in file.read_text("utf-8").splitlines():
            m = re.match(r"^([a-z][a-z0-9-]*) = (.+)$", line)
            if m and "{" not in m.group(2):
                out[m.group(1)] = m.group(2).strip()
    return out


class Node:
    __slots__ = ("text", "desc", "box", "clickable", "checked", "selected", "focused", "scrollable", "cls", "pkg")

    def __init__(self, a):
        self.text, self.desc = a.get("text", ""), a.get("content-desc", "")
        self.clickable = a.get("clickable") == "true"
        self.checked, self.selected = a.get("checked") == "true", a.get("selected") == "true"
        self.focused, self.scrollable = a.get("focused") == "true", a.get("scrollable") == "true"
        self.cls, self.pkg = a.get("class", ""), a.get("package", "")
        x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", a.get("bounds", "[0,0][0,0]")))
        self.box = (x1, y1, x2, y2)

    @property
    def label(self):
        return self.text or self.desc

    @property
    def middle(self):
        x1, y1, x2, y2 = self.box
        return (x1 + x2) // 2, (y1 + y2) // 2

    def __repr__(self):
        return f"{self.label!r}@{self.box}"


class Screen(list):
    """The nodes uiautomator saw, in order."""

    def labels(self, pkg=PKG):
        return [n.label for n in self if n.label and (not pkg or n.pkg == pkg)]

    def find(self, words, exact=True, pkg=PKG):
        want = [words] if isinstance(words, str) else list(words)
        for w in want:
            for n in self:
                if pkg and n.pkg != pkg:
                    continue
                for have in (n.text, n.desc):
                    if have and (have == w if exact else w.lower() in have.lower()):
                        return n
        return None

    def has(self, words, exact=True, pkg=PKG):
        return self.find(words, exact, pkg) is not None


class Phone:
    _one = None

    def __init__(self):
        self.sdk = sdk()
        self.adb_exe = str(self.sdk / "platform-tools" / "adb")
        self.serial = "emulator-5554"
        self.home = pathlib.Path(os.environ.get("RUNNER_TEMP") or "/tmp") / "bed-phone"
        self.home.mkdir(parents=True, exist_ok=True)
        self.logcat_file = self.home / "logcat.txt"
        self.mark_at = 0
        self.display = None

    # The emulator

    @classmethod
    def get(cls, bed=None) -> "Phone":
        if cls._one is None:
            phone = cls()
            phone.boot()
            cls._one = phone
        phone = cls._one
        if not phone.alive():
            raise Failed("the emulator died during an earlier check:\n" + phone.emulator_log()[-1500:])
        phone.mark()
        if bed is not None:
            bed.note(phone.about)
        return phone

    def boot(self, timeout=600):
        if not os.path.exists("/dev/kvm") or not os.access("/dev/kvm", os.R_OK | os.W_OK):
            raise Blocked("this runner has no usable /dev/kvm, so the emulator cannot run")
        emulator = self.sdk / "emulator" / "emulator"
        if not emulator.exists():
            raise Blocked("this runner's SDK has no emulator")
        self.log_handle = open(self.home / "emulator.log", "ab")
        self.process = subprocess.Popen(
            [str(emulator), "-avd", AVD, "-no-window", "-no-audio", "-no-boot-anim", "-no-snapshot",
             "-gpu", "swiftshader_indirect", "-memory", "3072", "-cores", "4", "-accel", "on",
             "-port", "5554"],
            stdout=self.log_handle, stderr=self.log_handle, stdin=subprocess.DEVNULL,
        )
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if self.process.poll() is not None:
                raise Blocked("the emulator ended at once:\n" + self.emulator_log()[-2000:])
            if self.getprop("sys.boot_completed") == "1":
                break
            time.sleep(2)
        else:
            raise Blocked(f"the emulator did not boot in {timeout} s:\n" + self.emulator_log()[-2000:])
        self.started = time.monotonic()
        self.adb("root", check=False, timeout=30)
        self.adb("wait-for-device", timeout=60)
        self.wait(lambda: self.getprop("sys.boot_completed") == "1", 120, "boot after adb root")
        for key in ("window_animation_scale", "transition_animation_scale", "animator_duration_scale"):
            self.sh(f"settings put global {key} 0")
        self.sh("settings put global stay_on_while_plugged_in 7")
        self.sh("settings put secure fold_lock_behavior_setting stay_awake_on_fold_key", check=False)
        self.sh("settings put secure immersive_mode_confirmations confirmed", check=False)
        self.sh("svc power stayon true", check=False)
        # Folding a Pixel locks it, which would hide the app between two pictures
        self.sh("locksettings set-disabled true", check=False)
        self.sh("input keyevent KEYCODE_WAKEUP", check=False)
        self.sh("wm dismiss-keyguard", check=False)
        self.logcat = subprocess.Popen(
            [self.adb_exe, "-s", self.serial, "logcat", "-v", "threadtime", *QUIET],
            stdout=open(self.logcat_file, "ab"), stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL,
        )
        self.about = (
            f"Android {self.getprop('ro.build.version.release')} (API {self.getprop('ro.build.version.sdk')}),"
            f" {self.getprop('ro.product.cpu.abi')}, {self.getprop('ro.product.model')}"
        )

    def alive(self):
        return self.process.poll() is None and self.getprop("sys.boot_completed") == "1"

    def emulator_log(self):
        return (self.home / "emulator.log").read_text("utf-8", "replace")

    # adb

    def adb(self, *args, timeout=120, check=True, binary=False, input=None):
        try:
            done = subprocess.run(
                [self.adb_exe, "-s", self.serial, *map(str, args)], capture_output=True, timeout=timeout, input=input,
            )
        except subprocess.TimeoutExpired:
            raise Failed(f"adb {' '.join(map(str, args))[:160]} ran past {timeout} s")
        if check and done.returncode:
            raise Failed(f"adb {' '.join(map(str, args))[:160]} exited {done.returncode}: "
                         f"{(done.stdout + done.stderr).decode('utf-8', 'replace')[-1500:]}")
        return done.stdout if binary else done.stdout.decode("utf-8", "replace")

    def sh(self, command, timeout=120, check=True):
        return self.adb("shell", command, timeout=timeout, check=check)

    def getprop(self, name):
        try:
            done = subprocess.run([self.adb_exe, "-s", self.serial, "shell", "getprop", name],
                                  capture_output=True, text=True, timeout=15)
            return done.stdout.strip()
        except subprocess.TimeoutExpired:
            return ""

    def wait(self, test, timeout, what, every=0.5):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            got = test()
            if got:
                return got
            time.sleep(every)
        raise Failed(f"waited {timeout} s for {what}")

    # The app

    def installed(self, pkg=PKG):
        return f"package:{pkg}" in self.sh(f"pm list packages {pkg}").split()

    def version(self, pkg=PKG):
        out = self.sh(f"dumpsys package {pkg}")
        name = re.search(r"versionName=(\S+)", out)
        code = re.search(r"versionCode=(\d+)", out)
        return (name.group(1) if name else ""), (int(code.group(1)) if code else 0)

    def install(self, apk, replace=False):
        args = ["install", "-g"] + (["-r"] if replace else []) + [str(apk)]
        said = self.adb(*args, timeout=600, check=False)
        if "Success" not in said:
            raise Failed(f"adb install {pathlib.Path(apk).name} said: {said.strip()[-800:]}")
        return said

    def uninstall(self, pkg=PKG):
        if self.installed(pkg):
            self.adb("uninstall", pkg, timeout=120)

    def start(self, wait_for=None, timeout=60):
        """Starts the app from its launcher icon, as a person does."""
        self.sh(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1", check=False)
        self.wait(lambda: self.top() == PKG, timeout, "the app in front")
        if wait_for:
            return self.wait_for(wait_for, timeout)
        self.settle()

    def stop(self):
        self.sh(f"am force-stop {PKG}")

    def pid(self):
        return self.sh(f"pidof {PKG}", check=False).strip()

    def top(self):
        out = self.sh("dumpsys activity activities", check=False)
        m = re.search(r"(?:topResumedActivity|mResumedActivity|ResumedActivity)[^\n]*? ([\w.]+)/", out)
        return m.group(1) if m else ""

    def settle(self, quiet=1.0, timeout=20):
        """Waits until two screens a moment apart look alike."""
        before, end = None, time.monotonic() + timeout
        while time.monotonic() < end:
            now = self.screen(retries=1, required=False)
            sig = [(n.label, n.box) for n in now]
            if sig and sig == before:
                return now
            before = sig
            time.sleep(quiet)
        return self.screen()

    # Reading and touching the screen

    def screen(self, retries=4, required=True) -> Screen:
        last = ""
        for _ in range(retries):
            out = self.adb("exec-out", "uiautomator", "dump", "--compressed", "/dev/tty", timeout=60, check=False)
            start, end = out.find("<?xml"), out.rfind("</hierarchy>")
            if start >= 0 and end > start:
                root = ET.fromstring(out[start:end + len("</hierarchy>")])
                return Screen(Node(e.attrib) for e in root.iter("node"))
            last = out[-300:]
            time.sleep(1)
        if required:
            raise Failed(f"uiautomator could not read the screen: {last}")
        return Screen()

    def wait_for(self, words, timeout=30, exact=True, gone=False):
        """Waits until one of the words is on screen (or none, with gone). Returns the node."""
        end, screen = time.monotonic() + timeout, Screen()
        while time.monotonic() < end:
            screen = self.screen()
            node = screen.find(words, exact)
            if (node is not None) != gone:
                return node or True
            time.sleep(0.7)
        raise Failed(f"waited {timeout} s for {'no ' if gone else ''}{words!r}; the screen says: {screen.labels()[:40]}")

    def tap(self, words, timeout=15, exact=True):
        node = self.wait_for(words, timeout, exact)
        self.tap_at(*node.middle)
        return node

    def tap_at(self, x, y):
        self.sh(f"input tap {x} {y}")

    def key(self, *names):
        for name in names:
            self.sh(f"input keyevent {name if name.startswith('KEYCODE_') else 'KEYCODE_' + name.upper()}")

    def back(self):
        self.key("BACK")
        time.sleep(0.6)

    def type(self, text):
        self.sh("input text " + _shell_quote(text.replace(" ", "%s")))

    def swipe(self, x1, y1, x2, y2, ms=300):
        self.sh(f"input swipe {x1} {y1} {x2} {y2} {ms}")

    def size(self):
        """The screen as it is turned now, from the top window's root."""
        s = self.screen(required=False)
        if s:
            return s[0].box[2], s[0].box[3]
        w, h = map(int, re.findall(r"(\d+)x(\d+)", self.sh("wm size"))[-1])
        return w, h

    def keyboard_up(self) -> bool:
        out = self.sh("dumpsys input_method", check=False)
        return bool(re.search(r"mInputShown=true|mIsInputViewShown=true|isInputViewShown=true", out))

    def keyboard(self):
        """The top of the on-screen keyboard while it is up, else None: the IME's inset as
        the window manager hands it to the app. Android writes it either way round:
        `type=ime frame=[..] visible=true` or `mType=ime, mFrame=[..], mVisible=true`."""
        if not self.keyboard_up():
            return None
        out = self.sh("dumpsys window", check=False)
        pat = r"m?[Tt]ype=ime\b[^{}\n]{0,200}?m?[Ff]rame=\[\d+,(\d+)\]\[\d+,(\d+)\][^{}\n]{0,200}?m?[Vv]isible=true"
        tops = [int(m.group(1)) for m in re.finditer(pat, out) if int(m.group(2)) > int(m.group(1)) > 0]
        return min(tops) if tops else -1

    def typed_in(self, node_words, text, exact=False):
        """Types into a field, as a finger does, and says what the keyboard then hides: the
        field itself or anything named in node_words, on the screen after typing. A top of -1
        means the keyboard was up but its top could not be read."""
        field = self.tap(node_words[0], exact=exact)
        for _ in range(3):
            self.type(text)
            time.sleep(1)
            # `input text` can drop a key on a busy emulator: what landed is checked
            got = next((n.text for n in self.screen() if n.pkg == PKG and n.text and text[:12] in n.text), None)
            if got is None or got.strip() == text:
                break
            self.sh("input keyevent KEYCODE_MOVE_END")
            self.sh("input keyevent " + " ".join(["KEYCODE_DEL"] * (len(got) + 2)))
        top = self.keyboard()
        hidden = []
        if top == -1:
            self.back()  # up, but where Android did not say: no finding either way
        elif top:
            s = self.screen()
            for w in node_words[1:]:
                n = s.find(w, exact=False)
                if n and n.box[3] > top:
                    hidden.append(f"{w!r} at {n.box}")
            n = s.find(text, exact=False)
            if n and n.box[3] > top:
                hidden.append(f"the field at {n.box}")
            self.back()
        return field, top, hidden

    # Pictures

    def shot(self, file: pathlib.Path) -> pathlib.Path:
        """A picture of the screen that is on: a foldable has two, and only one is powered."""
        file = pathlib.Path(file)
        file.parent.mkdir(parents=True, exist_ok=True)
        disp = self.active_display()
        for _ in range(3):
            data = self.adb("exec-out", "screencap", *(["-d", disp] if disp else []), "-p", binary=True, timeout=60)
            if data[:8] == b"\x89PNG\r\n\x1a\n":
                file.write_bytes(data)
                return file
            time.sleep(1)
        raise Failed(f"screencap gave no picture for {file.name}")

    def active_display(self):
        out = self.sh("dumpsys display", check=False)
        m = re.search(r"DisplayViewport\{[^}]*isActive=true[^}]*uniqueId='local:(\d+)'", out)
        return m.group(1) if m else None

    # How the phone is held

    def emu(self, *args):
        said = self.adb("emu", *args, timeout=30, check=False)
        if "KO" in said:
            raise Failed(f"the emulator console refused {' '.join(args)}: {said.strip()}")
        return said

    def posture(self):
        out = self.sh("cmd device_state state", check=False)
        m = re.search(r"name='([A-Z_]+)'", out)
        return m.group(1) if m else out.strip()

    def hold(self, how):
        """`fold` (the outer screen), `open` (the inner one), `half` (bent like a laptop) or
        `side` (the open phone turned on its side), and `fold-side` for the slab sideways."""
        before = self.sh("wm size")
        was = self.top() == PKG
        self.sh("wm user-rotation lock 0", check=False)
        if how in ("fold", "fold-side"):
            self.emu("fold")
        else:
            self.emu("unfold")
        if how in ("side", "fold-side"):
            self.sh("wm user-rotation lock 1", check=False)
        end = time.monotonic() + 15
        while time.monotonic() < end and how in ("fold", "open") and self.sh("wm size") == before:
            time.sleep(0.5)
        self.sh("input keyevent KEYCODE_WAKEUP", check=False)
        self.sh("wm dismiss-keyguard", check=False)
        if how not in ("fold", "fold-side"):
            # The angle once the inner screen is on and the app in front, so the hinge sensor
            # the app listens to while it shows gets the change; an app mid-restart misses it
            time.sleep(1.5)
            angle = 90 if how == "half" else 180
            for a in (angle + 10 if angle < 180 else 170, angle):
                self.emu("sensor", "set", "hinge-angle0", str(a))
                time.sleep(0.3)
        time.sleep(1.5)
        if how in ("side", "fold-side"):
            # The fold can undo a turn asked for while the screens switch: ask until it holds
            end = time.monotonic() + 20
            while True:
                w, h = self.size()
                if w > h:
                    break
                if time.monotonic() > end:
                    raise Failed(f"held {how}, the screen stayed upright at {w}x{h}")
                # Asked both ways: the window manager's lock, and the setting it keeps
                self.sh("settings put system accelerometer_rotation 0", check=False)
                self.sh("settings put system user_rotation 1", check=False)
                self.sh("wm user-rotation lock 1", check=False)
                time.sleep(1.5)
        top = self.top()
        if was and top != PKG:
            raise Failed(f"held {how}, the app is no longer in front: {top or 'nothing'} is")
        return self.posture()

    def hinge_seen(self, save=None) -> str:
        """What the hinge sensor last said and whether the app listens to it, from the
        sensor service: to tell an app that ignores a bend from one never told of it."""
        out = self.sh("dumpsys sensorservice", check=False)
        if save:
            pathlib.Path(save).write_text(out, encoding="utf-8")
        lines = out.splitlines()
        said = []
        for i, line in enumerate(lines):
            if re.search(r"hinge", line, re.I) and re.search(r"last \d+ events", line, re.I):
                said = [x.strip() for x in lines[i + 1:i + 12] if re.match(r"\s+\d+ \(ts=", x)]
                break
        # The app's listener shows by its uid; its class name is shrunk in a release build
        m = re.search(r"uid:(\d+)", self.sh(f"cmd package list packages -U {PKG}", check=False))
        uid = m.group(1) if m else None
        listening = False
        for i, line in enumerate(lines):
            if line.startswith("Connection Number") and uid:
                block = lines[i + 1:i + 4]
                if any(f"uid {uid}" in x for x in block) and any("hinge" in x.lower() for x in block):
                    listening = True
        return f"hinge sensor last said {[x.split(')')[-1].strip(' ,') for x in said[-3:]] or 'nothing'}; the app {'holds' if listening else 'holds no'} sensor connection"

    def hinge(self):
        """The hinge's box on the inner screen, from the AVD's own config, or None."""
        cfg = pathlib.Path(os.environ.get("ANDROID_AVD_HOME", pathlib.Path.home() / ".android/avd")) / f"{AVD}.avd/config.ini"
        if not cfg.exists():
            return None
        m = re.search(r"^hw\.sensor\.hinge\.areas\s*=\s*(\d+)-(\d+)-(\d+)-(\d+)", cfg.read_text(), re.M)
        if not m:
            return None
        x, y, w, h = map(int, m.groups())
        return (x, y, x + w, y + h)

    # Network

    def offline(self, on: bool):
        self.sh(f"cmd connectivity airplane-mode {'enable' if on else 'disable'}")
        time.sleep(2)

    # Files inside the app, as root

    def files(self, path="") -> list:
        out = self.sh(f"ls -1 {FILES}/{path}", check=False)
        return [x for x in out.split() if x and "No such file" not in out]

    def pull_files(self, into: pathlib.Path, sub="") -> pathlib.Path:
        """Copies the app's own folder out (the databases with their WAL), as root."""
        into = pathlib.Path(into)
        shutil.rmtree(into, ignore_errors=True)
        into.mkdir(parents=True)
        self.sh(f"rm -rf /data/local/tmp/bed-pull && cp -a {FILES}/{sub} /data/local/tmp/bed-pull && chmod -R a+rwX /data/local/tmp/bed-pull")
        self.adb("pull", "/data/local/tmp/bed-pull/.", str(into), timeout=300)
        self.sh("rm -rf /data/local/tmp/bed-pull")
        return into

    def push_files(self, local: pathlib.Path, remote_sub: str):
        """Puts a local file or folder into the app's own folder, owned by the app."""
        uid = self.sh(f"stat -c %u /data/data/{PKG}").strip()
        self.sh("rm -rf /data/local/tmp/bed-push && mkdir -p /data/local/tmp/bed-push")
        self.adb("push", str(local), "/data/local/tmp/bed-push/", timeout=600)
        name = pathlib.Path(local).name
        dest = f"{FILES}/{remote_sub}"
        self.sh(f"mkdir -p {dest} && cp -r /data/local/tmp/bed-push/{_shell_quote(name)} {dest}/ "
                f"&& chown -R {uid}:{uid} {FILES} && restorecon -R {FILES} ; rm -rf /data/local/tmp/bed-push")

    # Trouble

    def mark(self):
        self.mark_at = self.logcat_file.stat().st_size if self.logcat_file.exists() else 0

    def log_since(self, at=None) -> str:
        if not self.logcat_file.exists():
            return ""
        with open(self.logcat_file, "rb") as f:
            f.seek(self.mark_at if at is None else at)
            return f.read().decode("utf-8", "replace")

    def trouble(self, at=None) -> list:
        """Crashes, native crashes and ANRs of the app since the mark."""
        lines = self.log_since(at).splitlines()
        found = []
        for i, line in enumerate(lines):
            if "FATAL EXCEPTION" in line and any(f"Process: {PKG}" in x for x in lines[i + 1:i + 3]):
                found.append("\n".join(lines[i:i + 8]))
            elif "ANR in " + PKG in line or ("Application is not responding" in line and PKG in line):
                found.append("\n".join(lines[i:i + 6]))
            elif "Fatal signal" in line and f"({PKG})" in line:
                found.append("\n".join(lines[i:i + 3]))
            elif ">>> " + PKG in line and "<<<" in line:
                found.append("\n".join(lines[max(0, i - 2):i + 6]))
        return found

    def save_log(self, file: pathlib.Path, most=8 << 20):
        """The log since the mark, its last 8 MB at most."""
        text = self.log_since()
        if len(text) > most:
            text = "(earlier lines cut)\n" + text[-most:]
        pathlib.Path(file).write_text(text, encoding="utf-8")


# The emulator's own apps log millions of lines a run: silenced at the source
QUIET = ["AiAiEcho:S", "DSRotLockSettingsMngr:S", "SsBaseTemplateCard:S", "PageIndicator:S"]


def _shell_quote(s: str) -> str:
    return "'" + s.replace("'", "'\\''") + "'"


def apk(files: pathlib.Path, pattern="*.apk") -> pathlib.Path:
    found = sorted(pathlib.Path(files).glob(pattern))
    if not found:
        raise Blocked(f"no {pattern} among the release's files")
    return found[-1]


def abis(apk_file: pathlib.Path) -> list:
    import zipfile
    with zipfile.ZipFile(apk_file) as z:
        return sorted({n.split("/")[1] for n in z.namelist() if n.startswith("lib/") and n.count("/") >= 2})


def png_size(file: pathlib.Path):
    data = pathlib.Path(file).read_bytes()[:24]
    return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")


def read_json(text):
    try:
        return json.loads(text)
    except ValueError:
        return None


def picture(png: pathlib.Path) -> dict:
    """How bright and how colourful a picture is on average (0 to 255), by ffmpeg."""
    out = subprocess.run(
        ["ffprobe", "-v", "error", "-f", "lavfi", f"movie={png},signalstats", "-show_entries",
         "frame_tags=lavfi.signalstats.YAVG,lavfi.signalstats.SATAVG", "-of", "json"],
        capture_output=True, text=True, timeout=60,
    ).stdout
    tags = (read_json(out) or {}).get("frames", [{}])[0].get("tags", {})
    return {"bright": float(tags.get("lavfi.signalstats.YAVG", 0)), "colour": float(tags.get("lavfi.signalstats.SATAVG", 0))}


def alike(a: pathlib.Path, b: pathlib.Path) -> float:
    """PSNR of two pictures of the same size: inf when they are the same."""
    done = subprocess.run(["ffmpeg", "-nostdin", "-i", str(a), "-i", str(b), "-lavfi", "psnr", "-f", "null", "-"],
                          capture_output=True, text=True, timeout=60)
    m = re.search(r"average:(\S+)", done.stderr)
    return float(m.group(1)) if m else 0.0
