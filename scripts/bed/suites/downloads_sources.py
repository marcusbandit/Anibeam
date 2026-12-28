"""Where releases come from: a search whose right answer is known, sources added, changed,
switched off and removed on the Settings page, and signed source lists that are trusted,
updated and refused when tampered with. Every source is a server on loopback."""

import json
import re

from kit import check, expect
from kit.dlbench import drive, PAGE, Bench, js, keep, kept, tag_js
from kit.feeds import Release, Signer, fetch_js, tampered
from kit.steps import until
from kit.tls import trusted

GIB, MIB = 2**30, 2**20

# The search's right answers. Best fit ranks a source above a resolution and needs enough
# bits per episode: the Hoshi BluRay wins over the bigger WEB-DLs, and the Hoshi batch is
# far too small for 28 episodes.
FRIEREN = [
    # title, size, seeders, episode, season, batch, first, last, group, resolution
    ("[Lumen] Sousou no Frieren - 01 [1080p] [WEB-DL]", 1400 * MIB, 50, 1, None, False, None, None, "Lumen", "1080p"),
    ("[Lumen] Sousou no Frieren - 02 [1080p] [WEB-DL]", 1400 * MIB, 45, 2, None, False, None, None, "Lumen", "1080p"),
    ("[Kumo] Sousou no Frieren - 01 [720p]", 350 * MIB, 80, 1, None, False, None, None, "Kumo", "720p"),
    ("[Kumo] Sousou no Frieren - 02 [720p]", 350 * MIB, 70, 2, None, False, None, None, "Kumo", "720p"),
    ("[Hoshi] Sousou no Frieren - 01 [1080p] [BluRay] [HEVC]", 900 * MIB, 20, 1, None, False, None, None, "Hoshi", "1080p"),
    ("[Hoshi] Sousou no Frieren (01-28) [1080p] [BluRay] [Batch]", 5 * GIB, 30, None, None, True, 1, 28, "Hoshi", "1080p"),
    ("[Kumo] Sousou no Frieren S2 - 03 [1080p]", 1300 * MIB, 60, 3, 2, False, None, None, "Kumo", "1080p"),
]
BEST = FRIEREN[4][0]


def titles_js():
    return f"{PAGE}.items.map(function(i) {{ return i.title }}).sort()"


def chip_js(label_part):
    """A facet chip (a group's tokens) whose label holds the words."""
    return ("(function(){ var stack = [(driver.item || control.running).hostWindow.contentItem]; while (stack.length) {"
            " var it = stack.pop(); if (it.visible === false) continue;"
            f" if (it.count !== undefined && it.modelData && typeof it.modelData.label === 'string' && it.modelData.label.indexOf({js(label_part)}) >= 0 && it.clicked) return it;"
            " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()")


@check("downloads.search", parts=["downloads.search"], timeout=900)
def search(bed):
    """A search reads every release's facts, groups them, and best fit and refining find the right ones"""
    with Bench(bed) as b:
        for i, row in enumerate(FRIEREN):
            b.feeds.add(Release(row[0], size=row[1], seeders=row[2], published=1_700_000_000 + i))
        page_1080 = sorted(r[0] for r in FRIEREN if r[9] == "1080p")
        ran = drive(bed, 
            b.setup(connect=False, library=False) + [{"page": "downloads"}, until(f"{PAGE}.searchReady === true", 30)]
            + Bench.search("Sousou no Frieren")
            + [keep("query", f"{PAGE}.state.query"), keep("items", titles_js()),
               keep("facts", f"{PAGE}.items.map(function(it, i) {{ var f = {PAGE}.facts[i] || {{}}; return [it.title, f.episode, f.season, f.batch, f.first_episode, f.last_episode, f.group, f.resolution, f.rip] }})"),
               keep("groups", f"{PAGE}.groups.map(function(g) {{ return [g.label, g.member_count, g.tokens] }})"),
               keep("best", f"{PAGE}.state.bestFit"),
               {"eval": f"{PAGE}.moreFilters = true; true"}, {"wait": 600}, {"shot": "search-01-found"},
               {"eval": tag_js(chip_js("Hoshi"), "bed-chip-hoshi"), "expect": True},
               {"click": "bed-chip-hoshi"},
               until(f"{PAGE}.searching === false && {PAGE}.items.length !== {len(page_1080)}", 30),
               keep("hoshi", titles_js()), {"shot": "search-02-hoshi"},
               {"eval": f"{PAGE}.back(); true"}, until(f"{PAGE}.items.length === {len(page_1080)}", 10),
               {"click": "downloads-narrow"}, {"type": "-Batch"}, {"key": "Return"},
               until(f"{PAGE}.searching === false && {PAGE}.items.length === {len(page_1080) - 1}", 30),
               keep("no_batch", titles_js()), {"shot": "search-03-no-batch"},
               {"eval": f"{PAGE}.back(); true"}, until(f"{PAGE}.items.length === {len(page_1080)}", 10),
               {"click": "downloads-best-fit"},
               until(f"{PAGE}.searching === false && {PAGE}.items.length !== {len(page_1080)}", 30),
               keep("best_items", titles_js()), keep("best_query", f"{PAGE}.state.query"),
               {"shot": "search-04-best-fit"}],
            root=b.root, name="search", timeout=600,
        )
        v = kept(ran)
        bed.note(f"asked {v['query']!r}; groups {v['groups']}; best fit {json.dumps(v['best'])[:300]}")
        expect(sorted(v["items"]) == page_1080, f"the search kept {v['items']}, the 1080p releases are {page_1080}")
        want = {r[0]: r for r in FRIEREN}
        wrong = []
        for title, ep, season, batch, first, last, group, res, rip in v["facts"]:
            r = want[title]
            if (ep, batch, group, res) != (r[3], r[5], r[8], r[9]) or (r[4] and season != r[4]) or (r[5] and (first, last) != (r[6], r[7])):
                wrong.append(f"{title}: read episode {ep} season {season} batch {batch} {first}-{last} group {group} {res}")
        expect(not wrong, "facts read wrong:\n" + "\n".join(wrong))
        groups = {g[0]: g[1] for g in v["groups"]}
        hoshi = [n for label, n in groups.items() if "Hoshi" in label]
        expect(hoshi == [2], f"the Hoshi group should hold 2 of the 1080p releases: {groups}")
        expect(v["best"].get("available") and (v["best"].get("item") or {}).get("title") == BEST,
               f"best fit picked {json.dumps(v['best'].get('item'))[:200]}, the right one is {BEST}")
        expect(sorted(v["hoshi"]) == sorted(r[0] for r in FRIEREN if r[8] == "Hoshi"), f"the Hoshi chip kept {v['hoshi']}")
        expect(not [t for t in v["no_batch"] if "Batch" in t] and len(v["no_batch"]) == len(page_1080) - 1,
               f"-Batch kept {v['no_batch']}")
        expect(BEST in v["best_items"] and all("Hoshi" in t for t in v["best_items"]),
               f"Best match narrowed to {v['best_items']} with {v['best_query']!r}")


# The Settings page ------------------------------------------------------------------------

TAB = [{"page": "settings", "props": {"tab": "downloads"}}, until("(driver.item || control.running).findItem('custom-url') !== null", 20), {"wait": 800}]


def flip_js(label):
    """The switch row of an installed source, by its name."""
    return ("(function(){ var stack = [(driver.item || control.running).hostWindow.contentItem]; while (stack.length) {"
            " var it = stack.pop(); if (it.visible === false) continue;"
            f" if (it.settingTarget === true && it.label === {js(label)} && it.toggled) return it;"
            " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()")


def flip_button_js(label, tip):
    """A small button at the end of a source's row, by its tooltip."""
    return (f"(function(){{ var f = {flip_js(label)}; if (!f) return null; var stack = [f]; while (stack.length) {{"
            f" var it = stack.pop(); if (it !== f && it.tip !== undefined && String(it.tip).indexOf({js(tip)}) === 0 && it.visible) return it;"
            " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()")


ADD_FORM = "(driver.item || control.running).findItem('custom-url').parent.parent"
ADD_BUTTON = "(driver.item || control.running).findItem('bed-custom-add')"


def add_by_hand(name, url) -> list:
    add_button = ("(function(){ var u = (driver.item || control.running).findItem('custom-url'); var kids = u.parent.children;"
                  " for (var i = 0; i < kids.length; i++) if (kids[i] !== u && kids[i].clicked && kids[i].visible && kids[i].busy !== undefined) return kids[i]; return null })()")
    slug = re.sub(r"\W+", "_", name.lower())
    return [{"click": "custom-name"}, {"key": "Ctrl+A"}, {"type": name},
            {"click": "custom-url"}, {"key": "Ctrl+A"}, {"type": url},
            {"eval": tag_js(add_button, "bed-custom-add"), "expect": True},
            # Whether Add can be pressed with the address typed and the caret still in it
            keep(f"add_ready_{slug}", f"{ADD_BUTTON}.enabled"), {"shot": f"sources-add-{slug}-typed"},
            {"key": "Tab"}, {"wait": 300}, {"click": "bed-custom-add"},
            until(f"{flip_js(name)} !== null || {ADD_FORM}.error !== ''", 20), {"wait": 400},
            {"eval": f"{flip_js(name)} !== null ? 'added' : 'not added: ' + {ADD_FORM}.error"
                     f" + ' (name ' + {ADD_FORM}.name + ', address ' + {ADD_FORM}.address + ')'", "expect": "added"}]


def catalog_js():
    return ("Door.call('ListRepoEndpoints', {}).reply.catalog.installed.map(function(e) {"
            " return {name: e.name, kind: e.kind, enabled: e.enabled, custom: e.custom, address: e.address, missing: e.missing, auth: e.auth.map(function(a) { return a.key })} })")


def search_on(name, query, into) -> list:
    """A search on one source from the Downloads page, its result kept as `into`."""
    return [{"page": "downloads"}, until(f"{PAGE}.searchReady === true", 30),
            {"eval": f"var p = {PAGE}; var i = p.endpoints.map(function(e) {{ return e.name }}).indexOf({js(name)}); if (i >= 0) p.endpointIndex = i; i"},
            {"eval": f"{PAGE}.clearSearch(); true"},
            {"click": "downloads-search"}, {"key": "Ctrl+A"}, {"type": query}, {"key": "Return"},
            until(f"{PAGE}.searching === false && ({PAGE}.state !== null || {PAGE}.searchError !== '')", 60),
            {"wait": 1500},
            keep(into, f"{{error: {PAGE}.searchError, endpoint: {PAGE}.state ? {PAGE}.state.endpoint : '', count: {PAGE}.items.length,"
                       f" results: Object.keys({PAGE}.searchResults).map(function(k) {{ var r = {PAGE}.searchResults[k]; return [k, r.state, r.search ? r.search.items.length : -1] }})}}")]


def found(said, id_):
    """How many releases one source gave a search that asked every source; None if not asked."""
    return next((n for k, state, n in said["results"] if k == id_), None)


def hits(b, path, into) -> list:
    return fetch_js(b.feeds.control("hits", path=path), into) + [keep(into, f"vars[{js(into)}]")]


@check("downloads.sources", parts=["downloads.sources"], timeout=1200)
def sources(bed):
    """RSS, Torznab and JSON sources are added, changed, switched off and removed on the Settings page"""
    with Bench(bed, tls=trusted(str(bed.work.parent / "tls"))) as b:
        b.feeds.add(Release("[Lumen] Mushishi - 01 [1080p]"), Release("[Lumen] Mushishi - 02 [1080p]"))
        signer = Signer(bytes(range(32)))
        repo = bed.work / "list.json"
        repo.write_bytes(signer.repo("Bed sources", 1, [json_endpoint(b, "bed-json", "Bed JSON")]))
        ran = drive(bed, 
            [{"eval": "true"}] + b.setup(source=False, connect=False) + TAB
            + add_by_hand("Bed RSS", b.feeds.rss_url) + [{"shot": "sources-01-rss"}]
            + add_by_hand("Bed Indexer", b.feeds.torznab_url) + [{"shot": "sources-02-torznab"}]
            + [{"click": "source-attach-url"}, {"type": str(repo)}, {"click": "source-attach-add"},
               until(f"{flip_js('Bed JSON')} !== null", 30), {"wait": 500}, {"shot": "sources-03-json"},
               keep("added", catalog_js())]
            + search_on("Bed RSS", "Mushishi", "rss") + search_on("Bed Indexer", "Mushishi", "torznab")
            + search_on("Bed JSON", "Mushishi", "json") + hits(b, "/torznab/api", "torznab_hits_1")
            # A wrong key in, then the right one back, through the row's pencil
            + TAB + [{"eval": tag_js(flip_button_js("Bed Indexer", "Change"), "bed-change"), "expect": True},
                     {"click": "bed-change"}, {"wait": 500}, {"shot": "sources-04-change-key"},
                     {"eval": tag_js("(function(){ var stack = [(driver.item || control.running).findItem('endpoint-repos')]; while (stack.length) { var it = stack.pop(); if (it.secret === true && it.visible && it.placeholder !== undefined && it.objectName === '') return it; for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()", "bed-key"), "expect": True},
                     {"click": "bed-key"}, {"type": "wrongkey"}, {"click": "Save"}, {"wait": 1500}]
            + search_on("Bed Indexer", "Mushishi", "torznab_wrong")
            + TAB + [{"eval": tag_js(flip_button_js("Bed Indexer", "Change"), "bed-change"), "expect": True},
                     {"click": "bed-change"}, {"wait": 500},
                     {"eval": tag_js("(function(){ var stack = [(driver.item || control.running).findItem('endpoint-repos')]; while (stack.length) { var it = stack.pop(); if (it.secret === true && it.visible && it.placeholder !== undefined && it.objectName === '') return it; for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return null })()", "bed-key"), "expect": True},
                     {"click": "bed-key"}, {"type": "bedkey"}, {"click": "Save"}, {"wait": 1500}]
            + search_on("Bed Indexer", "Mushishi", "torznab_right")
            # Off: the RSS source and the JSON one, by their switches
            + TAB + [{"eval": tag_js(flip_js("Bed RSS"), "bed-flip-rss"), "expect": True}, {"click": "bed-flip-rss"},
                     {"eval": tag_js(flip_js("Bed JSON"), "bed-flip-json"), "expect": True}, {"click": "bed-flip-json"},
                     {"wait": 800}, {"shot": "sources-05-off"}, keep("off", catalog_js())]
            + hits(b, "/rss", "rss_hits_1") + hits(b, "/json", "json_hits_1")
            + search_on("Bed Indexer", "Mushishi", "after_off")
            + hits(b, "/rss", "rss_hits_2") + hits(b, "/json", "json_hits_2")
            + [keep("endpoints_off", f"{PAGE}.endpoints.map(function(e) {{ return e.name }})")]
            # Removed, all three
            + TAB + [{"eval": tag_js(flip_button_js("Bed Indexer", "Remove"), "bed-rm"), "expect": True}, {"click": "bed-rm"},
                     until(f"{flip_js('Bed Indexer')} === null", 20),
                     {"eval": tag_js(flip_button_js("Bed RSS", "Remove"), "bed-rm2"), "expect": True}, {"click": "bed-rm2"},
                     until(f"{flip_js('Bed RSS')} === null", 20),
                     {"eval": tag_js(flip_button_js("Bed JSON", "Remove"), "bed-rm3"), "expect": True}, {"click": "bed-rm3"},
                     until(f"{flip_js('Bed JSON')} === null", 20),
                     {"wait": 600}, {"shot": "sources-06-removed"}, keep("removed", catalog_js()),
                     {"page": "downloads"}, until(f"{PAGE}.searchReady === true", 30), {"wait": 800},
                     keep("endpoints_gone", f"{PAGE}.endpoints.map(function(e) {{ return e.name }})"),
                     {"shot": "sources-07-downloads-without"}],
            root=b.root, name="sources", timeout=900,
        )
        v = kept(ran)
        bed.note(f"added {v['added']}")
        names = {e["name"]: e for e in v["added"]}
        expect({"Bed RSS", "Bed Indexer", "Bed JSON"} <= set(names), f"installed after adding: {sorted(names)}")
        expect("bedkey" not in json.dumps(v["added"]), "the Torznab key is kept in the open in the source's address")
        for key, label, id_ in (("rss", "RSS", "bed-rss"), ("torznab", "Torznab", "bed-indexer"), ("json", "JSON", "bed-json")):
            bed.note(f"{label} search: {v[key]}")
            expect(v[key]["error"] == "" and found(v[key], id_) == 2, f"the {label} source found {v[key]}, two were posted")
        bed.note(f"with a wrong key: {v['torznab_wrong']}; the right one again: {v['torznab_right']}")
        expect(found(v["torznab_wrong"], "bed-indexer") == 0, f"a wrong key still found releases: {v['torznab_wrong']}")
        expect(found(v["torznab_right"], "bed-indexer") == 2, f"the right key back found {v['torznab_right']}")
        off = {e["name"]: e["enabled"] for e in v["off"]}
        expect(off.get("Bed RSS") is False and off.get("Bed JSON") is False, f"after the switches: {off}")
        expect(v["rss_hits_2"] == v["rss_hits_1"] and v["json_hits_2"] == v["json_hits_1"],
               f"a search asked a source that is off: rss {v['rss_hits_1']} then {v['rss_hits_2']}, json {v['json_hits_1']} then {v['json_hits_2']}")
        expect(found(v["after_off"], "bed-indexer") == 2, f"the source left on found {v['after_off']}")
        expect(not v["removed"], f"still installed after removing all three: {v['removed']}")
        expect(not v["endpoints_gone"], f"Downloads still lists {v['endpoints_gone']}")
        expect(not ran.warnings, "errors in the log:\n" + "\n".join(ran.warnings[:10]))


@check("downloads.sources.add", parts=["downloads.sources"], timeout=600)
def sources_add(bed):
    """Add can be pressed once a name and an address are typed in, as a person types them"""
    with Bench(bed) as b:
        ran = drive(bed, [{"eval": "true"}] + TAB + add_by_hand("Bed RSS", b.feeds.rss_url),
                        root=b.root, name="add", timeout=300)
        ready = kept(ran)["add_ready_bed_rss"]
        bed.note(f"with the address typed and the caret still in it, Add is {'on' if ready else 'off'}; after Tab it added the source")
        expect(ready is True, "Add stays off after typing a name and an address: the address only counts once its field "
               "loses focus (Field.qml edited on editingFinished), and a click on the off button does not take focus, "
               "so a person who types and clicks Add gets nothing (EndpointReposPanel.qml CustomAdd)")


@check("downloads.sources.edit", parts=["downloads.sources"], timeout=600)
def sources_edit(bed):
    """A source added by hand can have its name and address changed on the Settings page"""
    with Bench(bed) as b:
        ran = drive(bed, 
            b.setup(source=False, connect=False, library=False) + TAB + add_by_hand("Bed RSS", b.feeds.rss_url)
            + [keep("buttons", f"(function(){{ var f = {flip_js('Bed RSS')}; var out = []; var stack = [f]; while (stack.length) {{"
                               " var it = stack.pop(); if (it !== f && it.tip !== undefined && it.visible) out.push(String(it.tip));"
                               " for (var k = 0; k < it.children.length; k++) stack.push(it.children[k]) } return out })()"),
               {"shot": "sources-edit-01-row"}],
            root=b.root, name="edit", timeout=300,
        )
        buttons = kept(ran)["buttons"]
        bed.note(f"the row of a source added by hand offers: {buttons}")
        expect([t for t in buttons if not t.startswith("Remove")],
               f"a source added by hand can only be removed on the desktop, not changed: its row offers {buttons}. "
               "EditCustomEndpoint has no button in apps/desktop/qml; the phone has one (apps/phone/src/repos.rs)")


# Signed source lists ----------------------------------------------------------------------

def json_endpoint(b, id_, name, version=1, trusted_groups=None):
    base = b.feeds.secure
    d = {"id": id_, "name": name, "version": version, "kind": "json", "url": f"{base}/json?q={{query}}",
         "json": {"items": "results", "title": "name", "link": "link", "size": "bytes"}}
    if trusted_groups:
        d["trusted_groups"] = trusted_groups
    return d


def torznab_endpoint(id_, name, version=1):
    return {"id": id_, "name": name, "version": version, "kind": "torznab",
            "url": "http://{host}/torznab/api?t=search&apikey=bedkey&q={query}",
            "auth": [{"key": "host", "label": "Address", "secret": False}]}


def repos_js():
    return "Door.call('ListRepoEndpoints', {}).reply.catalog"


@check("downloads.repos", parts=["downloads.repos"], timeout=1200)
def repos(bed):
    """A signed source list is added, updated, and refused when changed, signed by another key or replayed"""
    with Bench(bed, tls=trusted(str(bed.work.parent / "tls"))) as b:
        b.feeds.add(Release("[Lumen] Mushishi - 01 [1080p]"), Release("[Kumo] Mushishi - 01 [1080p]"))
        alex, stranger = Signer(bytes(range(32))), Signer(bytes(range(1, 33)))
        v1 = alex.repo("Bed sources", 1, [json_endpoint(b, "bed-json", "Bed JSON")])
        v2 = alex.repo("Bed sources", 2, [json_endpoint(b, "bed-json", "Bed JSON", 2, ["Kumo"]),
                                          torznab_endpoint("bed-indexer", "Bed Indexer")])
        lists = {"v1": v1, "v2": v2, "changed": tampered(v2), "stranger": stranger.repo("Bed sources", 3, []),
                 "posing": stranger.repo("Bed sources", 3, [], key=alex.key)}
        b.feeds.files["list.json"] = v1
        url = f"{b.feeds.base}/repo/list.json"
        serve = lambda which: fetch_js(b.feeds.control("serve", which=which), "served")
        b.feeds.serving = lists
        lists["replayed"] = v1
        refresh = [{"eval": "Door.call('RefreshEndpointRepos', {}).error || null", "as": "refreshed"}]

        def refused(which):
            """The good list taken again first, so the reason on the row is this one's."""
            return (serve("v2") + refresh + [until(f"{repos_js()}.repos[0].error === null", 30)]
                    + serve(which) + refresh + [until(f"!!{repos_js()}.repos[0].error", 30), keep(which, repos_js())])
        ran = drive(bed, 
            [{"eval": "true"}] + TAB
            + [{"click": "source-attach-url"}, {"type": url}, {"click": "source-attach-add"},
               until(f"{flip_js('Bed JSON')} !== null", 30), {"wait": 800}, {"shot": "repos-01-added"},
               keep("v1", repos_js())]
            + search_on("Bed JSON", "Mushishi", "search_v1")
            + serve("v2") + TAB + [{"click": "endpoint-repos-refresh"}, {"wait": 2500},
                                   until(f"{repos_js()}.repos[0].serial === 2", 20), {"wait": 800},
                                   {"shot": "repos-02-update-offered"}, keep("v2", repos_js())]
            + [{"eval": tag_js(flip_button_js("Bed JSON", "Update"), "bed-update"), "expect": True}, {"click": "bed-update"},
               until(f"{repos_js()}.installed.filter(function(e) {{ return e.name === 'Bed JSON' }})[0].version === 2", 20),
               {"wait": 800}, {"shot": "repos-03-updated"}, keep("updated", repos_js())]
            + refused("changed") + TAB + [{"wait": 800}, {"shot": "repos-04-changed-refused"}]
            + refused("stranger") + refused("posing") + refused("replayed")
            + TAB + [{"wait": 800}, {"shot": "repos-05-replay-refused"}]
            + search_on("Bed JSON", "Mushishi", "search_after")
            # A list changed after it was signed, added fresh: the page says so and adds nothing
            + serve("changed") + TAB
            + [{"eval": f"Door.call('RemoveEndpointRepo', {js({'url': url})}); true"}, {"page": "home"}] + TAB
            + [{"click": "source-attach-url"}, {"type": url}, {"click": "source-attach-add"},
               until("(driver.item || control.running).findItem('source-attach-error') !== null", 20), {"wait": 500},
               keep("fresh_error", "(driver.item || control.running).findItem('source-attach-error').text || ''"),
               {"shot": "repos-06-changed-list-refused"}, keep("fresh", repos_js())],
            root=b.root, name="repos", timeout=900,
        )
        v = kept(ran)
        repo1 = v["v1"]["repos"]
        bed.note(f"added: {json.dumps(repo1)[:300]}")
        expect(len(repo1) == 1 and repo1[0]["serial"] == 1, f"after adding: {repo1}")
        expect(found(v["search_v1"], "bed-json") == 2, f"the list's JSON source found {v['search_v1']}")
        bed.note(f"v2 offered: {[(o['name'], o['version']) for o in v['v2']['offered']]}")
        inst = {e["name"]: e for e in v["updated"]["installed"]}
        expect(inst.get("Bed JSON", {}).get("version") == 2, f"after Update: {inst}")
        for case, why in (("changed", "a list changed after signing"), ("stranger", "a list signed by another key"),
                          ("posing", "a list naming the trusted key but signed by another"), ("replayed", "the older list again")):
            r = v[case]["repos"][0]
            bed.note(f"{case}: serial {r['serial']}, error {r.get('error')}")
            expect(r["serial"] == 2 and r.get("error"), f"{why} was taken: serial {r['serial']}, error {r.get('error')}")
            got = {e["name"]: e["version"] for e in v[case]["installed"]}
            expect(got.get("Bed JSON") == 2, f"{why} changed what is installed: {got}")
        expect(found(v["search_after"], "bed-json") == 2, f"after the refused lists the JSON source found {v['search_after']}")
        bed.note(f"a changed list added fresh says: {v['fresh_error']!r}")
        expect(not v["fresh"]["repos"], f"a changed list was added: {v['fresh']['repos']}")
        expect(v["fresh_error"].strip() != "", "a changed list was refused with no words on the page")
