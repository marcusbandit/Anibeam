"""What every downloads check stands on: a library folder, a swarm and a search on loopback,
releases of clips made here, and Anibeam's own qBittorrent kept to this runner."""

import json
import pathlib
import re

from . import media, qbt
from .feeds import Feeds, Release
from .steps import call, jobs_done, until
from .torrents import Swarm, sha256

PAGE = "frame.item.pageItem"


def js(v) -> str:
    return json.dumps(v)


class Bench:
    def __init__(self, bed, *, tls=None, library=True):
        self.bed = bed
        self.root = bed.root()
        self.seed = bed.work / "seed"
        self.seed.mkdir(parents=True, exist_ok=True)
        self.library = bed.work / "library"
        if library:
            self.library.mkdir(parents=True, exist_ok=True)
        self.swarm = Swarm()
        self.feeds = Feeds(tls=tls)
        self.made = 0
        qbt.stop_own()
        qbt.quiet_own(self.root)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def close(self):
        qbt.stop_own()
        self.swarm.close()
        self.feeds.close()

    def file(self, name: str, *, folder: pathlib.Path | None = None, seconds=12) -> pathlib.Path:
        """A clip of its own: every one differs, so a mixed up file shows in its hash."""
        self.made += 1
        target = (folder or self.seed) / name
        return media.clip(target, cache=self.bed.clips, seconds=seconds, tone=200 + 7 * self.made)

    def release(self, title: str, *, files=None, add=True, magnet=False, **more) -> Release:
        """A release named `title`: one clip `<title>.mkv`, or a folder of `files`, seeded."""
        if files:
            folder = self.seed / title
            folder.mkdir(parents=True, exist_ok=True)
            for f in files:
                self.file(f, folder=folder)
            torrent = self.swarm.add(folder)
        else:
            torrent = self.swarm.add(self.file(f"{title}.mkv"))
        r = Release(title, torrent, magnet=magnet, **more)
        if add:
            self.feeds.add(r)
        return r

    # Drive steps

    def setup(self, *, source=True, library=True, connect=True, timeout=300) -> list:
        steps = []
        if library:
            steps += [call("AddSource", {"path": str(self.library)}, "lib"),
                      {"eval": "vars.lib.error ? JSON.stringify(vars.lib.error) : 'ok'", "expect": "ok"}, jobs_done()]
        if source:
            steps += [call("AddCustomEndpoint", {"name": "Bed RSS", "url": self.feeds.rss_url, "credentials": []}, "src"),
                      {"eval": "vars.src.error ? JSON.stringify(vars.src.error) : 'ok'", "expect": "ok"}]
        if connect:
            steps += self.connect(timeout)
        return steps

    @staticmethod
    def connect(timeout=300) -> list:
        """The Downloads page open with its client answering."""
        return [{"page": "downloads"},
                until(f"{PAGE}.torrentOn === true || ({PAGE}.clientFailed === true && !{PAGE}.connecting)", timeout),
                {"eval": f"{PAGE}.torrentOn ? 'on' : JSON.stringify({PAGE}.status && {PAGE}.status.torrent)", "expect": "on"}]

    @staticmethod
    def search(query: str, timeout=90) -> list:
        """Types the words into the Downloads field and presses Return, as a person does."""
        return [{"eval": f"{PAGE}.clearSearch ? {PAGE}.clearSearch() : 0; 1"},
                {"click": "downloads-search"}, {"key": "Ctrl+A"}, {"type": query}, {"key": "Return"},
                until(f"{PAGE}.searching === false && ({PAGE}.state !== null || {PAGE}.searchError !== '')", timeout),
                {"eval": f"{PAGE}.searchError", "expect": ""}]

    @staticmethod
    def torrents_where(test_js: str, timeout=240) -> dict:
        """Waits until the page's own list of torrents passes `test_js`, a function body over `ts`."""
        return until(f"(function(ts){{ {test_js} }})({PAGE}.torrents || [])", timeout)

    @staticmethod
    def status(name="status") -> dict:
        return keep(name, "Door.call('GetDownloads', {}).reply.status")


def keep(name: str, expr: str) -> dict:
    """An eval whose value `kept` finds again by name."""
    return {"eval": f"{js(name + '=')} + JSON.stringify({expr})"}


def kept(ran) -> dict:
    """The values of a drive's `keep` steps, by name; a later one of a name wins."""
    out = {}
    for v in ran.values:
        if isinstance(v, str):
            m = re.match(r"^([\w.-]+)=(.*)$", v, re.S)
            if m:
                try:
                    out[m.group(1)] = json.loads(m.group(2))
                except ValueError:
                    out[m.group(1)] = m.group(2)
    return out


def files_under(folder: pathlib.Path) -> dict:
    """Every finished file under `folder`, by its path inside it, with its sha256."""
    return {p.relative_to(folder).as_posix(): sha256(p) for p in sorted(folder.rglob("*"))
            if p.is_file() and not re.search(r"\.(!qB|parts)$", p.name)}
