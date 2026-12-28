"""Downloads on the built-in client: set up by itself, a search on loopback, a download whose
hash is compared, and what lands in the library. Nothing leaves the runner but the fetch of
the client itself on Linux, which is what Anibeam does for everyone."""

import json

from kit import check, expect
from kit.dlbench import PAGE, Bench, files_under, keep, kept
from kit.qbt import Api
from kit.torrents import sha256


@check("downloads.engine", parts=["downloads.engine"], timeout=1200)
def engine(bed):
    """A fresh install sets up its own torrent client and downloads a release whole"""
    with Bench(bed) as b:
        r = b.release("[Lumen] Mushishi - 01 [1080p]")
        ran = bed.drive(
            b.setup()
            + [b.status(), {"shot": "engine-01-ready"}]
            + b.search("Mushishi 01")
            + [keep("found", f"{PAGE}.items.length"), {"shot": "engine-02-found"},
               {"click": "downloads-download"},
               b.torrents_where("return ts.some(function(t) { return t.progress >= 1 })", 240),
               {"wait": 1500}, {"shot": "engine-03-done"},
               keep("listed", f"{PAGE}.torrents.map(function(t) {{ return [t.name, t.state, t.progress, t.save_path] }})")],
            root=b.root, name="engine", timeout=900,
        )
        v = kept(ran)
        s = v["status"]
        bed.note(f"client {s['torrent']['version']} at {s['settings']['torrent_url']}, mode {s['settings']['torrent_mode']}")
        expect(s["settings"]["torrent_mode"] == "Managed", f"the client is {s['settings']['torrent_mode']}, not Anibeam's own")
        expect(v["found"] == 1, f"the search found {v['found']} releases, one was published")
        bed.note(f"the page lists {v['listed']}")
        api = Api(s["settings"]["torrent_url"])
        held = api.torrent(r.torrent.hash)
        expect(held is not None, "the client does not hold the torrent Anibeam was asked to download")
        bed.note(f"the client holds it {held['state']}, saved in {held['save_path']}")
        got = files_under(b.library)
        bed.note(f"in the library folder: {sorted(got)}")
        want = sha256(r.torrent.path)
        expect([p for p, h in got.items() if h == want],
               f"no file in the library folder has the published clip's sha256 {want[:12]}: {got}")
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
