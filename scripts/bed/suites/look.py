"""How it looks: every language, every theme, a theme of one's own, every setting, text size
and the rest, and what is picked up from disk."""

import json
import pathlib
import re

from kit import call, check, expect, jobs_done, until
from kit.scene import KIT, tap
from kit.words import LANGS, catalog, missing, own_words
from suites.pages import seed

PAGES = ["home", "library", "airing", "feed", "watching", "stats", "metadata", "downloads", "recommended", "cast"]
TABS = ["appearance", "library", "browse", "player", "keys", "downloads", "tracking", "connections",
        "plugins", "storage", "security", "advanced", "about", "supporters"]
FEW = ("en", "de", "ru", "ja", "zh-CN", "ko")



def tab_steps(tab):
    return [{"page": "settings", "props": {"tab": tab}}, until(f"(driver.item || control.running).pageReady('settings') && frame.item.pageItem.current === {json.dumps(tab)}", 15), {"wait": 500}]


def matched_root(bed, name="root"):
    root = bed.root(name)
    bed.drive(seed(bed.library()), root=root, name=f"seed-{name}", timeout=600)
    return root


# ---- languages

ID_SHAPE = re.compile(r"^[a-z][a-z0-9]*(?:-[a-z0-9]+){2,}$")


def placeholder_free(value: str) -> bool:
    return "{" not in value and len(value) >= 6 and any(c.isalpha() for c in value)


@check("look.languages", parts=["look.languages"], timeout=1800)
def languages(bed):
    """All 13 languages draw every page and settings tab with no missing words, no message ids and nothing cut where English is not"""
    problems = []
    for lang in LANGS[1:]:
        gaps = missing(lang)
        n = sum(len(v) for v in gaps.values())
        if n:
            problems.append(f"{lang}: {n} messages missing from the catalog, such as {(gaps['desktop'] + gaps['core'])[:5]}")
    root = matched_root(bed)
    langs = LANGS if bed.platform == "linux" else [x for x in LANGS if x in FEW]
    entries = [{"page": p, "shot": p, "texts": p, "timeout": 30000} for p in PAGES]
    entries += [{"page": "settings", "props": {"tab": t}, "shot": f"settings-{t}", "texts": f"settings-{t}", "timeout": 30000} for t in TABS]
    script = [{"pages": entries},
              {"eval": "frame.item.go('series', {id: Door.call('ListSeries', {tab: 'All', query: 'frieren', sort: 'Alpha', direction: 'Asc', reveal_hidden: false}).reply.series[0].id}); true"},
              until("(driver.item || control.running).pageReady('series')", 20), {"wait": 1500}, {"shot": "series"}, {"texts": "series"}]
    en_ids = {}
    for part in ("desktop", "core"):
        for k, v in catalog("en", part).items():
            if placeholder_free(v):
                en_ids.setdefault(v, []).append((part, k))
    ids = set(catalog("en", "desktop")) | set(catalog("en", "core"))
    # Theme names are names, kept as their authors wrote them
    named = set()
    for y in (bed.repo / "apps" / "desktop" / "themes").glob("*.yaml"):
        m = re.search(r'^name:\s*"?([^"\n]+)', y.read_text("utf-8", "replace"), re.M)
        if m:
            named.update(m.group(1).split())
    measured = {}
    for lang in langs:
        out = bed.out / lang
        ran = bed.app.drive(script, out=out, root=root, name=lang, size=(1280, 800), timeout=600, env={"ANIBEAM_LANG": lang})
        measured[lang] = ran.texts
        if ran.warnings:
            problems.append(f"{lang}: errors in the log: {ran.warnings[:3]}")
    (bed.out / "texts.json").write_text(json.dumps(measured, ensure_ascii=False), encoding="utf-8")
    en = measured.get("en", {})
    sizes = {}
    for lang, screens in measured.items():
        total = 0
        for screen, rows in screens.items():
            base = {r["p"]: r for r in en.get(screen, [])}
            for r in rows:
                total += len(r["t"])
                if ID_SHAPE.match(r["t"]) and r["t"] in ids:
                    problems.append(f"{lang} {screen}: a message id on screen: {r['t']!r}")
                if r["cut"] and not base.get(r["p"], {}).get("cut", False) and own_words(lang, r["t"]):
                    problems.append(f"{lang} {screen}: cut where English is not: {r['t']!r} ({r['w']} px)")
                # English words where the language has its own for that message
                hits = en_ids.get(r["t"].strip(), []) if lang != "en" else []
                if hits and r["t"].strip() not in named and all(catalog(lang, part).get(k, r["t"].strip()) != r["t"].strip() or k not in catalog(lang, part) for part, k in hits):
                    problems.append(f"{lang} {screen}: English words shown: {r['t']!r}")
        sizes[lang] = total
    longest = sorted(sizes, key=sizes.get, reverse=True)[:3]
    bed.note(f"words on screen per language: {sizes}; longest {longest}")
    bed.note("no right-to-left language ships (no ar or he in i18n/)")
    unique = list(dict.fromkeys(problems))
    expect(not unique, f"{len(unique)} findings:\n" + "\n".join(unique[:60]))


# ---- themes

def luminance(hex_colour: str) -> float:
    h = hex_colour.lstrip("#")[-6:]
    rgb = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    lin = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in rgb]
    return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]


def contrast(a: str, b: str) -> float:
    la, lb = sorted((luminance(a), luminance(b)), reverse=True)
    return round((la + 0.05) / (lb + 0.05), 2)


TOKENS = "['bg','surface','surfaceRaised','text','textDim','textFaint','accent','accentText','accentInk','red','green'].map(function(k) { return [k, String(theme[k])] })"
# Words over a fill, and the least WCAG asks of them
PAIRS = [("text", "bg", 4.5), ("text", "surface", 4.5), ("text", "surfaceRaised", 4.5), ("textDim", "bg", 4.5),
         ("textDim", "surface", 4.5), ("textFaint", "bg", 3.0), ("accentText", "accent", 4.5), ("accentInk", "bg", 3.0)]


@check("look.themes", parts=["look.themes"], timeout=1500)
def themes(bed):
    """Every theme is worn by a click on its tile, draws Home and Settings, and its words meet the contrast WCAG asks"""
    root = matched_root(bed)
    listed = bed.drive([{"eval": "Theme.themes.map(function(t) { return [t.mode, t.stem, t.name || t.stem] })"}], root=root, name="list").values[0]
    every = [(m, s) for m, s, _ in listed if m in ("dark", "light") and s]
    bed.note(f"{len(every)} themes")
    s = [{"eval": KIT}]
    for mode, stem in every:
        tile = f"theme-{mode}-{stem}"
        s += tab_steps("appearance")
        # On System a light theme is worn only when the desktop is light, so the mode comes first
        s += [{"eval": "vars.scrollTo((driver.item || control.running).findItem('mode-" + mode + "'))"}, {"wait": 300},
              {"click": f"mode-{mode}"}, until(f"Theme.mode === {json.dumps(mode)}", 10),
              {"eval": f"vars.scrollTo((driver.item || control.running).findItem({json.dumps(tile)}))"}, {"wait": 300},
              {"click": tile},
              until(f"Theme.resolvedMode === {json.dumps(mode)} && (Theme.themeDark === {json.dumps(stem)} || Theme.themeLight === {json.dumps(stem)})", 10),
              {"wait": 400},
              {"eval": f"[{json.dumps(stem)}, {TOKENS}]"},
              {"shot": f"{stem}-settings"},
              {"page": "home", "shot": f"{stem}-home", "timeout": 20000, "settle": 600}]
    ran = bed.drive(s, root=root, name="themes", size=(1280, 800), timeout=1300)
    table, problems = {}, []
    for v in ran.values:
        if isinstance(v, list) and len(v) == 2 and isinstance(v[0], str) and isinstance(v[1], list):
            colours = dict(v[1])
            row = {}
            for fg, bg, least in PAIRS:
                c = contrast(colours[fg], colours[bg])
                row[f"{fg}/{bg}"] = c
                if c < least:
                    problems.append(f"{v[0]}: {fg} {colours[fg]} on {bg} {colours[bg]} is {c}:1, under {least}:1")
            table[v[0]] = {"colours": colours, "contrast": row}
    (bed.out / "contrast.json").write_text(json.dumps(table, indent=1), encoding="utf-8")
    expect(len(table) == len(every), f"{len(table)} of {len(every)} themes were measured")
    worst = sorted(((min(r["contrast"].values()), k) for k, r in table.items()))[:5]
    bed.note(f"lowest contrast pairs: {worst}")
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
    expect(not problems, f"{len(problems)} pairs under WCAG:\n" + "\n".join(problems[:40]))


@check("look.themes.own", parts=["look.themes.own"], timeout=600)
def own_theme(bed):
    """A theme of one's own is made in the editor, worn, edited, and still worn with its colours after a restart"""
    root = bed.root()
    name = "Alex Example Dusk"
    ed = "(driver.item || control.running).findItem('theme-editor')"

    def code(slot, hex_):
        return [{"click": f"theme-editor-{slot}-code"}, {"key": "Ctrl+A"}, {"type": hex_}, {"wait": 200}]

    s = tab_steps("appearance") + [{"eval": KIT},
        {"eval": "vars.scrollTo((driver.item || control.running).findItem('theme-create'))"}, {"wait": 300},
        {"click": "theme-create"}, until(f"{ed} !== null && {ed}.shown === true"),
        {"eval": f"{ed}.mode", "as": "mode"},
        {"click": "theme-editor-name"}, {"key": "Ctrl+A"}, {"type": name}]
    s += code("base00", "#1b2330") + code("base07", "#e0a040")
    s += [{"wait": 400}, {"shot": "editor"}, {"click": "theme-editor-save"},
          until(f"{ed} === null || {ed}.shown === false"),
          {"eval": f"Theme.themes.filter(function(t) {{ return t.name === {json.dumps(name)} && t.mode === vars.mode }}).map(function(t) {{ return t.stem }})[0]", "as": "stem"},
          {"eval": "vars.mode === 'dark' ? Theme.themeDark === vars.stem : Theme.themeLight === vars.stem", "expect": True},
          {"eval": "['made', vars.mode, vars.stem, String(theme.bg), String(theme.accent)]"},
          {"wait": 300}, {"shot": "worn"},
          {"eval": "vars.tile = 'theme-' + vars.mode + '-' + vars.stem; vars.scrollTo((driver.item || control.running).findItem(vars.tile))"}, {"wait": 300},
          {"eval": "(function() { var t = (driver.item || control.running).findItem(vars.tile); var at = (driver.item || control.running).onScreen(t); Shell.driveMouse(window, 0, at.x, at.y, Qt.NoButton, 0); return true })()"},
          {"wait": 400},
          {"eval": "vars.press((driver.item || control.running).findItem(vars.tile + '-edit'))", "expect": True}, {"wait": 40}, {"eval": "vars.release()"},
          until(f"{ed} !== null && {ed}.shown === true")]
    s += code("base07", "#40a0e0")
    s += [{"click": "theme-editor-save"}, until(f"{ed} === null || {ed}.shown === false"),
          {"eval": "['edited', vars.mode, vars.stem, String(theme.bg), String(theme.accent)]"}, {"shot": "edited"}]
    ran = bed.drive(s, root=root, name="make", timeout=300)
    tagged = {v[0]: v[1:] for v in ran.values if isinstance(v, list) and v and v[0] in ("made", "edited")}
    made = tagged["made"]
    mode, stem, bg, accent = tagged["edited"]
    bed.note(f"made {made}, edited to {ran.values[-1]}")
    expect(made[2] == "#1b2330", f"the new theme's background is {made[2]}, typed #1b2330")
    expect(accent != made[3], f"the edit left the accent at {accent}")
    files = [p for p in root.rglob("*") if p.is_file() and stem in p.name]
    expect(files, f"no file for {stem} under the root")
    bed.note(f"kept in {[p.relative_to(root).as_posix() for p in files]}")
    again = bed.drive([{"page": "settings", "props": {"tab": "appearance"}, "shot": "after-restart", "timeout": 20000},
                       {"eval": "[Theme.themeDark, Theme.themeLight, Theme.resolvedMode, String(theme.bg), String(theme.accent)]"}],
                      root=root, name="restart", timeout=200)
    dark, light, worn_mode, bg2, accent2 = again.values[-1]
    expect(stem in (dark, light), f"after a restart the themes worn are {dark} and {light}, not {stem}")
    expect(worn_mode == mode and bg2 == bg and accent2 == accent, f"after a restart it wears {worn_mode} {bg2} {accent2}, before {mode} {bg} {accent}")


# ---- every setting

# Controls not meant to outlive the window, and why: showing hidden shows is for the session
# (Door.revealHidden, an in-memory property); sign-ins in an export are asked per export
# (SettingsStorageTab includePrivate); Auto is settled into Managed or Existing on the first
# connect and saved as that (TorrentMode::Auto in crates/contract/src/downloads.rs).
FOR_NOW = {("library", "Switch:Show hidden shows", True), ("storage", "Switch:Include sign-ins, saved as plain text", True),
           ("downloads", "Choice:downloads-client-mode", "Auto")}

@check("look.settings", parts=["look.settings"], timeout=1500)
def settings(bed):
    """Every switch, segmented choice and tile choice on every settings tab changes by a click, changes what it stands for, and is kept after a restart"""
    root = matched_root(bed)
    s = [{"eval": KIT}]
    for tab in TABS:
        s += tab_steps(tab) + [{"eval": f"[{json.dumps(tab)}, vars.list()]"}]
    listed = bed.drive(s, root=root, name="list", timeout=400)
    found = {v[0]: v[1] for v in listed.values if isinstance(v, list) and len(v) == 2 and isinstance(v[0], str) and isinstance(v[1], list)}
    (bed.out / "controls.json").write_text(json.dumps(found, indent=1, ensure_ascii=False), encoding="utf-8")
    bed.note("controls per tab: " + ", ".join(f"{k} {len(v)}" for k, v in found.items()))
    state = ("JSON.stringify([Door.preferences, (Door.call('GetDownloads', {}).reply || {}).status ? Door.call('GetDownloads', {}).reply.status.settings : null,"
             " frame.item.prefs, Theme.mode, Theme.density, Theme.textSize, Theme.reducedMotion, Theme.gridStyle, Theme.poster])")
    flips, s = [], [{"eval": KIT}]
    for tab, rows in found.items():
        s += tab_steps(tab)
        for cid, kind, cur, enabled, n, ids in rows:
            if not enabled:
                continue
            nxt = (not cur) if kind == "Switch" else ((cur + 1) % n if kind == "Seg" else ids[(ids.index(cur) + 1) % n] if cur in ids else ids[0])
            index = None if kind == "Switch" else (nxt if kind == "Seg" else ids.index(nxt))
            flips.append((tab, cid, kind, cur, nxt))
            q = json.dumps(cid)
            back = (f"frame.item.nav.current.page === 'settings' && frame.item.pageItem.current === {json.dumps(tab)}"
                    f" || (frame.item.go('settings', {{tab: {json.dumps(tab)}}}), true)")
            s += [{"eval": f"vars.before = {state}; vars.c = vars.find({q}); vars.gone = !vars.c || !vars.c.item.visible; vars.gone || vars.scrollTo(vars.targetOf(vars.c, {json.dumps(index)})); true"},
                  {"wait": 350},
                  {"eval": f"vars.gone || vars.press(vars.targetOf(vars.find({q}), {json.dumps(index)})); true"},
                  {"wait": 40}, {"eval": "vars.gone || vars.release(); true"}, {"wait": 500},
                  {"eval": f"vars.changed = {state} !== vars.before; true"},
                  # A switch that opens a tab of its own (Experimental, Developer) is read back on its tab
                  {"key": "Escape"}, {"wait": 150}, {"eval": back},
                  until(f"(driver.item || control.running).pageReady('settings') && frame.item.pageItem.current === {json.dumps(tab)}", 10), {"wait": 300},
                  {"eval": f"(function() {{ var c = vars.find({q}); return [{json.dumps(tab)}, {q}, vars.gone ? '(hidden)' : c ? c.state : null, vars.changed] }})()"}]
        if tab == "downloads":
            # This tab keeps edits as a draft until its Save
            s += [{"wait": 400}, *tap("downloads-save"), until("(function() { var b = (driver.item || control.running).findItem('downloads-save'); return !b || !b.enabled })()", 10)]
    ran = bed.drive(s, root=root, name="flip", timeout=1100, check=False)
    after = {}
    for v in ran.values:
        if isinstance(v, list) and len(v) == 4 and isinstance(v[0], str) and v[0] in found:
            after[(v[0], v[1])] = (v[2], v[3])
    problems, quiet, hidden = [], [], []
    for tab, cid, kind, cur, nxt in flips:
        got = after.get((tab, cid))
        if got and got[0] == "(hidden)":
            hidden.append(f"{tab} {cid}")
        elif got is None:
            problems.append(f"{tab} {cid}: not reached ({ran.failure or 'the run stopped'})")
        elif got[0] != nxt:
            problems.append(f"{tab} {cid}: a click left it at {got[0]!r}, wanted {nxt!r}")
        elif not got[1]:
            quiet.append(f"{tab} {cid}")
    if hidden:
        bed.note(f"hidden by a choice made before them, so not clicked: {hidden}")
    if quiet:
        bed.note(f"changed no preference the app exposes (kept in their own file, or only on screen): {quiet}")
    # A restart: what each control shows now
    s = [{"eval": KIT}]
    for tab in found:
        s += tab_steps(tab) + [{"eval": f"[{json.dumps(tab)}, vars.list()]"}]
    restarted = bed.drive(s, root=root, name="restart", timeout=400)
    now = {}
    for v in restarted.values:
        if isinstance(v, list) and len(v) == 2 and isinstance(v[0], str) and isinstance(v[1], list):
            for row in v[1]:
                now[(v[0], row[0])] = row[2]
    session = []
    for tab, cid, kind, cur, nxt in flips:
        got = after.get((tab, cid))
        if got and got[0] == nxt and now.get((tab, cid), "gone") != nxt:
            if (tab, cid, nxt) in FOR_NOW:
                session.append(f"{tab} {cid}")
                continue
            problems.append(f"{tab} {cid}: after a restart it shows {now.get((tab, cid), 'nothing')!r}, set to {nxt!r}")
    if session:
        bed.note(f"back to their start after a restart, as they are made to be: {session}")
    bed.note(f"{len(flips)} controls flipped")
    expect(not problems, f"{len(problems)} of {len(flips)} settings:\n" + "\n".join(problems[:50]))
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


# ---- text size, density, motion, dates and title language

@check("look.text", parts=["look.text"], timeout=900)
def text(bed):
    """Text size, density, motion, time and date formats and the title language each change what is drawn"""
    root = matched_root(bed)
    # Something in Activity to read the times of: a folder that vanishes, found by a rescan
    gone = bed.work / "Alex Example Gone"
    gone.mkdir()
    bed.drive([call("AddSource", {"path": str(gone)}), jobs_done()], root=root, name="gone", timeout=300)
    gone.rmdir()
    # Appearance in the list of sections, on screen whatever the page's scroll
    label = "(driver.item || control.running).findWords(words.t('settings-section-appearance'))[0].item"
    s = tab_steps("appearance") + [{"eval": KIT}]
    for size in ("smaller", "normal", "larger", "largest", "normal"):
        s += [{"eval": f"vars.scrollTo((driver.item || control.running).findItem('text-size-{size}')) || true"}, {"wait": 300},
              {"click": f"text-size-{size}"}, until(f"Theme.textSize === {json.dumps(size)}"), {"wait": 300},
              {"eval": f"['size', {json.dumps(size)}, Theme.textScale, {label}.font.pixelSize > 0 ? {label}.font.pixelSize : {label}.font.pointSize, Math.round({label}.height)]"},
              {"shot": f"text-{size}"}]
    for density in ("compact", "comfortable", "normal"):
        s += [{"eval": f"vars.scrollTo((driver.item || control.running).findItem('density-{density}')) || true"}, {"wait": 300},
              {"click": f"density-{density}"}, until(f"Theme.density === {json.dumps(density)}"), {"wait": 300},
              {"eval": f"['density', {json.dumps(density)}, Theme.densityFactor, theme.space(4)]"}, {"shot": f"density-{density}"}]
    s += [{"eval": "vars.scrollTo((driver.item || control.running).findItem('motion-reduced')) || true"}, {"wait": 300},
          {"click": "motion-reduced"}, until("Theme.reducedMotion === true"),
          {"eval": "['motion', 'reduced', theme.motionNormal, theme.motionFast]"},
          {"click": "motion-full"}, until("Theme.reducedMotion === false"),
          {"eval": "['motion', 'full', theme.motionNormal, theme.motionFast]"}]
    # Time and date formats: clicked, then read off Activity's stamps and a series page's dates
    s += [{"eval": "vars.seg = function(name, i) { var g = (driver.item || control.running).findItem(name); vars.scrollTo(g); return g }; true"},
          {"eval": "vars.seg('time-format', 1) && true"}, {"wait": 300},
          {"eval": "vars.press((driver.item || control.running).findItem('time-format').cellItem(1))", "expect": True}, {"wait": 40}, {"eval": "vars.release()"},
          until("frame.item.prefs.timeFormat === '24h'"),
          {"eval": "vars.press((driver.item || control.running).findItem('date-format').cellItem(1))", "expect": True}, {"wait": 40}, {"eval": "vars.release()"},
          until("frame.item.prefs.dateFormat === 'ymd'"), {"shot": "formats"},
          call("Rescan", {}), jobs_done()]
    # Activity says times only on its Log tab, there with developer options on
    s += tab_steps("advanced") + tap("data-developer") + [until("frame.item.devOn === true"),
          {"key": "Ctrl+L"}, until("frame.item.drawerPanel.open === true"), {"wait": 600},
          {"eval": "(function() { var seg = null; function walk(it) { if (!it || !it.visible || seg) return; if (typeof it.cellItem === 'function') { seg = it; return }"
                   " for (var i = 0; i < it.children.length; i++) walk(it.children[i]) } walk(frame.item.drawerPanel); return seg ? vars.press(seg.cellItem(1)) : false })()", "expect": True},
          {"wait": 40}, {"eval": "vars.release()"}, until("frame.item.drawerPanel.logging === true"), {"wait": 600}, {"shot": "activity-24h"},
          {"eval": "(function() { var out = []; function walk(it) { if (!it || !it.visible) return; if (it.text !== undefined && /\\d{1,2}[:.]\\d{2}/.test(String(it.text))) out.push(String(it.text));"
                   " for (var i = 0; i < it.children.length; i++) walk(it.children[i]) } walk(frame.item.drawerPanel); return ['stamps', out.slice(0, 12)] })()"},
          {"key": "Ctrl+L"}, until("frame.item.drawerPanel.open === false"),
          {"eval": "frame.item.go('series', {id: Door.call('ListSeries', {tab: 'All', query: 'frieren', sort: 'Alpha', direction: 'Asc', reveal_hidden: false}).reply.series[0].id}); true"},
          until("(driver.item || control.running).pageReady('series')", 20), {"wait": 1500}, {"texts": "series-ymd"}, {"shot": "series-ymd"}]
    # Title language: the same show by each name
    for i, lang in enumerate(("English", "Native", "Romaji")):
        s += tab_steps("appearance") + [
            {"eval": "vars.scrollTo((driver.item || control.running).findItem('title-language')) || true"}, {"wait": 300},
            {"eval": f"vars.press((driver.item || control.running).findItem('title-language').cellItem({[1, 2, 0][i]}))", "expect": True}, {"wait": 40}, {"eval": "vars.release()"},
            until(f"Door.preferences.title_language === {json.dumps(lang)}", 10),
            {"page": "library", "shot": f"library-{lang}", "timeout": 20000, "settle": 1200},
            {"eval": f"['title', {json.dumps(lang)}, Door.call('ListSeries', {{tab: 'All', query: '', sort: 'Alpha', direction: 'Asc', reveal_hidden: false}}).reply.series.map(function(x) {{ return x.title }}), (driver.item || control.running).findWords('Frieren').length + (driver.item || control.running).findWords('フリーレン').length]"}]
    ran = bed.drive(s, root=root, name="text", timeout=800)
    rows = [v for v in ran.values if isinstance(v, list) and v and v[0] in ("size", "density", "motion", "title")]
    (bed.out / "text.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False), encoding="utf-8")
    problems = []
    sizes = {r[1]: r for r in rows if r[0] == "size"}
    order = ["smaller", "normal", "larger", "largest"]
    heights = [sizes[k][3] for k in order if k in sizes]
    bed.note("text sizes (scale, font, height): " + ", ".join(f"{k} {sizes[k][2]}/{sizes[k][3]}/{sizes[k][4]}" for k in order if k in sizes))
    if heights != sorted(heights) or len(set(heights)) < len(heights):
        problems.append(f"the label's font did not grow with each text size: {heights}")
    dens = {r[1]: r for r in rows if r[0] == "density"}
    bed.note("density (factor, space 4): " + ", ".join(f"{k} {v[2]}/{v[3]}" for k, v in dens.items()))
    if not (dens["compact"][3] < dens["normal"][3] < dens["comfortable"][3]):
        problems.append(f"density does not change spacing: {[(k, v[3]) for k, v in dens.items()]}")
    mot = {r[1]: r for r in rows if r[0] == "motion"}
    if not (mot["reduced"][2] == 0 and mot["full"][2] > 0):
        problems.append(f"reduced motion left animations at {mot['reduced'][2]} ms")
    stamps = next((v[1] for v in ran.values if isinstance(v, list) and v and v[0] == "stamps"), [])
    bed.note(f"Activity stamps with 24 h chosen: {stamps[:5]}")
    if not stamps or any(re.search(r"\b(AM|PM|am|pm)\b", x) for x in stamps):
        problems.append(f"Activity's times do not follow 24 h: {stamps[:5]}")
    dates = [r["t"] for r in ran.texts.get("series-ymd", []) if re.search(r"\b(19|20)\d\d\b|\b\d{1,2}[/.]\d{1,2}\b|Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec", r["t"])]
    bed.note(f"dates on the series page with YYYY-MM-DD chosen: {dates[:6]}")
    if dates and not any(re.search(r"\b\d{4}-\d{2}-\d{2}\b", x) for x in dates):
        problems.append(f"the series page ignores the date format YYYY-MM-DD: it shows {dates[:4]}")
    titles = {r[1]: r for r in rows if r[0] == "title"}
    for lang, r in titles.items():
        bed.note(f"titles in {lang}: {r[2]}")
    if len({json.dumps(r[2]) for r in titles.values()}) < 3:
        problems.append("the title language did not change the library's titles: " + json.dumps({k: v[2] for k, v in titles.items()}, ensure_ascii=False)[:500])
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))
    expect(not problems, "\n".join(problems))


# ---- from disk

ACORN = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">'
         '<circle cx="12" cy="13" r="7"/><path d="M5 9h14"/></svg>')


@check("look.motion.start", on=("linux", "macos"), parts=["look.text"], timeout=300)
def motion_start(bed):
    """With reduced motion saved on, the next start opened plainly shows its page (#1821).
    A drive or a shot shows the frame whatever its fade says, so this reads the fade itself."""
    root = bed.root()
    bed.drive([{"page": "settings", "props": {"tab": "appearance"}}, {"eval": KIT},
               until("(driver.item || control.running).findItem('motion-reduced') !== null", 15),
               {"eval": "vars.scrollTo((driver.item || control.running).findItem('motion-reduced')) || true"}, {"wait": 300},
               {"click": "motion-reduced"}, until("Theme.reducedMotion === true")], root=root, name="reduce")
    with bed.window(root=root, name="plain") as w:
        w.until("frame.item && frame.item.firstPagePainted", 60)
        w.run([{"wait": 3000}])
        seen = w.eval("[Theme.reducedMotion, frame.opacity, window.revealed]")
        bed.note(f"reduced motion, frame opacity, revealed: {seen}")
        expect(seen[0] is True, "reduced motion was not kept")
        expect(seen[1] > 0.99, f"with reduced motion on the window stays blank: the frame's opacity is {seen[1]} three seconds after its first page painted")


@check("look.plugins", parts=["look.plugins"], timeout=600)
def plugins(bed):
    """A translation, an icon pack and an add-on dropped on disk are picked up and used"""
    root = bed.root()
    where = bed.drive([{"eval": "[Tr.languagesFolder(), Tr.plugins().length]"}], root=root, name="where").values[0]
    folder = pathlib.Path(where[0])
    expect(str(folder).startswith(str(root)), f"the translation folder {folder} is outside the root {root}")
    config = next((p for p in (root / "config", root) if (p / "shell.conf").exists()), root / "config")
    (folder / "eo").mkdir(parents=True, exist_ok=True)
    (folder / "eo" / "desktop.ftl").write_text("language-name = Esperanto Example\nrail-home = Hejmo Ekzempla\nrail-library = Biblioteko\n", encoding="utf-8")
    (folder / "de").mkdir(parents=True, exist_ok=True)
    (folder / "de" / "mine.ftl").write_text("rail-library = Alex Bibliothek\n", encoding="utf-8")
    (config / "icons" / "mine").mkdir(parents=True, exist_ok=True)
    (config / "icons" / "mine" / "acorn.svg").write_text(ACORN, encoding="utf-8")
    pack = config / "addons" / "example-icons"
    (pack / "glyphs").mkdir(parents=True, exist_ok=True)
    (pack / "glyphs" / "leaf.svg").write_text(ACORN, encoding="utf-8")
    (pack / "LICENSE").write_text("Example licence\n", encoding="utf-8")
    (pack / "addon.toml").write_text('[addon]\nid = "example-icons"\nname = "Example icons"\napi = 1\n\n'
                                     '[[icon_provider]]\nprefix = "exi"\nfolder = "glyphs"\n', encoding="utf-8")
    s = [{"eval": "['listed', Tr.plugins().map(function(p) { return [p.code, p.name, p.done, p.total, p.mistakes] })]"},
         {"page": "settings", "props": {"tab": "plugins"}, "shot": "plugins-tab", "timeout": 20000},
         {"eval": "words.pick('eo'); true"}, {"wait": 300},
         {"eval": "['eo', words.t('rail-home'), words.t('rail-airing')]"},
         {"page": "home", "shot": "esperanto", "timeout": 20000},
         {"eval": "words.pick('de'); true"}, {"wait": 300},
         {"eval": "['de', words.t('rail-library'), words.t('rail-home')]"},
         {"eval": "words.pick('en'); true"},
         {"eval": "['icons', Icons.source('mine:acorn', Icons.revision), Icons.source('exi:leaf', Icons.revision), Icons.source('mine:nothing-here', Icons.revision)]"}]
    ran = bed.drive(s, root=root, name="plugins", timeout=200)
    tagged = {v[0]: v[1:] for v in ran.values if isinstance(v, list) and v and v[0] in ("listed", "eo", "de", "icons")}
    listed, eo, de, icons = tagged["listed"][0], tagged["eo"], tagged["de"], tagged["icons"]
    bed.note(f"plugins listed: {listed}; Esperanto {eo}; German {de}; icons {icons}")
    codes = {row[0]: row for row in listed}
    expect("eo" in codes and codes["eo"][2] == 2, f"the new language is listed as {codes.get('eo')}")
    expect("de" in codes, f"the German change is not listed: {listed}")
    expect(eo[0] == "Hejmo Ekzempla", f"Esperanto's Home reads {eo[0]!r}")
    expect(de[0] == "Alex Bibliothek", f"German's Library reads {de[0]!r} with the change on disk")
    expect("acorn.svg" in icons[0], f"an icon in the icons folder resolves to {icons[0]!r}")
    expect("leaf.svg" in icons[1], f"an add-on's icon resolves to {icons[1]!r}")
    expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


@check("look.plugins.live", on=("linux", "macos"), parts=["look.plugins"], timeout=300)
def plugins_live(bed):
    """A translation edited while the window is open shows without a restart"""
    root = bed.root()
    with bed.window(root=root, name="live") as w:
        w.until("frame.item && frame.item.firstPagePainted", 60)
        folder = pathlib.Path(w.eval("Tr.languagesFolder()"))
        (folder / "en").mkdir(parents=True, exist_ok=True)
        (folder / "en" / "mine.ftl").write_text("rail-home = Alex Home\n", encoding="utf-8")
        w.until("words.t('rail-home') === 'Alex Home'", 20)
        w.shot("changed-live")
        (folder / "en" / "mine.ftl").write_text("rail-home = Example Home\n", encoding="utf-8")
        w.until("words.t('rail-home') === 'Example Home'", 20)
