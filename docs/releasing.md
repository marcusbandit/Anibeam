# Releases and automation

Maintainer reference for how Anibeam builds, promotes, and publishes releases. For everyday PRs and local development, see [CONTRIBUTING.md](../CONTRIBUTING.md).

## Release tracks

Every build ships from `main`. The version string identifies its update track:

| Build | Version | Comes from | Who gets it |
| --- | --- | --- | --- |
| Stable | `2.5.0` | Release workflow, promoting a nightly | Everyone; the `Latest` GitHub release |
| Nightly | `2.5.0-nightly.20261102.40` | Merge to `main` builds it; `nightly.yml` publishes it | Users on the Nightly track in Settings |
| PR test build | `2.5.0-pr.280.3` | `pr-build.yml` via the `test build` label | Anyone testing a PR from its comment links |
| Phone stable | `android-v2.4.3` | Release workflow (`app=phone`), promoting a phone nightly | Phone app users |
| Phone nightly | `android-v2.4.3-nightly.20261113.41` | Merge to `main` builds it; `nightly.yml` publishes it | Phone nightly testers |

The workspace version in `Cargo.toml` is always the next stable version. The phone carries its own `version` in `apps/phone/Cargo.toml`, and its APK `versionCode` is derived from it (`apps/phone/scripts/build.sh`) so nightlies and stable releases upgrade cleanly in order without manual bumps.

Builds outside CI (local checkouts, AUR source builds) derive their display version from `git describe` (`2.4.0.r12.gabc1234`) and compare as the workspace version for update checks.

## Website What's new pages

[anibeam.app/whats-new](https://anibeam.app/whats-new/) is generated directly from `apps/desktop/CHANGELOG.md` and `apps/phone/CHANGELOG.md` via `site/whats-new.py`. `site.yml`, `nightly.yml`, and `release.yml` deploy updates automatically; never edit generated pages by hand.

## Nightlies

Every merge to `main` builds whichever apps changed since their last nightly and retains the artifacts on the workflow run. Running `nightly.yml` from the Actions tab publishes the newest build as a pre-release (or builds `main` first if none exists yet or `force` is ticked), keeping the 10 newest nightlies.

Pull requests are checked on Linux only, so this build is where a break on another platform shows. Linux, Windows and macOS go out in one release, and the updater and the download page expect every file on it, so while one of them fails to build no desktop nightly is published and everyone stays on the last one. The phone's nightly waits for the APK only; without an IPA, iPhones stay on the last nightly that had one. Arch and the phone's tests hold nothing back.

A build that fails opens an `agent-ready` issue, "The nightly's Windows build is broken", with the job, the commit, the last commit that passed and the end of the log (`scripts/ci/nightly-issues.py`). The next failure rewrites it, and the first build that passes closes it. When the log shows a failed download rather than the code, run the command the issue names. It is `gh run rerun <run> --failed` after a merge, but never for a nightly started by hand: that would publish it under its old number and commit.

A desktop build runs the Rust tests only for what changed since the newest build of `main` that succeeded (`scripts/ci/desktop-tests.sh`, #1594). When only `apps/desktop/qml/` and `apps/desktop/mpv.conf` changed it runs none: the build still compiles the QML into the shell and the smoke tests open it on every platform. When the themes changed as well it runs the shell's tests, which parse them. Anything else, a forced build, a release and a `test build` run them all.

Phone APK and IPA artifacts publish as `android-v*-nightly.*` pre-releases when phone or core files changed. Publishing uses the `NIGHTLY_TOKEN` secret (a fine-grained token with Contents and Workflows write permissions) so tags succeed even after workflow edits.

## PR test builds

Add the `test build` label to a PR to publish installers on the `pr-builds` pre-release with download links commented on the PR. Every push rebuilds them; closing the PR or removing the label cleans them up.

## Cutting a stable release

### Desktop

1. Curate the user-facing notes under the newest heading in `apps/desktop/CHANGELOG.md` (use `scripts/changelog-draft.sh desktop` to review commits since the last stable tag).
2. Run the Release workflow (`release.yml`) on `main` from the Actions tab. It promotes the newest nightly commit (so what ships has already been tested), waits for approval in the `release` environment, builds all desktop targets, publishes the release, and commits the next minor version and changelog heading to `main`. If a workflow file changed on `main` since the last nightly, trigger a forced Nightly first so the commit can be tagged.
3. Update the AUR packages, the Homebrew cask, the Scoop bucket, winget and Chocolatey:
   ```bash
   apps/desktop/packaging/aur/publish.sh <version>
   apps/desktop/packaging/brew/bump.sh <version>
   apps/desktop/packaging/scoop/bump.sh <version>
   apps/desktop/packaging/winget/publish.sh <version> --submit
   apps/desktop/packaging/choco/publish.sh <version> --push
   ```
   The cask and the bucket (`bucket/anibeam.json`) live in this repo, so their change goes up as a PR. winget opens a PR to microsoft/winget-pkgs from your fork, and Chocolatey reads its API key from `~/.config/anibeam-release/choco.env`; both are checked by their moderators before `winget install MarcusRosado.Anibeam` and `choco install anibeam` find the new version. `install.ps1` on the site needs nothing: it always fetches the newest release.
   The AUR's `anibeam` is compiled on the user's machine, where CI's secrets do not exist, and the repo holds no app ids. `publish.sh` fills the Discord, AniList and MyAnimeList client ids into the published PKGBUILD from `~/.config/anibeam-release/aur.env` (the same names as in `.env.example`, the same values as CI's secrets) and refuses to publish without them. Anyone can read the published ids on the AUR; `AUR_NO_IDS=1` publishes without them.

### Phone

1. Curate notes under the newest heading in `apps/phone/CHANGELOG.md` (`scripts/changelog-draft.sh phone`).
2. Run Release (`release.yml`) with `app=phone`. It promotes the newest phone nightly to `android-v<version>` (never marking it as `Latest`, which stays desktop's for the site and `install.sh`) and bumps `apps/phone/Cargo.toml` and `apps/phone/CHANGELOG.md`.

Every released Android APK is signed with `ANIBEAM_ANDROID_KEYSTORE` (base64 keystore secret) so updates install cleanly over prior builds. Never publish phone builds by hand.

## Hotfixes

When a shipped desktop release needs a patch:

1. Create a release branch from its tag:
   ```bash
   git push origin v2.5.0^{commit}:refs/heads/release/2.5
   ```
2. Land the fix on `main` first via a normal PR, then cherry-pick it (`git cherry-pick -x`) in a PR targeting `release/2.5`, bumping the version to `2.5.1` and adding a short entry to that branch's changelog (`apps/desktop/CHANGELOG.md`, or `apps/linux/CHANGELOG.md` on release branches cut before `2.6.0`).
3. Tag and push: `git tag v2.5.1 origin/release/2.5 && git push origin v2.5.1`. Never merge the release branch back into `main`.

## Automerge workflow

A maintainer's PR labelled `automerge` is squash-merged by `.github/workflows/automerge.yml` (`scripts/ci/automerge.sh`) as soon as its `ci` check passes, when it is ready for review, targets `main` and has no conflict. No other check holds it, and no platform build runs first. The old `full ci` label does nothing any more.

If `ci` fails, the PR stays open until a follow-up commit turns it green. Removing `automerge` pauses automatic merging. PRs by the contributors in the `IOS_AUTOMERGE_AUTHORS` repository variable merge without the label when they change only macOS and iOS files.

The merge uses the `NIGHTLY_TOKEN` secret (Contents and Workflows write) when configured so `main`'s push workflows run on the merge commit and PRs modifying `.github/workflows/` can merge. Without `NIGHTLY_TOKEN`, GitHub's default workflow token cannot merge a PR that changes `.github/workflows/` (such a PR stays open until merged manually) and does not trigger `main`'s push workflows.
