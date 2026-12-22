#!/usr/bin/env python3
"""Shoot every screen the film uses from the real app, over the demo library.

usage: capture.py [scene...]      no scene means all of them; pictures land in build/cap/

Each scene opens its own copy of the seeded root, so they run side by side and none of them sees
another's changes. Positions of the things the film points at go to build/cap/<scene>.where.json.
"""
import json, os, pathlib, re, shutil, sqlite3, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

here = pathlib.Path(__file__).resolve().parent
build, cap, root = here / "build", here / "build/cap", here / "build/root"
W, H = 1440, 810            # the window, in the app's own pixels; shots are twice that

WALK = """(function(){
  function find(item, test){ if(!item) return null; if(test(item)) return item;
    for(var i=0;i<item.children.length;i++){ var r=find(item.children[i],test); if(r) return r } return null }
  %s })()"""


def js(body):
    return {"eval": WALK % " ".join(body.split())}


def where(names):
    """Log the window rectangle of each named item."""
    return {"eval": "'WHERE ' + JSON.stringify(%s.reduce(function(o,n){ var i=driver.item.findItem(n);"
                    " if(i&&i.visible){ var p=i.mapToItem(null,0,0); o[n]=[p.x,p.y,i.width,i.height] } return o }, {}))"
                    % json.dumps(names)}


def clone(name):
    """A root of its own over the same files on disk."""
    dest = build / "roots" / name
    shutil.rmtree(dest, ignore_errors=True)
    shutil.copytree(root, dest, ignore=shutil.ignore_patterns("Anime", "runtime", "qmlcache"))
    return dest


def run(name, steps, at=None, w=W, h=H, scale=2, args=(), env=None):
    at = at or clone(name)
    script = build / f"{name}.json"
    script.write_text(json.dumps(steps))
    out = subprocess.run([here / "app.sh", at, script, cap, *args], text=True, capture_output=True,
                         env={**os.environ, "W": str(w), "H": str(h), "SCALE": str(scale), **(env or {})})
    spots = {}
    for found in re.findall(r"WHERE (\{.*?\})", (cap / f"{name}.log").read_text()):
        spots.update(json.loads(found.replace('\\"', '"')))
    if spots:
        (cap / f"{name}.where.json").write_text(json.dumps(spots))
    print(f"{name}: {'ok' if out.returncode == 0 else 'FAILED ' + out.stdout[-900:]}", flush=True)
    return out.returncode == 0


def page(name, shot, settle=900, **props):
    return {"page": name, "props": props, "shot": shot, "settle": settle}


def film_file():
    """The library's id for the Sintel episode the player opens."""
    return sqlite3.connect(root / "data/anibeam.db").execute(
        "SELECT id FROM files WHERE series_id = 1 AND number = 4").fetchone()[0]


TILES = [f"tile-{i}" for i in range(1, 45)]


def library():
    ok = run("library", [page("library", "library"), where(TILES + ["library-search", "rail-home", "rail-library"]),
                         {"wheel": [700, 500, -240]}, {"wait": 700}, {"shot": "library-scrolled"}])
    # One very tall window holds the whole wall, which the film then scrolls at its own frame rate
    return ok and run("library-tall", [page("library", "library-tall", 2500), where(TILES)], h=3000)


def home():
    return run("home", [page("home", "home", 1500),
                        where(["home-resume", "home-hero-title", "rail-home", "rail-library", "home-continue"])])


def series():
    """The show with 3, 4, 5, 6 and 7 of its episodes watched."""
    ok = True
    for n in range(3, 8):
        at = clone(f"series-{n}")
        db = sqlite3.connect(at / "data/anibeam.db")
        db.execute("UPDATE tracker_entries SET progress = ?, status = ? WHERE media_id = 990000001",
                   (n, "completed" if n == 7 else "watching"))
        db.executemany("INSERT OR REPLACE INTO completed (series_id, episode_key, at) VALUES (1, ?, strftime('%s'))",
                       [(str(e),) for e in range(1, n + 1)])
        db.commit()
        db.close()
        steps = [page("series", f"series-{n}", id=1), where(["series-progress-box", "series-progress", "series-continue", "episode-row-0"])]
        ok = run(f"series-{n}", steps, at) and ok
        ok = run(f"series-tall-{n}", [page("series", f"series-tall-{n}", 1500, id=1), where([f"episode-row-{i}" for i in range(7)])],
                 at, h=1760) and ok
    return ok


# The player over a flat ground: once black, once white. Its glass is plain translucent colour, so
# the two together give the controls with exact transparency, and the film lays the footage under.
PLAY = "frame.item.pageItem"


def player():
    def shots(tag):
        steps = []
        for sec in range(317, 334):
            steps += [{"eval": f"{PLAY}.seekTo({sec}); true"}, {"until": f"Math.abs({PLAY}.timePos - {sec}) < 0.6", "timeout": 8000},
                      {"eval": f"{PLAY}.timePos = {sec}; {PLAY}.paused = false; {PLAY}.showChrome(); true"}, {"wait": 350},
                      {"shot": f"player-{tag}-{sec}"}]
        return steps + [{"click": "player-subs"}, {"until": f"{PLAY}.openMenus > 0"}, {"hover": [720, 400]}, {"wait": 500},
                        {"shot": f"player-{tag}-subs"}, {"click": "Spanish"}, {"until": f"{PLAY}.openMenus === 0"},
                        {"click": "player-subs"}, {"until": f"{PLAY}.openMenus > 0"}, {"hover": [720, 400]}, {"wait": 500},
                        {"shot": f"player-{tag}-pick"}, {"click": "English"}, {"until": f"{PLAY}.openMenus === 0"}]
    file = film_file()
    steps = [{"eval": f"frame.item.go('player', {{ file: {file} }}); true"},
             {"until": f"driver.item.pageReady('player') && {PLAY}.loaded === true && {PLAY}.duration > 100", "timeout": 25000},
             {"wait": 1200}, {"eval": f"{PLAY}.showChrome(); true"}, {"shot": "player-real"},
             {"wait": 7000},     # until "Resumed at" has gone, which would leave a ghost in the matte
             {"eval": f"{PLAY}.showChrome(); true"}, {"wait": 400}, {"click": "player-play"}, {"until": f"{PLAY}.paused === true"},
             where(["player-play", "player-controls", "player-header", "player-subs", "player-room", "player-fullscreen"])]
    for tag in ("black", "white"):
        steps += [js(f"""var v=find(frame.item.pageItem, function(i){{ return typeof i.command === 'function' }});
          var old=find(v, function(i){{ return i.objectName === 'promo-ground' }}); if(old) old.color='{tag}';
          else Qt.createQmlObject("import QtQuick; Rectangle {{ objectName: 'promo-ground'; anchors.fill: parent; color: '{tag}' }}", v); return 'ground'""")]
        steps += [{"hover": [720, 400]}, {"wait": 5000}] + shots(tag)     # any toast has gone by then
    return run("player", steps)


def together():
    """Three copies of the app in one watch together room, over a relay on this machine."""
    roots = {who: clone(f"room-{who.lower()}") for who in ("Alex", "Sam", "Kai")}
    out = subprocess.run([here / "room.sh", *(roots[w] for w in ("Alex", "Sam", "Kai")), cap, str(film_file())],
                         text=True, capture_output=True, env={**os.environ, "W": str(W), "H": str(H)})
    print("together:", "ok" if out.returncode == 0 else "FAILED " + (out.stdout + out.stderr)[-1500:], flush=True)
    return out.returncode == 0


def themes():
    stems = sorted(p.stem for p in (here.parent / "apps/desktop/themes").glob("*.yaml"))
    steps = [page("library", "theme-first"), {"eval": "Theme.pickSource('theme'); true"}]
    for t in stems:
        light = 'variant: "light"' in (here.parent / f"apps/desktop/themes/{t}.yaml").read_text()
        mode = "light" if light else "dark"
        steps += [{"eval": f"Theme.pickTheme('{mode}', '{t}'); Theme.pickMode('{mode}'); true"}, {"wait": 700}, {"shot": f"theme-{t}"}]
    return run("themes", steps)


SCENES = dict(library=library, home=home, series=series, player=player, together=together, themes=themes)

if __name__ == "__main__":
    cap.mkdir(parents=True, exist_ok=True)
    names = sys.argv[1:] or list(SCENES)
    with ThreadPoolExecutor(3) as pool:
        sys.exit(0 if all(list(pool.map(lambda n: SCENES[n](), names))) else 1)
