"""What stops downloads, and what the Downloads page then says: no client answering, a disk
that fills up, and a drive that goes away while a download writes to it."""

import os
import pathlib
import shutil
import subprocess
import time

from kit import Blocked, Failed, check, expect
from kit.dlbench import drive, PAGE, Bench, keep, kept, tag_js
from kit.qbt import free_port
from kit.steps import until

NEEDS = ("(function(){ var n = (driver.item || control.running).findItem('downloads-needs'); if (!n) return [];"
         " var out = []; var stack = [n]; while (stack.length) { var it = stack.pop(); if (it.visible === false) continue;"
         " if (it.text !== undefined && String(it.text).trim() !== '' && it.objectName !== 'downloads-needs') out.push(String(it.text));"
         " for (var k = it.children.length - 1; k >= 0; k--) stack.push(it.children[k]) } return out })()")


def page_words():
    """Every visible line of the page, for what it says about the trouble."""
    return keep("words", "(driver.item || control.running).findWords('').map(function(h) { return (driver.item || control.running).wordsOf(h.item) }).filter(function(w) { return w.length > 2 })")


@check("downloads.trouble.client", parts=["downloads.trouble"], timeout=900)
def no_client(bed):
    """With no torrent client answering, Downloads says so and offers to connect again"""
    with Bench(bed) as b:
        b.release("[Lumen] Mushishi - 01 [1080p]")
        dead = f"http://127.0.0.1:{free_port()}"
        ran = drive(bed, 
            b.setup(connect=False)
            + [{"page": "settings", "props": {"tab": "downloads"}}, until("(driver.item || control.running).findItem('downloads-client-mode') !== null", 20),
               {"click": "downloads-client-Existing"}, {"wait": 500},
               {"click": "downloads-client-url"}, {"key": "Ctrl+A"}, {"type": dead},
               {"click": "downloads-save"}, {"wait": 1500},
               {"page": "downloads"},
               until(f"{PAGE}.connecting === false && ({PAGE}.clientDown === true || {PAGE}.torrentOn === true)", 60),
               {"wait": 1000}, keep("down", f"{PAGE}.clientDown"), keep("needs", NEEDS),
               {"shot": "trouble-client-01-page"}]
            + Bench.search("Mushishi")
            + [{"click": "downloads-download"},
               until(f"{PAGE}.acting === false", 30), {"wait": 1500},
               keep("action_error", f"{PAGE}.actionError + ' ' + {PAGE}.actionErrorDetail"),
               {"shot": "trouble-client-02-download"}],
            root=b.root, name="client", timeout=600,
        )
        v = kept(ran)
        bed.note(f"the page says {v['needs']}; a download then says {v['action_error']!r}")
        expect(v["down"] is True, "Downloads does not see that its client is not answering")
        expect([t for t in v["needs"] if "qBittorrent" in t], f"the page does not name the client that is off: {v['needs']}")
        expect(v["action_error"].strip() != "", "a download with no client said nothing")


class LoopDisk:
    """A small ext4 file system mounted for the runner's user, on a device-mapper device over a
    loop file, so `pull` can make every read and write of it fail as an unplugged drive does."""

    def __init__(self, folder: pathlib.Path, mib: int):
        for tool in ("mkfs.ext4", "losetup", "dmsetup"):
            if not shutil.which(tool):
                raise Blocked(f"no {tool} on this runner")
        self.image, self.mount = folder / "disk.img", folder / "disk"
        self.name = f"bed{os.getpid()}x{int(time.time() * 1000) % 10**8}"
        self.mount.mkdir(parents=True, exist_ok=True)
        user = subprocess.run(["id", "-un"], capture_output=True, text=True).stdout.strip()
        self.sh(f"truncate -s {mib}M {self.image}")
        self.loop = self.sh(f"sudo losetup -f --show {self.image}")
        self.sectors = self.sh(f"sudo blockdev --getsz {self.loop}")
        self.sh(f"sudo dmsetup create {self.name} --table '0 {self.sectors} linear {self.loop} 0'")
        self.sh(f"sudo mkfs.ext4 -q -F /dev/mapper/{self.name}")
        self.sh(f"sudo mount /dev/mapper/{self.name} {self.mount}")
        self.sh(f"sudo chown {user} {self.mount}")

    @staticmethod
    def sh(cmd: str) -> str:
        done = subprocess.run(cmd, shell=True, capture_output=True, text=True)
        if done.returncode:
            raise Blocked(f"{cmd}: {done.stderr[-300:]}")
        return done.stdout.strip()

    def fill(self, leave: int):
        """Takes all but `leave` bytes."""
        free = shutil.disk_usage(self.mount).free
        with open(self.mount / "filler.bin", "wb") as f:
            chunk = b"\0" * (1 << 20)
            left = free - leave
            while left > 0:
                f.write(chunk[:min(len(chunk), left)])
                left -= len(chunk)
        subprocess.run(["sync"])

    def pull(self):
        """From now on every read and write of the drive fails."""
        self.said = []
        for cmd in (f"sudo dmsetup suspend --noflush {self.name}",
                    f"sudo dmsetup reload {self.name} --table '0 {self.sectors} error'",
                    f"sudo dmsetup resume {self.name}", "sync",
                    f"sudo dmsetup table {self.name}", f"touch {self.mount}/after-pull",
                    f"findmnt -no OPTIONS {self.mount}"):
            done = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=60)
            self.said.append(f"{cmd.split()[1] if cmd.startswith('sudo') else cmd.split()[0]}: {done.returncode} {(done.stdout + done.stderr).strip()[:120]}")
        self.pulled = time.monotonic()

    def close(self):
        for cmd in (f"sudo umount {self.mount} || sudo umount -l {self.mount}",
                    f"sudo dmsetup remove --retry --force {self.name}", f"sudo losetup -d {self.loop}"):
            subprocess.run(cmd, shell=True, capture_output=True)


VIEW = ("(function(){ var n = (driver.item || control.running).findItem('downloads-needs'); if (!n) return null;"
        " var stack = [n]; while (stack.length) { var it = stack.pop(); if (it.visible === false) continue;"
        " if (it !== n && it.clicked !== undefined && it.msg !== undefined) return it;"
        " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()")


def after_view(name) -> list:
    """What the page says, then the View a person presses to see more, and what it says then."""
    return [keep("needs", NEEDS), {"shot": f"{name}-01-page"},
            # View when the page offers one; a page that offers nothing has nothing to press
            {"eval": f"(function(){{ var b = {VIEW}; if (!b) return 'no View'; b.clicked(); return 'viewed' }})()", "as": "viewed"},
            keep("viewed", "vars.viewed"), {"wait": 1500}, {"shot": f"{name}-02-view"}, page_words()]


def reason_shown(v, words, what):
    seen = v["needs"] + [w for w in v.get("words", []) if isinstance(w, str)]
    said = " ".join(seen).lower()
    expect(any(w in said for w in words), f"neither the page nor its View says {what}: the page says {v['needs']}")


def library_on(b, disk) -> pathlib.Path:
    b.library = disk.mount / "Anime"
    b.library.mkdir(parents=True, exist_ok=True)
    return b.library


@check("downloads.trouble.disk", on="linux", parts=["downloads.trouble"], timeout=900)
def full_disk(bed):
    """A download that fills the disk stops, and Downloads says the disk is full"""
    with Bench(bed) as b:
        disk = LoopDisk(bed.work, 40)
        try:
            library_on(b, disk)
            r = b.release("[Lumen] Mushishi - 01 [1080p]")
            disk.fill(leave=r.torrent.size // 3)
            ran = drive(bed, 
                b.setup() + Bench.search("Mushishi")
                + [{"click": "downloads-download"},
                   b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{r.torrent.hash}' && (t.state === 'error' || t.state === 'missingFiles' || t.progress >= 1) }})", 180),
                   {"eval": f"{PAGE}.clearSearch(); true"}, {"wait": 4000},
                   keep("state", f"({PAGE}.torrents.filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0] || {{}}).state")]
                + after_view("trouble-disk"),
                root=b.root, name="disk", timeout=600,
            )
            v = kept(ran)
            bed.note(f"the torrent is {v['state']}; the page says {v['needs']}")
            expect(v["state"] in ("error", "missingFiles"), f"a download onto a full disk is {v['state']}")
            expect(v["needs"], "the page shows nothing about a download that stopped on a full disk")
            reason_shown(v, ("space", "full"), "that the disk is full")
        finally:
            disk.close()


@check("downloads.trouble.drive", on="linux", parts=["downloads.trouble"], timeout=900)
def drive_gone(bed):
    """A drive pulled out while a download writes to it: Downloads says its files are gone"""
    with Bench(bed) as b:
        disk = LoopDisk(bed.work, 60)
        try:
            library_on(b, disk)
            r = b.release("[Lumen] Mushishi - 01 [1080p]")
            b.swarm.rate(r.torrent, 30_000)
            hold = f"{PAGE}.torrents.filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0]"
            b.later(lambda: (b.client() is not None and (b.client().torrent(r.torrent.hash) or {}).get("progress", 0) > 0.1),
                    disk.pull)
            ran = drive(bed, 
                b.setup() + Bench.search("Mushishi")
                + [{"click": "downloads-download"},
                   b.torrents_where(f"var t = ts.filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0]; return t && t.progress > 0.1", 120),
                   b.torrents_where(f"var t = ts.filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0]; return t && (t.state === 'error' || t.state === 'missingFiles' || t.progress >= 1)", 240),
                   {"eval": f"{PAGE}.clearSearch(); true"}, {"wait": 4000},
                   keep("state", f"({hold} || {{}}).state")]
                + after_view("trouble-drive"),
                root=b.root, name="drive", timeout=600, check=False,
            )
            bed.note(f"the pull: {getattr(disk, 'said', 'never ran')}")
            if not ran.ok:
                raise Failed(f"drive: {ran.failure}")
            v = kept(ran)
            bed.note(f"the torrent is {v['state']}; the page says {v['needs']}")
            expect(v["state"] in ("error", "missingFiles"),
                   f"a download whose drive went read-only and failing went on to {v['state']}, as if its file were whole")
            expect(v["needs"], "the page shows nothing about a download whose drive went away")
            reason_shown(v, ("missing", "drive", "disk", "gone", "not found"), "that the drive or its files are gone")
        finally:
            disk.close()
