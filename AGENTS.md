# AGENTS.md

Instructions for AI coding agents working in this repository. Start by reading the project's human-first docs so your work stays aligned with everyone else:

- [ARCHITECTURE.md](ARCHITECTURE.md): repo layout, crate dependency layers, routing table, and cross-cutting engineering invariants.
- [CONTRIBUTING.md](CONTRIBUTING.md): issue, branch, and commit naming, PR rules, i18n catalog rules, no-sites policy, and CI checks.
- [CONTEXT.md](CONTEXT.md): canonical domain glossary (use these exact terms and avoid the listed synonyms).
- [docs/build-from-source.md](docs/build-from-source.md): toolchain and native dependency setup.
- [docs/safety-audit.md](docs/safety-audit.md): security surface index (start here if auditing installation or runtime safety).

## Git workflow

- Never commit directly on `main`. Work on a focused branch named `<type>/<issue>-<slug>` and squash-merge via PR (`Closes #<issue>`).
- Run `scripts/local-ci.sh` locally (or `--no-build` / `--quick` while iterating) before opening a PR. Never leave `main` broken.
- A PR waits for one check, `ci`, about 10 minutes on Linux. Windows, macOS, Arch, Android and iOS are built by the nightly after the merge, so do not wait for them or add `full ci`. When the change is about one of those platforms, run its workflow on the branch first; see "Checks on GitHub" in [CONTRIBUTING.md](CONTRIBUTING.md).
- Never create releases or `android-v*` pre-releases by hand for test builds; see [docs/releasing.md](docs/releasing.md).

## Build and test commands

Cargo builds the workspace; there is no Node or Bun build step.

```bash
# Iterate on only the crate you changed:
cargo test -p anibeam-library
cargo clippy -p anibeam-library --all-targets -- -D warnings

# Full workspace checks (run before opening a PR):
scripts/local-ci.sh --no-build
cargo fmt --all --check

# Desktop shell (needs Qt 6.11+, qmake6, MpvQt, libmpv, lld):
cargo build --release -p anibeam

# Terminal CLI over the same core:
cargo build --release -p anibeam-cli
```

Never run a `--release` build just to inspect a change; use `--profile tester` or debug builds against a sandbox instead.

### Fast QML iteration without rebuilding Rust

A tester build with `dev-qml` loads QML from disk when `ANIBEAM_QML_DIR` is set, so QML-only edits need no Cargo rebuild:

```bash
cargo build --profile tester -p anibeam --features dev-qml
ANIBEAM_QML_DIR=apps/desktop/qml \
ANIBEAM_THEMES_DIR=apps/desktop/themes \
ANIBEAM_MPV_CONF=apps/desktop/mpv.conf \
  target/tester/anibeam --root /tmp/anibeam-dev
```

When updating a local `dev-qml` install folder, sync `apps/desktop/qml/`, `apps/desktop/themes/`, and `apps/desktop/mpv.conf` into it with `rsync -a --delete` and `cp`. When Rust or C++ also changed, replace the binary with `install -m755 target/tester/anibeam <dest>` (`cp` over a running binary fails with "Text file busy").

Only one Anibeam GUI instance runs at a time: a second start hands off to the running window and exits. Wait for an old instance to exit before restarting, ask before closing an installed build such as Nightly, and check the runtime log after restart for QML load errors. Always develop, test, and capture screenshots against an isolated `--root <dir>` sandbox so you never touch a user's real XDG data or existing qBittorrent setup.

### Driving the UI programmatically

- On desktop, use `anibeam ctl` instead of simulating raw mouse clicks (`anibeam ctl help`). `anibeam ctl open --root <dir> --offscreen` launches a headless sandbox window, followed by `go <page>`, `tree`, `click <words|objectName|x,y>`, `type`, `key`, `shot <file.png>`, `where`, `eval <js>`, and `quit`. See `apps/desktop/README.md` for `apps/desktop/scripts/shoot.sh`, `apps/desktop/scripts/drive.sh`, and `apps/desktop/scripts/longshot.py`.
- On Android, use `apps/android/scripts/` over `adb` (`$ANDROID_SERIAL`): `emulator.sh` starts the AVD, `run.sh` builds, installs and launches, `shot.sh <name>` takes a picture, `fold.sh fold|unfold` moves the hinge, and `adb shell input` taps and types. Every page is also drawn in the JVM in each posture (`scripts/build.sh gradle :app:testDebugUnitTest -Proborazzi.test.record=true`). See `apps/android/README.md`.

### Testing the published build in the cloud

`scripts/testbed run` takes the newest nightly, installs it the way people do on Linux, Windows, macOS, an Android emulator and an iPhone simulator, uses every part of it on GitHub's runners, and brings back pictures, logs and a pass or fail per check. `scripts/testbed drive steps.json` runs your own drive script there. Use it instead of the owner's machines. A new feature adds its line to `scripts/bed/parts.toml` and a check. The guide is [docs/agents/testbed.md](docs/agents/testbed.md).

## Usage log

The core keeps a usage log (`usage.json` in the data folder: counts of calls, pages and errors per day, nothing personal). Agents may read and export it freely with `anibeam-cli usage show` and `usage export <file>`. Before `anibeam-cli usage send --yes`, show the owner the file and get an explicit yes in that conversation, every time. A yes from an earlier conversation, or for an earlier send, does not count.

Sends land on the developer endpoints at `dev.anibeam.app` (`relay/dev/`). Read them with `scripts/dev-endpoint usage list`, `pull` and `summary`; see [docs/agents/dev-endpoint.md](docs/agents/dev-endpoint.md).

## Workflow guides for repository automation

- Issue tracking and project board state: [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)
- Incoming issue triage: [docs/agents/triage.md](docs/agents/triage.md)
- Backlog review: [docs/agents/backlog-review.md](docs/agents/backlog-review.md)
- The testbed, everything tested in the cloud: [docs/agents/testbed.md](docs/agents/testbed.md)
- Domain glossary and ADR usage: [docs/agents/domain.md](docs/agents/domain.md)
- Developer endpoints at dev.anibeam.app (usage log sends, `scripts/dev-endpoint`): [docs/agents/dev-endpoint.md](docs/agents/dev-endpoint.md)
