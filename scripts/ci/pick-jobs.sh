#!/usr/bin/env bash
# Which of ci.yml's jobs a change needs, as the lines ci.yml puts in $GITHUB_OUTPUT.
#
#   scripts/ci/pick-jobs.sh BASE        what changed from BASE to HEAD
#   scripts/ci/pick-jobs.sh --self-test the cases at the bottom of this file
#
#   EVERYTHING=true   check every crate instead of the ones the change reaches (main, a run by
#                     hand, a pull request stacked on another branch)
#
# Prints:
#   args=      what local-ci.sh is given to pick the same crates again
#   crates=    true when a crate, or a test target by itself, has something to check
#   desktop=   true when the change reaches the Qt shell
#   phone=   the iPhone app's checks on Linux (apps/phone, phone.yml)
#   kotlin=  the Android app's checks (apps/android and the desktop's problem.rs, kotlin.yml)
#   ios=, site=
#
# The phone apps' checks run only for their own files: a change in the core or the shared crates
# that breaks one shows in nightly.yml's APK and IPA builds after the merge, and clippy over the
# core's phone features (local-ci.sh) catches the likeliest of those before it.
set -euo pipefail
cd "$(dirname "$0")/../.."

# The files on stdin, one a line, to the phone, kotlin, ios and site lines.
areas() {
  local f phone=false kotlin=false ios=false site=false
  while IFS= read -r f; do
    case "$f" in
      # The AltStore source on the site is written from these two (site/tools/altstore.py).
      apps/phone/ios/project.yml | apps/phone/ios/Info.plist) ios=true site=true ;;
      # The rest of what only the iPhone build reads; automerge.sh's ONLY lists these and the two
      # above, but not the workflow.
      apps/phone/ios/* | apps/phone/scripts/*ios* | .github/workflows/ios.yml) ios=true ;;
      apps/phone/src/ios.rs | apps/phone/src/*/ios.rs | apps/phone/src/ios/* | apps/phone/src/*/ios/*) ios=true ;;
      apps/phone/src/metal.rs | apps/phone/src/*/metal.rs | apps/phone/src/metal/* | apps/phone/src/*/metal/*) ios=true ;;
      # Both phone apps compile the phone's patch notes in, and build as the version beside them.
      apps/android/CHANGELOG.md) phone=true kotlin=true site=true ;;
      apps/android/rust/Cargo.toml) phone=true kotlin=true ;;
      apps/desktop/CHANGELOG.md) site=true ;;
      apps/phone/*.md | apps/android/*.md) ;;
      # The Android app compiles this one file of the desktop's (apps/android/rust/src/lib.rs)
      apps/desktop/src/problem.rs) kotlin=true ;;
      apps/android/* | .github/workflows/kotlin.yml | .github/workflows/android-apk.yml) kotlin=true ;;
      apps/phone/* | .github/workflows/phone.yml) phone=true ;;
      # A new toolchain brings new lints, and the iPhone's own files are read by its clippy alone.
      rust-toolchain.toml) phone=true kotlin=true ios=true ;;
      site/* | assets/logo/* | .github/workflows/site.yml) site=true ;;
    esac
  done
  printf 'phone=%s\nkotlin=%s\nios=%s\nsite=%s\n' "$phone" "$kotlin" "$ios" "$site"
}

self_test() {
  local failed=0 want files got
  while IFS='|' read -r want files; do
    [ -n "$want" ] || continue
    got="$(tr ' ' '\n' <<<"$files" | areas | sed -n 's/=true$//p' | paste -sd, -)"
    if [ "${got:-none}" != "$want" ]; then
      echo "pick-jobs.sh: [$files] gave ${got:-none}, not $want" >&2
      failed=1
    fi
  done <<'CASES'
none|crates/core/src/core.rs apps/desktop/qml/Main.qml docs/a.md README.md
phone|apps/phone/src/main.rs
phone|apps/phone/ui/pages/find.slint crates/core/src/core.rs
phone|apps/phone/Cargo.lock
phone,kotlin,ios|rust-toolchain.toml
ios,site|apps/phone/ios/project.yml
ios,site|apps/phone/ios/Info.plist
ios|apps/phone/ios/cargo.sh
ios|apps/phone/src/platform/ios.rs
ios|apps/phone/src/player/metal/view.rs
ios|apps/phone/scripts/build-ios.sh
phone,ios|apps/phone/src/platform/ios.rs apps/phone/src/platform/other.rs
site|site/index.html
site|apps/desktop/CHANGELOG.md
phone,kotlin,site|apps/android/CHANGELOG.md
phone,kotlin|apps/android/rust/Cargo.toml
phone|.github/workflows/phone.yml
none|apps/phone/README.md
kotlin|apps/android/app/src/main/AndroidManifest.xml apps/android/README.md
kotlin|apps/android/rust/src/lib.rs
kotlin|apps/desktop/src/problem.rs
CASES
  return $failed
}

if [ "${1:-}" = --self-test ]; then
  self_test
  exit
fi

base="${1:?pick-jobs: name the revision to compare with}"
if [ "${EVERYTHING:-false}" = true ]; then args=--all; else args="--base $base"; fi
picked="$(mktemp)"
trap 'rm -f "$picked"' EXIT
# shellcheck disable=SC2086 # two words on purpose
python3 scripts/ci/affected-crates.py $args --output "$picked" >/dev/null
crates=" $(sed -n 's/^crates=//p' "$picked") "
rest="${crates/ anibeam / }"
tests="$(sed -n 's/^tests=//p' "$picked")"
lock="$(sed -n 's/^lock=//p' "$picked")"
echo "args=$args"
if [ -n "${rest// /}$tests" ] || [ "$lock" = true ]; then echo crates=true; else echo crates=false; fi
if [ "$rest" != "$crates" ]; then echo desktop=true; else echo desktop=false; fi
git diff --name-only --no-renames "$base" HEAD | areas
