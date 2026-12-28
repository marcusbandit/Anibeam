"""One report out of many jobs' folders: report.json, report.md and index.html with every
picture. Fails when a check failed, or when a whole run left a part with no check."""

import html
import json
import pathlib

MARK = {"pass": "✅", "fail": "❌", "blocked": "⚠️", "none": "❔"}
WORST = ["pass", "none", "blocked", "fail"]


def toml(path: pathlib.Path) -> dict:
    import tomllib

    return tomllib.loads(path.read_text("utf-8"))


def merged(folder: pathlib.Path, parts_file: pathlib.Path, *, whole: bool, checks) -> int:
    results, build = [], ""
    for file in sorted(folder.rglob("report.json")):
        if file.parent == folder:
            continue
        one = json.loads(file.read_text("utf-8"))
        build = build or one.get("build", "")
        for r in one["checks"]:
            r["shots"] = [(file.parent.relative_to(folder) / s).as_posix() for s in r["shots"]]
            r["folder"] = (file.parent.relative_to(folder) / r["id"]).as_posix()
            results.append(r)

    # A job that died before it wrote a report would otherwise go missing quietly
    lost = []
    expected = folder / "matrix.json"
    if expected.exists():
        got = {(r["on"], r["suite"]) for r in results} | {(r["on"].split("-")[0], r["suite"]) for r in results}
        for job in json.loads(expected.read_text("utf-8"))["include"]:
            if (job["on"], job["suite"]) not in got:
                lost.append(f"{job['suite']} on {job['on']} ended with no report")
                continue
            # One that was stopped half way has written down only the checks it got to
            only = set(job["only"].split())
            ran = {r["id"] for r in results if r["suite"] == job["suite"] and r["on"].split("-")[0] == job["on"]}
            lost += [f"{c.id} on {job['on']} never ran: its job ended before it" for c in checks
                     if c.suite == job["suite"] and job["on"] in c.on and (not only or c.id in only) and c.id not in ran]

    spec = toml(parts_file)
    parts = {}
    for id, says in spec["parts"].items():
        mine = [r for r in results if id in r["parts"]]
        state = max((r["status"] for r in mine), key=WORST.index) if mine else "none"
        parts[id] = {"says": says, "status": state, "checks": sorted({f"{r['id']} ({r['on']})" for r in mine})}
    unwritten = sorted(set(spec["parts"]) - {p for c in checks for p in c.parts})
    unknown = sorted({p for c in checks for p in c.parts} - set(spec["parts"]))

    count = {s: sum(r["status"] == s for r in results) for s in ("pass", "fail", "blocked")}
    problems = lost + [f"no part is called {p}" for p in unknown]
    if whole:
        problems += [f"{p} has no check: {spec['parts'][p]}" for p in unwritten]
    bad = bool(count["fail"] or problems or not results)
    summary = {
        "build": build, "ok": not bad, "count": count, "problems": problems, "parts": parts,
        "not_here": spec.get("not_here", {}), "checks": results,
    }
    (folder / "report.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1), encoding="utf-8")
    (folder / "report.md").write_text(markdown(summary), encoding="utf-8")
    (folder / "index.html").write_text(page(summary), encoding="utf-8")
    print(markdown(summary))
    return 1 if bad else 0


def first(why: str) -> str:
    return " ".join((why or "").split())[:300]


def markdown(s: dict) -> str:
    c = s["count"]
    out = [f"# {'✅' if s['ok'] else '❌'} Testbed, {s['build'] or 'no build named'}", "",
           f"{c['pass']} passed, {c['fail']} failed, {c['blocked']} could not run here", ""]
    out += [f"- ❌ {p}" for p in s["problems"]] + ([""] if s["problems"] else [])
    for state in ("fail", "blocked"):
        rows = [r for r in s["checks"] if r["status"] == state]
        if rows:
            out += [f"## {'Failed' if state == 'fail' else 'Could not run here'}", ""]
            out += [f"- {MARK[state]} **{r['id']}** on {r['on']}: {r['title']}\n  - {first(r.get('why'))}" for r in rows] + [""]
    out += ["## Every part", "", "| | Part | Checked by |", "| --- | --- | --- |"]
    out += [f"| {MARK[p['status']]} | {p['says']} | {', '.join(p['checks']) or 'nothing in this run'} |" for p in s["parts"].values()]
    if s["not_here"]:
        out += ["", "## Not testable in the cloud", ""] + [f"- {why}" for why in s["not_here"].values()]
    out += ["", "## Every check", "", "| | Check | On | Seconds | Notes |", "| --- | --- | --- | --- | --- |"]
    out += [f"| {MARK[r['status']]} | {r['title']} `{r['id']}` | {r['on']} | {r['seconds']} | {'; '.join(r['notes'])[:400].replace('|', '/')} |"
            for r in sorted(s["checks"], key=lambda r: (r["suite"], r["id"], r["on"]))]
    return "\n".join(out) + "\n"


def page(s: dict) -> str:
    e = html.escape
    rows = []
    for r in sorted(s["checks"], key=lambda r: (-WORST.index(r["status"]), r["suite"], r["id"], r["on"])):
        pics = "".join(f'<a href="{e(p)}"><img loading="lazy" src="{e(p)}" alt="{e(p.rsplit("/", 1)[-1])}"></a>' for p in r["shots"])
        rows.append(
            f'<section class="{r["status"]}"><h2>{MARK[r["status"]]} {e(r["title"])}</h2>'
            f'<p><code>{e(r["id"])}</code> {e(r["on"])}, {r["seconds"]} s, <a href="{e(r["folder"])}/">files</a></p>'
            + (f'<pre>{e(r["why"])}</pre>' if r.get("why") else "")
            + (f'<p>{e("; ".join(r["notes"]))}</p>' if r["notes"] else "")
            + f'<div class="shots">{pics}</div></section>'
        )
    c = s["count"]
    return (
        "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'>"
        f"<title>Testbed {e(s['build'])}</title><style>body{{font:16px system-ui;margin:24px;background:#16161a;color:#eee}}"
        "a{color:#8ab4ff}h2{font-size:18px;margin:0}section{padding:16px;margin:12px 0;background:#222228;border-radius:10px}"
        ".fail{outline:2px solid #e5484d}pre{white-space:pre-wrap;overflow-wrap:anywhere}"
        ".shots{display:grid;grid-template-columns:repeat(auto-fill,minmax(320px,1fr));gap:12px}img{width:100%;border-radius:6px}"
        f"</style><h1>{e(s['build'])}</h1><p>{c['pass']} passed, {c['fail']} failed, {c['blocked']} could not run here</p>"
        + "".join(f"<p>❌ {e(p)}</p>" for p in s["problems"]) + "".join(rows)
    )
