"""What stops downloads, and what the Downloads page then says: no client answering, a disk
that fills up, and a drive that goes away while a download writes to it."""

import pathlib
import shutil
import subprocess

from kit import Blocked, check, expect
from kit.dlbench import PAGE, Bench, keep, kept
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
        ran = bed.drive(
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
    """A small ext4 file system on a loop device, mounted for the runner's user."""

    def __init__(self, folder: pathlib.Path, mib: int):
        if not shutil.which("mkfs.ext4"):
            raise Blocked("no mkfs.ext4 on this runner")
        self.image, self.mount = folder / "disk.img", folder / "disk"
        self.mount.mkdir(parents=True, exist_ok=True)
        user = subprocess.run(["id", "-un"], capture_output=True, text=True).stdout.strip()
        for cmd in (f"truncate -s {mib}M {self.image}", f"mkfs.ext4 -q -F {self.image}",
                    f"sudo mount -o loop {self.image} {self.mount}", f"sudo chown {user} {self.mount}"):
            done = subprocess.run(cmd, shell=True, capture_output=True, text=True)
            if done.returncode:
                raise Blocked(f"{cmd}: {done.stderr[-300:]}")

    def fill(self, leave: int):
        """Takes all but `leave` bytes."""
        free = shutil.disk_usage(self.mount).free
        with open(self.mount / "filler.bin", "wb") as f:
            f.truncate(0)
            chunk = b"\0" * (1 << 20)
            left = free - leave
            while left > 0:
                f.write(chunk[:min(len(chunk), left)])
                left -= len(chunk)
        subprocess.run(["sync"])

    def pull(self):
        subprocess.run(f"sudo umount -l {self.mount}", shell=True)

    def close(self):
        subprocess.run(f"sudo umount -l {self.mount}", shell=True, capture_output=True)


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
            ran = bed.drive(
                b.setup() + Bench.search("Mushishi")
                + [{"click": "downloads-download"},
                   b.torrents_where(f"return ts.some(function(t) {{ return t.hash === '{r.torrent.hash}' && (t.state === 'error' || t.state === 'missingFiles' || t.progress >= 1) }})", 180),
                   {"eval": f"{PAGE}.clearSearch(); true"}, {"wait": 4000},
                   keep("state", f"({PAGE}.torrents.filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0] || {{}}).state"),
                   keep("needs", NEEDS), {"shot": "trouble-disk-01-page"}, page_words()],
                root=b.root, name="disk", timeout=600,
            )
            v = kept(ran)
            bed.note(f"the torrent is {v['state']}; the page says {v['needs']}")
            expect(v["state"] in ("error", "missingFiles"), f"a download onto a full disk is {v['state']}")
            expect(v["needs"], "the page shows nothing about a download that stopped on a full disk")
            said = " ".join(v["needs"]).lower()
            expect(any(w in said for w in ("space", "full", "disk")),
                   f"the page says {v['needs']} and not that the disk is full")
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
            ran = bed.drive(
                b.setup() + Bench.search("Mushishi")
                + [{"click": "downloads-download"},
                   b.torrents_where(f"var t = ts.filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0]; return t && t.progress > 0.1", 120),
                   b.torrents_where(f"var t = ts.filter(function(t) {{ return t.hash === '{r.torrent.hash}' }})[0]; return t && (t.state === 'error' || t.state === 'missingFiles')", 180),
                   {"eval": f"{PAGE}.clearSearch(); true"}, {"wait": 4000},
                   keep("state", f"({hold} || {{}}).state"), keep("needs", NEEDS),
                   {"shot": "trouble-drive-01-page"}, page_words()],
                root=b.root, name="drive", timeout=600,
            )
            v = kept(ran)
            bed.note(f"the torrent is {v['state']}; the page says {v['needs']}")
            expect(v["needs"], "the page shows nothing about a download whose drive went away")
            said = " ".join(v["needs"]).lower()
            expect(any(w in said for w in ("missing", "drive", "files", "disk")), f"the page says {v['needs']}")
        finally:
            disk.close()
