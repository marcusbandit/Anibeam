# The testbed

Takes a build people download and uses all of it, on GitHub's own machines: Linux, Windows, macOS, an Android emulator and an iPhone simulator. It brings back pictures, logs and a pass or fail for every check. Nothing runs on your machine but `gh`, and it costs nothing: the repository is public.

```bash
scripts/testbed run                            # everything, against the newest nightly
scripts/testbed run library player             # two suites
scripts/testbed run pages.empty --on windows   # one check on one platform
scripts/testbed run --build v2.6.0             # another release, the desktop's or the phone's (android-v2.7.0)
scripts/testbed run --build 52209206938 --on windows   # a branch: the run of windows.yml that built it
scripts/testbed drive steps.json --on linux    # your own drive script, on invented shows
scripts/testbed list                           # every check there is
```

`run` waits for the end, puts everything in `testbed-<run>/` and exits 0 only when nothing failed. Open `index.html` there for every picture, or read `report.md`. `--no-wait` leaves at once and `scripts/testbed get <run>` fetches it later. One suite takes two to ten minutes.

It runs when somebody asks. It is no pull request's check, and must not become one (#1848).

To try a fix before a Nightly has it, build the branch with `gh workflow run linux.yml --ref <branch>` (or `windows.yml`, `macos.yml`) and give `--build` that run's number, with `--on` the same platform.

## Reading a result

- **passed**: the check used the app and saw what it should.
- **failed**: Anibeam did something wrong, or the check itself is broken. Look at the picture and the log in the check's folder before you believe either.
- **could not run here**: a provider was down or the runner lacks something. It says nothing about Anibeam and never counts as passed. Run it again.

`scripts/bed/parts.toml` lists every part of Anibeam. A run of everything fails while a part has no check. What no machine in the cloud can check is under `not_here` with the reason.

## Looking for yourself

`scripts/testbed drive` is the quick way: a JSON list of the steps in the header of `apps/desktop/qml/dev/Driver.qml` (`click`, `key`, `type`, `page`, `shot`, `eval`, `until`). It runs in a window whose library holds a few invented shows, matched on AniList. `eval` reaches any core call: `Door.call("GetTrackers", {})`. What each `eval` gave is in the check's notes.

```json
[{"page": "settings", "props": {"tab": "appearance"}, "shot": "appearance"},
 {"click": "mode-light"},
 {"wait": 500},
 {"shot": "light"}]
```

## Adding a check

A new feature adds a line to `scripts/bed/parts.toml` and a check that covers it. A check is a function in `scripts/bed/suites/<suite>.py`:

```python
from kit import call, check, expect, jobs_done

@check("library.rename", on=("linux", "macos", "windows"), parts=["library.watch"])
def rename(bed):
    """A renamed episode keeps its history"""        # what works when this passes
    lib = bed.library()                             # folders of real little clips
    bed.drive([...], root=bed.root(), name="one")   # drive steps in an offscreen window
    expect(ok, "what went wrong, with the numbers")
```

- `bed.drive(steps, root=...)` runs steps in a window of its own and returns `.values` (each eval), `.shots`, `.warnings` (QML errors and panics) and `.log`. It works on every desktop.
- `with bed.window(root=...) as w:` keeps a window open, for a check with two of them: `w.call("ListSources")`, `w.run(steps)`, `w.shot("name")`, `w.kill()`. Not on Windows.
- `raise Blocked("why")` when the check could not run and that is not Anibeam's doing.
- `bed.files` is the folder with the release's files, `bed.build` its tag, `bed.tools` holds `anibeam-cli` and `anibeam-relay` of the same commit on Linux.
- `bed.note("...")` puts a measured fact in the report.

A check proves what a person would see. Assert on the outcome (the file is in the trash, the count went up), take a picture, and never pass on "it did not crash" alone.

Everything is invented: made-up names, `example.com`, clips made by ffmpeg. No account, token or secret goes near it, and no download site is named (`scripts/ci/no-site-names.sh`). Services Anibeam talks to are either the public ones with nobody signed in, or stand-ins in `scripts/bed/kit/`.

Try a check from its branch before it is merged: push, then `scripts/testbed run <suite> --ref <branch>`. The suites come from the branch and the app from the release.

## Tab completion

From the checkout you keep:

```bash
ln -sfn "$PWD/scripts/testbed" ~/.local/bin/testbed
ln -sfn "$PWD/scripts/completions/_testbed" ~/.local/share/zsh/site-functions/_testbed
ln -sfn "$PWD/scripts/completions/testbed.bash" ~/.local/share/bash-completion/completions/testbed
```
