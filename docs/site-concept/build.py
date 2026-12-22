#!/usr/bin/env python3
"""Builds the landing page concept into one folder of plain files.

  docs/site-concept/build.py OUT [releases.json]

Not part of the site: site/build.sh never reads this folder. Art, fonts and logo come from
site/ and assets/, so the credits stay in one place. The release list is site/tools/releases.py's.
"""
import html, json, re, shutil, sys
from pathlib import Path

here = Path(__file__).resolve().parent
root = here.parent.parent
site, src, out = root / "site", here / "src", Path(sys.argv[1]).resolve()
if out.exists() and not (out / "concept.css").exists():
    sys.exit(f"{out} exists and isn't an earlier build")
shutil.rmtree(out, ignore_errors=True)
(out / "img").mkdir(parents=True)
shutil.copytree(site / "img/posters", out / "img/posters", ignore=shutil.ignore_patterns("*.json", "*.md"))
shutil.copytree(here / "img", out / "img", dirs_exist_ok=True)
shutil.copy(root / "assets/logo/logo.svg", out / "img/logo.svg")
(out / "fonts").mkdir()
for f in ("Archivo-latin-100-900.woff2", "JetBrainsMono-latin-400.woff2", "OFL-Archivo.txt", "OFL-JetBrainsMono.txt"):
    shutil.copy(site / "fonts" / f, out / "fonts" / f)
for f in ("concept.css", "concept.js"):
    shutil.copy(src / f, out / f)

e = html.escape
copy = {k: e(v) for k, v in json.loads((here / "copy.json").read_text()).items()}
rel = json.loads(Path(sys.argv[2]).read_text()) if len(sys.argv) > 2 else {}
keep = {k: {"version": v["version"], "assets": v["assets"], "sizes": v["sizes"]} for k, v in rel.items() if isinstance(v, dict) and "assets" in v}

line = lambda d: f'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="{d}"/></svg>'
home = (site / "index.html").read_text()
def mark(name):
    end = home.index(f"<b>{name}</b>"); return home[home.rindex("<svg", 0, end):end]
icons = {
    "down": line("M12 4v11M7 10.5l5 5 5-5M5 20h14"), "back": line("M15 5l-7 7 7 7"), "search": line("M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4"),
    "pause": '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z"/></svg>',
    "mute": line("M11 5 6 9H3v6h3l5 4zM16 9.5l5 5M21 9.5l-5 5"), "anilist": mark("AniList"), "mal": mark("MyAnimeList"),
}
dl = (site / "download/index.html").read_text()
glyph = lambda s: re.search(rf'data-os="{s}".*?<span class="dl-glyph">(<svg.*?</svg>)', dl, re.S)[1]
systems = [("linux", "Linux", "x86_64"), ("windows", "Windows", "10, 11"), ("mac", "Mac", "Apple silicon"), ("android", "Android", "8 and up"), ("ios", "iPhone", copy["iphone_note"])]

art = json.loads((site / "img/posters/credits.json").read_text())["artists"]
def person(by):
    return "Anastasia Majzhegisheva" if by.startswith("Anastasia") else by
works = [(slug, re.sub(r"\s*\((?:Pepper&Carrot|Morevna Project|concept art)\)", "", a["work"]), person(a["by"]), a["license"], a["url"]) for slug, a in sorted(art.items())]
people = {}
for w in works: people[w[2]] = people.get(w[2], 0) + 1

screens = json.loads((here / "screens.json").read_text())
def screen(key, s):
    hot = lambda kind: "".join(
        f'<button class="hot {kind}{" lead" if h.get("lead") else ""}" type="button" data-go="{h["go"]}" aria-label="{e(h["label"])}" style="--x:{h["x"]}%;--y:{h["y"]}%;--w:{h["w"]}%;--h:{h["h"]}%;--r:{h.get("r", ".6rem")}"></button>'
        for h in s.get(kind, []))
    lazy = "" if key == "home" else ' loading="lazy"'
    return (f'<div class="screen{" on" if key == "home" else ""}" data-screen="{key}">'
            f'<img class="wide" src="img/app/{key}.webp" alt="{e(s["alt"])}"{lazy}><img class="tall" src="img/app/{key}-tall.webp" alt="{e(s["alt"])}"{lazy}>{hot("wide")}{hot("tall")}</div>')

rides = [("vertical-cover-book-four", "book_four_05.mkv"), ("shichimi", "shichimi-02.mkv"), ("rain-city", "Rain City - 05.mkv"), ("winter-fairies", "winter_fairies.03.mkv"), ("saffron-steampunk-clothes", "saffron 07 [1080p].mkv")]
guides = json.loads((here / "guides.json").read_text())
pages = {"index": ("Anibeam", ""), "download": ("Download", "download"), "wiki": ("Wiki", "wiki"), "guide": ("Getting started", "wiki"), "art": ("Art credits", "art")}
def nav(cur):
    items = [("wiki.html", "Wiki", "wiki"), ("https://anibeam.app/whats-new/", "What's new", ""), ("https://rooms.anibeam.app/", "Watch together", ""), ("art.html", "Art", "art"), ("https://github.com/marcusbandit/Anibeam", "GitHub", "")]
    return "".join(f'<a href="{h}"{" aria-current=page" if k and k == cur else ""}>{t}</a>' for h, t, k in items)

parts = {
    **copy, **{f"icon:{k}": v for k, v in icons.items()},
    "rides": "".join(f'<div class="ride" style="--n:{i}"><div><img src="img/posters/{s}.webp" alt=""><span>{e(f)}</span></div></div>' for i, (s, f) in enumerate(rides)),
    "screens": "".join(screen(k, s) for k, s in screens["app"].items()),
    "more_shots": "".join(f'<img src="img/app/{k}.webp" alt="{e(a)}" loading="lazy">' for k, a in screens["more"].items()),
    "systems": "".join(f'<a href="download.html#{k}" data-os="{k}">{glyph(k)}<b>{n}</b><span>{v}</span></a>' for k, n, v in systems),
    "picks": "".join(f'<button type="button" role="tab" data-os="{k}" aria-controls="card">{glyph(k)}{n}<small>{v}</small></button>' for k, n, v in systems),
    "releases": json.dumps(keep).replace("<", "\\u003c"),
    "guides": "".join(f'<li><img src="{g["img"]}" alt="" style="--p:{g.get("at", "top left")}" loading="lazy"><h2><a href="{g["href"]}">{e(g["title"])}</a></h2><ul>' + "".join(f'<li><a href="{h}">{e(t)}</a></li>' for t, h in g["topics"]) + "</ul></li>" for g in guides),
    "guidenav": "".join(f'<a href="{g["href"]}"{" aria-current=page" if g["href"] == "guide.html" else ""}>{e(g["title"])}</a>' for g in guides),
    "artists": f'<button type="button" aria-pressed="true" data-by="">Everyone <small>{len(works)}</small></button>' + "".join(f'<button type="button" aria-pressed="false" data-by="{e(p)}">{e(p)} <small>{n}</small></button>' for p, n in sorted(people.items(), key=lambda x: -x[1])),
    "shelf": "".join(f'<button type="button" data-work="{e(w)}" data-by="{e(b)}" data-license="{e(l)}" data-url="{e(u)}"><img src="img/posters/{s}.webp" alt="" loading="lazy"><span><b>{e(w)}</b><small>{e(b)}</small></span></button>' for s, w, b, l, u in works),
}
def fill(text, more):
    def one(m):
        key = m[1]
        if key in more: return more[key]
        if key not in parts: sys.exit(f"no part {key}")
        return parts[key]
    while "{{" in text: text = re.sub(r"\{\{([\w:-]+)\}\}", one, text)
    return text

OS = "(()=>{const u=navigator.userAgent;document.documentElement.dataset.os=/iPhone|iPad/.test(u)||(/Mac/.test(u)&&navigator.maxTouchPoints>1)?'ios':/Android/.test(u)?'android':/Windows/.test(u)?'windows':/Mac/.test(u)?'mac':/Linux|X11/.test(u)?'linux':''})()"
for name, (title, cur) in pages.items():
    body = "".join((src / f).read_text() for f in ("_bar.html", f"{name}.html", "_foot.html"))
    page = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title if name == "index" else title + ", Anibeam"}</title>
<meta name="claude:search" content="Clickable concept of a new website for Anibeam, a free anime library and player. Home, download, wiki, a guide and art credits.">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="description" content="{copy["meta_description"]}">
<meta name="robots" content="noindex">
<link rel="icon" href="img/logo.svg" type="image/svg+xml">
<link rel="preload" href="fonts/Archivo-latin-100-900.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="concept.css">
<script>{OS}</script>
</head>
<body>
{fill(body, {"nav": nav(cur)})}
<script src="concept.js"></script>
</body>
</html>
"""
    page = re.sub(r'<a ([^>]*href="https://)', r'<a target="_blank" rel="noopener" \1', page)
    if re.search("[\u2013\u2014]", page): sys.exit(f"{name}: a dash")
    (out / f"{name}.html").write_text(page)
print(f"built {len(pages)} pages in {out}")
