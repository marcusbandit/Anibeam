# Scripts

Developer and CI helper scripts for the repository:

- [`local-ci.sh`](local-ci.sh): runs a PR's checks locally (`fmt`, changelog, strings, no-sites, spelling, repo structure, `affected-crates`, clippy, tests, and tester build). Pass `--quick` for fast non-Cargo checks or `--no-build` to skip the desktop build.
- [`changelog-draft.sh`](changelog-draft.sh): prints commits since the last stable release for `desktop` or `phone` when curating `CHANGELOG.md`.
- [`testbed`](testbed): uses the published build on GitHub's machines and brings back pictures and a pass or fail; [`bed/`](bed/) is what runs there. See [docs/agents/testbed.md](../docs/agents/testbed.md).
- [`ci/`](ci/): individual check and release scripts shared between `local-ci.sh` and `.github/workflows/`:
  - `affected-crates.py`: computes affected crates from `cargo metadata` and validates workflow path filters (`--self-test`).
  - `check-structure.py`: verifies top-level directory cleanliness and ensures every crate and workspace is documented in `ARCHITECTURE.md`.
  - `strings-check.py` / `strings-baseline.txt`: verifies all UI strings go through `i18n/` (`--self-test`).
  - `no-site-names.sh`: enforces the no-download-sites policy across file contents and filenames.
  - `one-spelling.sh`: enforces consistent `Anibeam` casing.
  - `fences.py`: keeps child processes in `foundation::process` and HTTP clients in `net`, and third-party actions pinned to a commit.
  - `changelog-newest.sh`: ensures PRs do not edit shipped changelog headings.
  - `release-name.sh`: derives release titles from `CHANGELOG.md`.
  - `pick-jobs.sh`: which of `ci.yml`'s jobs a change needs.
  - `automerge.sh`: squash-merges eligible PRs once `ci` has passed.
  - `nightly-issues.py`: opens, updates and closes the issue for a platform whose nightly build broke (`--self-test`).
  - `rust-toolchain.sh`: installs the pinned toolchain on a runner, over a broken one if need be.
