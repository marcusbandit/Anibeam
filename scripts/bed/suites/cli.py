"""anibeam and anibeam-cli from a terminal: every command that is safe with no account, their
help, their exit codes, ctl against an open window, add, and the translation tools."""

import json
import pathlib
import time

from kit import check, expect
from kit.room import anilist_up, make_library, tidy
from kit.tools import Cli, Process, quiet

# Every proxy points at a port nobody listens on, so a command that should send nothing
# could not reach the internet if it tried.
NO_WAY_OUT = {"HTTPS_PROXY": "http://127.0.0.1:9", "HTTP_PROXY": "http://127.0.0.1:9",
              "https_proxy": "http://127.0.0.1:9", "http_proxy": "http://127.0.0.1:9", "NO_PROXY": ""}


def said(done):
    return (done.stdout + done.stderr).strip()


def table(bed, rows, soft):
    """rows: (command, exit code, expected code, words expected in the output, output)."""
    lines = []
    for cmd, code, want, words, out in rows:
        ok = code == want and all(w.lower() in out.lower() for w in words)
        lines.append(f"{'ok ' if ok else 'BAD'} {code:>3} (want {want}) {cmd}")
        if not ok:
            soft.append(f"`{cmd}` exited {code} (want {want}), missing {[w for w in words if w.lower() not in out.lower()]}:"
                        f" {out[:300]!r}")
    (bed.out / "commands.txt").write_text("\n".join(lines), encoding="utf-8")
    bed.note(f"{sum(l.startswith('ok') for l in lines)} of {len(lines)} commands as expected")


@check("cli.versions", on="linux", parts=["cli.tool"], timeout=300)
@tidy
def versions(bed):
    """anibeam-cli and the app say the same version"""
    cli = Cli(bed, bed.root())
    out = cli.run("--version", root=False).stdout.strip()
    app = bed.app.version()
    bed.note(f"anibeam-cli: {out}; anibeam: {app}")
    expect(out.split()[-1] in app, f"anibeam-cli says {out!r}, the app {app!r}")


@check("cli.anibeam", parts=["cli.anibeam"], timeout=900)
@tidy
def anibeam(bed):
    """anibeam --help, --version, its refusals, ctl against an open window and add answer as their help says"""
    soft, rows = [], []
    root = bed.root()

    def run(*args, want=0, words=(), **more):
        done = bed.app.run(*args, check=False, timeout=more.pop("timeout", 120), **more)
        rows.append((" ".join(map(str, ["anibeam", *args]))[:140], done.returncode, want, words, said(done)))
        return done

    run("--help", words=["usage: anibeam", "anibeam ctl", "anibeam serve", "--root"])
    run("-h", words=["usage: anibeam"])
    run("--version", words=[bed.build.lstrip("v")] if bed.build.startswith("v") else [])
    run("--no-such-flag", want=2, words=["unknown argument"])
    run("--shoot", "a.png", "--drive", "b.json", want=2, words=["exclusive"])
    run("serve", "--page", "library", want=2, words=["serve opens no window"])
    run("--out", str(bed.out), want=2, words=["--drive"])
    run("add", "--help", words=["anibeam add", "exit 6"])
    if bed.platform != "windows":
        run("ctl", "help", words=["anibeam ctl", "no window running exits 3"])
        run("ctl", "--root", root, "where", want=3)

        w = bed.window(root=root, name="window")
        with w:
            quiet(w)
            out = bed.out / "ctl-shot.png"
            for args, words in ((["where"], ["home"]), (["pages"], ["library", "settings"]),
                                (["go", "settings", "appearance"], []), (["where"], ["settings"]),
                                (["tree", "pair"], []), (["back"], []), (["eval", "1 + 2"], ["3"]),
                                (["wait", "true"], []), (["key", "Ctrl+K"], []), (["type", "frieren"], []),
                                (["key", "Escape"], []), (["go", "library"], []), (["where"], ["library"]), (["shot", out], [str(out.name)]),
                                (["click", "no-such-thing-anywhere"], [])):
                want = 1 if args[0] == "click" else 0
                run("ctl", "--root", root, *args, want=want, words=words)
            if not out.exists() or out.stat().st_size < 10_000:
                soft.append("ctl shot made no picture")
            # add: no source is on in a fresh install, so nothing can be fetched
            if anilist_up():
                done = run("add", "--root", root, "--dry-run", "Sousou no Frieren", want=6, timeout=300)
                try:
                    bed.note(f"add answered {json.loads(done.stdout.strip().splitlines()[-1])}"[:300])
                except (ValueError, IndexError):
                    soft.append(f"add printed no JSON: {said(done)[:300]!r}")
            else:
                bed.note("AniList is down: add was not tried")
            run("add", "--root", root, want=2)
            run("ctl", "--root", root, "quit")
        time.sleep(2)
        run("ctl", "--root", root, "where", want=3)
    table(bed, rows, soft)
    expect(not soft, "\n".join(soft))


@check("cli.tool", on="linux", parts=["cli.tool"], timeout=900)
@tidy
def tool(bed):
    """Every anibeam-cli command that needs no account answers with the right exit code, a library round trips through export and import, and usage send never sends"""
    soft, rows = [], []
    root = bed.root("one")
    cli = Cli(bed, root)

    def run(*args, want=0, words=(), env=None, timeout=300):
        done = cli.run(*args, check=False, env={**NO_WAY_OUT, **(env or {})}, timeout=timeout)
        rows.append((" ".join(map(str, ["anibeam-cli", *args]))[:140], done.returncode, want, words, said(done)))
        return done

    run("--help", words=["call", "events", "sources", "scan", "list", "show", "jobs", "import", "export",
                         "usage", "i18n", "serve"])
    for sub in ("call", "events", "sources", "scan", "list", "show", "jobs", "import", "export", "usage", "i18n",
                "serve", "usage send", "i18n new", "i18n check"):
        run(*sub.split(), "--help", words=["usage"])
    run("no-such-command", want=2)
    run("call", "NoSuchCall", want=2)
    run("call", "GetPreferences", words=["room_relay"])
    run("call", "SendUsage", want=2, words=["usage send"])
    run("sources")
    library = make_library(bed, episodes=2)
    run("call", "AddSource", "--json", json.dumps({"path": str(library)}), "--wait")
    run("scan", "--wait")
    done = run("sources", words=[str(library)])
    listed = run("list", words=["Frieren"])
    run("list", "--tab", "nonsense", want=2)
    first = (listed.stdout.split() or ["0"])[0]
    run("show", first, words=["Frieren"])
    run("show", "999999", want=1)
    run("jobs")
    run("events", "--level", "debug")

    # The library round trip, into a second root
    out = bed.work / "library.json"
    run("export", out, "--wait")
    private = bed.work / "private.json"
    run("export", private, "--private", "--wait")
    two = Cli(bed, bed.root("two"))
    done = two.run("import", out, "--wait", check=False, env=NO_WAY_OUT, timeout=300)
    rows.append(("anibeam-cli --root two import library.json --wait", done.returncode, 0, [], said(done)))
    back = two.run("list", check=False, env=NO_WAY_OUT)
    bed.note(f"the second root after the import lists: {back.stdout.strip()[:300]!r}")
    if "Frieren" not in back.stdout:
        soft.append("the library imported into a second root lists no show")
    if out.exists():
        exported = out.read_text("utf-8")
        for word in ("secrets", "access_token", "refresh_token"):
            if word in exported:
                soft.append(f"the plain export carries {word!r}")
    run("import", bed.work / "missing.json", want=1)

    # The usage log: shown and written, never sent
    run("usage", "show")
    run("usage", "export", bed.work / "usage.txt")
    if not (bed.work / "usage.txt").exists():
        soft.append("usage export wrote no file")
    run("usage", "send", want=2, words=["--yes"])
    run("usage", "clear")

    # The translation tools
    env = {}
    run("i18n", "dir", env=env)
    langs = run("i18n", "list", env=env)
    count = len([line for line in langs.stdout.splitlines() if line.strip()])
    bed.note(f"i18n list names {count} languages")
    if count < 13:
        soft.append(f"i18n list names {count} languages, the app ships 13")
    done = run("i18n", "new", "eo", "--name", "Esperanto", env=env)
    folder = pathlib.Path(run("i18n", "dir", env=env).stdout.strip())
    made = sorted(p.name for p in (folder / "eo").glob("*.ftl")) if (folder / "eo").exists() else []
    bed.note(f"i18n new eo made {made} in {folder.name}")
    if not made:
        soft.append(f"i18n new eo made no .ftl files: {said(done)[:300]!r}")
    run("i18n", "check", "eo", env=env)
    run("i18n", "check", "da", env=env)
    run("i18n", "list", env=env, words=["eo"])
    run("i18n", "check", "xx-nope", env=env, want=1)
    run("i18n", "new", "eo", env=env, want=1)

    # serve: the other commands go through it while it runs
    serve = Process([cli.exe, "--root", root, "serve"], bed.out / "cli-serve.log",
                    env={"ANIBEAM_SILENT": "1", **NO_WAY_OUT}).start()
    try:
        time.sleep(5)
        expect(serve.alive(), f"anibeam-cli serve ended at once:\n{serve.log()[-1000:]}")
        run("list", words=["Frieren"])
        second = cli.run("serve", check=False, timeout=60)
        rows.append(("anibeam-cli serve (a second)", second.returncode, 3, [], said(second)))
    finally:
        code = serve.stop()
    rows.append(("anibeam-cli serve, SIGTERM", code, 0, [], serve.log()[-300:]))
    table(bed, rows, soft)
    expect(not soft, "\n".join(soft))

