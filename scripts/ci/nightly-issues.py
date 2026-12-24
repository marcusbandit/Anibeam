#!/usr/bin/env python3
"""Keeps one open issue per platform whose nightly build is broken.

    RESULTS='{"windows": {"result": "failure"}, ...}' SHA=<commit> scripts/ci/nightly-issues.py
    scripts/ci/nightly-issues.py --self-test

nightly.yml runs it after its builds, with RESULTS as `toJSON(needs)`. A build that failed opens
an issue labelled `agent-ready`: the job and step, the commit, the last commit that built, what
merged in between and the end of the log. While that issue is open the next failure rewrites its
text, and the first build that succeeds closes it. A skipped build says nothing either way,
and neither does one a newer nightly has already built again.
DRY_RUN=true prints what it would write. Needs GH_TOKEN with actions read and issues write.
"""

import contextlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

DESKTOP = "No new desktop nightly goes out until it passes again: Linux, Windows and macOS ship together."
# The job in nightly.yml: what people call it, the workflow it builds with, the one to run on a
# branch to check a fix (the IPA has no Run workflow; the APK's takes a version), and what its
# failure holds back.
PLATFORMS = {
    "macos": ("macOS build", "macos.yml", "macos.yml", DESKTOP),
    "linux": ("Linux build", "linux.yml", "linux.yml", DESKTOP),
    "windows": ("Windows build", "windows.yml", "windows.yml", DESKTOP),
    "arch": ("Arch build", "arch.yml", "arch.yml", "It holds no nightly back, but the next release cannot ship its Arch package."),
    "android": ("Android build", "android-apk.yml", "android-apk.yml -f version=<x.y.z>-nightly.<day>.2", "No new phone nightly goes out until it passes again."),
    "ios": ("iPhone build", "ios-ipa.yml", "ios.yml", "The phone's nightlies go out without an iPhone build, so iPhones stay on the last one that had it."),
    "phone-checks": ("iPhone app check", "phone.yml", "phone.yml", "It holds no nightly back, but the next change to apps/phone cannot merge."),
    "kotlin-checks": ("Android app check", "kotlin.yml", "kotlin.yml", "It holds no nightly back, but the next change to apps/android cannot merge."),
}
# A timed-out job counts as cancelled; a cancelled run never gets here (nightly.yml).
FAILED = ("failure", "cancelled", "timed_out")
# The step of nightly.yml's `issues` job that runs this script.
REPORT = "An issue for each platform that broke"
LOG_LINES = 80
RUNS_BACK = 40

REPO = os.environ.get("GITHUB_REPOSITORY", "")
URL = f"https://github.com/{REPO}"


def gh(*args, stdin=None):
    return subprocess.run(["gh", *args], input=stdin, check=True, text=True, stdout=subprocess.PIPE).stdout


def api(path):
    return json.loads(gh("api", f"repos/{REPO}/{path}"))


def marker(platform):
    return f"<!-- nightly-build:{platform} -->"


def jobs_of(run, *names):
    """The jobs in a run under these names: `windows / build-windows` belongs to windows."""
    jobs = api(f"actions/runs/{run}/jobs?per_page=100")["jobs"]
    return [j for j in jobs if j["name"].split(" / ")[0] in names]


def failed_step(job):
    return next((s for s in job["steps"] if s["conclusion"] in FAILED), None)


def log_end(log, step):
    """The last lines of the failed step, up to the error that ended it. `log` is the job's raw
    log, each line led by its time; the steps after the failed one say nothing about it."""
    lines = []
    for line in log.splitlines():
        at, _, text = line.partition(" ")
        if step and step.get("started_at") and step.get("completed_at"):
            if not step["started_at"][:19] <= at.lstrip("\ufeff")[:19] <= step["completed_at"][:19]:
                continue
        text = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", text)[:300]
        # A passed test is no part of why it failed.
        if not re.fullmatch(r"test .* \.\.\. (ok|ignored)", text):
            lines.append(text)
    errors = [i for i, text in enumerate(lines) if text.startswith("##[error]")]
    if errors:
        lines = lines[: errors[-1] + 1]
    return "\n".join(lines[-LOG_LINES:]).replace("~~~~", "~ ~ ~")


def built_sha(run):
    """The commit a run built, from its record, and whether that is certain. Without a record it
    is the run's own commit, though the run builds what main is once it starts, maybe later."""
    with tempfile.TemporaryDirectory() as d:
        got = subprocess.run(
            ["gh", "run", "download", str(run["id"]), "-R", REPO, "-n", "nightly-build", "-D", d],
            capture_output=True,
        )
        if got.returncode == 0:
            record = dict(l.split("=", 1) for l in Path(d, "build.env").read_text().splitlines() if "=" in l)
            if record.get("sha"):
                return record["sha"], True
    return run["head_sha"], False


def nightlies(status):
    return api(f"actions/workflows/nightly.yml/runs?branch=main{status}&per_page={RUNS_BACK}")["workflow_runs"]


def newer_said(platform, number):
    """Whether a nightly started after this one has built the platform and run this script. An old
    run started again, or a slow one, must not close or rewrite what the newer build said."""
    for run in nightlies(""):
        if run["run_number"] > number:
            jobs = jobs_of(run["id"], platform, "issues")
            # Failed counts too: one platform it could not look up says nothing about the others.
            said = any(
                s["name"] == REPORT and s["conclusion"] in ("success", "failure")
                for j in jobs if j["name"] == "issues" for s in j["steps"]
            )
            if said and any(j["name"] != "issues" and j["conclusion"] not in (None, "skipped") for j in jobs):
                return run["html_url"]
    return None


def last_built(platform, number):
    """The newest earlier build of the platform on main that succeeded: its commit, whether that
    is certain, and its run."""
    for run in nightlies("&status=completed"):
        if run["run_number"] >= number:
            continue
        jobs = jobs_of(run["id"], platform)
        if jobs and all(j["conclusion"] == "success" for j in jobs):
            return *built_sha(run), run["html_url"]
    return None, False, None


def merged_between(good, bad):
    commits = api(f"compare/{good}...{bad}")["commits"]
    # A name in a commit's subject must not notify anybody.
    subjects = [(c["sha"][:7], c["commit"]["message"].partition("\n")[0].replace("@", "@<!-- -->")) for c in commits]
    return [f"- {sha} {subject}" for sha, subject in reversed(subjects)][:20]


def run_again(platform, run, job):
    """The command that builds again without a change to the code, if one is safe to run."""
    if os.environ.get("GITHUB_EVENT_NAME") != "workflow_dispatch":
        return f"gh run rerun {run} --failed"
    # The failed jobs of a dispatched nightly would publish it under its old number and commit.
    if PLATFORMS[platform][3] == DESKTOP or platform == "android":
        # A forced nightly may hold no change, and then only another forced one builds.
        return "gh workflow run nightly.yml" + (" -f force=true" if os.environ.get("FORCE") == "true" else "")
    # That nightly is out, so a new one would find nothing to build. No publish waits for these.
    if platform in ("arch", "phone-checks", "kotlin-checks") and job:
        return f"gh run rerun --job {job['id']}"
    return None


def body(platform, sha, run, job, step, log, good, certain, good_run, merged):
    name, _, check, holds = PLATFORMS[platform]
    where = f"[`{job['name']}`]({job['html_url']})" if job else f"`{platform}`"
    if step:
        where += f", step `{step['name']}`"
    if job and job["conclusion"] != "failure":
        where += f" ({job['conclusion'].replace('_', ' ')}, most likely out of time)"
    if good == sha and certain:
        built = f"[this same commit]({good_run}), so look for a flaky test or a fault of the runner first"
    elif good:
        built = f"[{good[:7]}]({good_run}){'' if certain else ' or a merge just after it'}, [everything since]({URL}/compare/{good}...{sha})"
    elif good is None:
        built = f"none of the last {RUNS_BACK} runs did"
    else:
        built = "could not be looked up"
    parts = [
        marker(platform),
        f"The nightly's {name} is broken. {holds}",
        f"- Job: {where}\n- Commit: {sha}\n- Last commit that passed: {built}\n- Run: {URL}/actions/runs/{run}",
    ]
    if merged:
        parts.append("## Merged since it last passed\n\n" + "\n".join(merged))
    parts.append("## End of the log\n\n~~~~text\n" + (log or "The job left no log.") + "\n~~~~")
    again = run_again(platform, run, job)
    parts.append(
        "## Done when\n\n"
        f"The {name} passes on `main` again. The nightly closes this issue itself when it does.\n\n"
        f"- Try a fix before it merges: `gh workflow run {check} --ref <branch>`.\n"
        + (f"- A download or a runner that failed, not the code: `{again}`.\n" if again else "") +
        "- A fix in a workflow file alone may build nothing on its own: close this by hand once that run passes on `main`.\n\n"
        "The next failed build rewrites this text, so notes belong in comments."
    )
    return "\n\n".join(parts) + "\n"


def open_issue(platform):
    """By its author and marker alone, so a new label or a line written above it hides nothing."""
    # The API itself: `gh issue list` without a label finds no issue of a bot's.
    found = api("issues?state=open&creator=github-actions%5Bbot%5D&per_page=100")
    return next((i["number"] for i in found if marker(platform) in (i["body"] or "")), None)


def write(what, *args, stdin=None):
    print(what)
    if os.environ.get("DRY_RUN") == "true":
        print(stdin or "")
    else:
        print(gh("issue", *args, "-R", REPO, stdin=stdin).strip())


def detail(otherwise, look_up, *args):
    """What only explains the failure: an issue without it still beats no issue."""
    try:
        return look_up(*args)
    except Exception as e:
        print(f"::warning::{look_up.__name__}: {e!r}")
        return otherwise


def broken(platform, sha, run, number):
    failed = [j for j in detail([], jobs_of, run, platform) if j["conclusion"] in FAILED]
    job = failed[0] if failed else None
    step = failed_step(job) if job else None
    log = ""
    if job:
        got = subprocess.run(
            ["gh", "api", "--allow-escape-sequences", f"repos/{REPO}/actions/jobs/{job['id']}/logs"], capture_output=True
        )
        log = log_end(got.stdout.decode("utf-8", "replace"), step) if got.returncode == 0 else ""
    good, certain, good_run = detail(("", False, None), last_built, platform, number)
    text = body(platform, sha, run, job, step, log, good, certain, good_run, detail([], merged_between, good, sha) if good else [])
    name = PLATFORMS[platform][0]
    issue = open_issue(platform)
    if issue:
        write(f"The {name} is still broken: updating #{issue}", "edit", str(issue), "--body-file", "-", stdin=text)
    else:
        write(f"The {name} broke: opening an issue", "create", "--title", f"The nightly's {name} is broken",
              "--label", "bug", "--label", "agent-ready", "--body-file", "-", stdin=text)


def builds(platform, sha, run):
    issue = open_issue(platform)
    if issue:
        name = PLATFORMS[platform][0]
        write(f"The {name} passes again: closing #{issue}", "close", str(issue), "--comment",
              f"The {name} passes again at {sha}: {URL}/actions/runs/{run}")


def main():
    results = json.loads(os.environ["RESULTS"])
    sha, run, number = os.environ["SHA"], os.environ["GITHUB_RUN_ID"], int(os.environ["GITHUB_RUN_NUMBER"])
    problems = 0
    for platform in PLATFORMS:
        result = results.get(platform, {}).get("result", "skipped")
        print(f"{platform}: {result}")
        if result not in (*FAILED, "success"):
            continue
        try:
            newer = newer_said(platform, number)
            if newer:
                print(f"a newer nightly has built it: {newer}")
            elif result == "success":
                builds(platform, sha, run)
            else:
                broken(platform, sha, run, number)
        except Exception as e:
            # The other platforms still get theirs.
            print(f"::error::{platform}: {e!r}")
            problems += 1
    return 1 if problems else 0


def self_test():
    step = {"name": "Tests", "conclusion": "failure", "started_at": "2026-01-02T03:04:05Z", "completed_at": "2026-01-02T03:04:07Z"}
    log = "\n".join([
        "\ufeff2026-01-02T03:04:01.0000000Z ##[error]an earlier step that was allowed to fail",
        "2026-01-02T03:04:05.0000000Z \x1b[1mrunning\x1b[0m",
        *(f"2026-01-02T03:04:06.{i:07d}Z line {i}" for i in range(200)),
        "2026-01-02T03:04:07.0000000Z test one::that_passed ... ok",
        "2026-01-02T03:04:07.0000000Z ~~~~",
        "2026-01-02T03:04:07.1000000Z ##[error]Process completed with exit code 101.",
        "2026-01-02T03:04:07.2000000Z after the error",
        "2026-01-02T03:04:09.0000000Z ##[error]a later step",
    ])
    end = log_end(log, step).splitlines()
    assert end[-1] == "##[error]Process completed with exit code 101.", end[-1]
    assert end[-2] == "~ ~ ~", "the log cannot close its own fence"
    assert "test one::that_passed ... ok" not in end
    assert len(end) == LOG_LINES and end[0] == "line 122", (len(end), end[0])
    assert log_end(log, None).endswith("a later step")
    assert log_end("", step) == ""
    job = {"id": 5, "name": "windows / build-windows", "html_url": "https://example.com/job", "conclusion": "failure", "steps": [step]}
    text = body("windows", "b" * 40, 7, job, failed_step(job), "boom", "a" * 40, True, "https://example.com/run", ["- aaaaaaa fix: it"])
    assert marker("windows") in text, "open_issue finds it by this"
    for part in ("step `Tests`", "b" * 40, "aaaaaaa]", "boom", "--ref <branch>", "- aaaaaaa fix: it"):
        assert part in text, part
    same = body("windows", "b" * 40, 7, job, step, "boom", "b" * 40, True, "https://example.com/run", [])
    assert "this same commit" in same and "/compare/" not in same
    late = body("arch", "b" * 40, 7, {**job, "conclusion": "cancelled"}, None, "", None, False, None, [])
    assert "out of time" in late and "none of the last" in late and "left no log" in late
    before = dict(os.environ)
    os.environ.update(GITHUB_EVENT_NAME="workflow_dispatch", FORCE="false")
    again = {p: run_again(p, 7, job) for p in PLATFORMS}
    os.environ["FORCE"] = "true"
    assert run_again("windows", 7, job) == "gh workflow run nightly.yml -f force=true"
    os.environ["GITHUB_EVENT_NAME"] = "push"
    assert run_again("ios", 7, job) == "gh run rerun 7 --failed"
    os.environ.clear()
    os.environ.update(before)
    assert again["windows"] == again["android"] == "gh workflow run nightly.yml", again
    assert again["arch"] == again["phone-checks"] == "gh run rerun --job 5" and again["ios"] is None, again
    # With every look-up failing the issue still opens.
    global api, write
    real, wrote = (api, write), []

    def api(path):
        if path.startswith("issues?"):
            return []
        raise OSError("no answer")

    def write(what, *args, stdin=None):
        wrote.append((args[0], stdin))

    try:
        with contextlib.redirect_stdout(io.StringIO()):
            broken("linux", "b" * 40, 7, 9)
    finally:
        api, write = real
    assert wrote[0][0] == "create" and "could not be looked up" in wrote[0][1], wrote
    # Every platform here is a job in nightly.yml, building with the workflow named beside it.
    workflows = Path(__file__).resolve().parents[2] / ".github/workflows"
    nightly = workflows.joinpath("nightly.yml").read_text()
    assert f"- name: {REPORT}\n" in nightly, "newer_said finds the step by its name"
    for platform, (_, workflow, check, _) in PLATFORMS.items():
        assert re.search(rf"^  {platform}:\n(?:    .*\n)*?    uses: \./\.github/workflows/{re.escape(workflow)}$", nightly, re.M), platform
        assert "\n  workflow_dispatch:" in workflows.joinpath(check.split()[0]).read_text(), check
    print("nightly-issues: self-test passed")


if __name__ == "__main__":
    sys.exit(self_test() if "--self-test" in sys.argv else main())
