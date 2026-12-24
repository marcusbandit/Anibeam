#!/usr/bin/env bash
# Build the app inside a hard memory cap.
#
#   scripts/build.sh                 build/Anibeam-debug.apk for an emulator, Rust included
#   scripts/build.sh --kotlin        the same without building the Rust half again
#   scripts/build.sh --release       build/Anibeam.apk for a phone: minified, arm64
#   scripts/build.sh --release --abi all    the same for a phone and an emulator
#   scripts/build.sh --dist          what a release ships: --release --abi all, then
#                                    dist/Anibeam-<versionName>.apk
#   scripts/build.sh --bundle        the App Bundle for Google Play, build/Anibeam-release.aab:
#                                    the Play flavor (no update check of its own), arm64-v8a
#                                    and x86_64; with --dist also dist/Anibeam-<versionName>.aab
#   scripts/build.sh gradle <args>   any Gradle command
#
# The version is rust/Cargo.toml's unless CI says what the build ships as in
# ANIBEAM_RELEASE_VERSION (scripts/version.sh). ANIBEAM_KEYSTORE, ANIBEAM_KEYSTORE_PASS and
# ANIBEAM_KEY_ALIAS pick the signing key; the default is ~/.android/debug.keystore. The names
# in dist/ are the ones the update check of every installed Anibeam looks for on a release
# (crates/core/src/update.rs, newest_phone_on): change them and phones stop updating.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/scope.sh
scope 6000 "$@"

export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk}"
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
mapfile -t version < <(scripts/version.sh)
(( ${#version[@]} == 2 )) || exit 1
gradle() { ./gradlew --no-daemon --console=plain "${version[@]}" "$@"; }

if [ "${1:-}" = gradle ]; then shift; gradle "$@"; exit; fi

native=1 release=0 dist=0 bundle=0 abi=()
while (( $# )); do
  case "$1" in
    --kotlin) native=0 ;;
    --release) release=1 ;;
    --dist) dist=1 release=1 abi=(--abi all) ;;
    --bundle) bundle=1 release=1 abi=(--abi all) ;;
    --abi) abi=(--abi "${2:-}"); shift ;;
    *) echo "build.sh: unknown argument $1" >&2; exit 1 ;;
  esac
  shift
done
args=("${abi[@]}")
(( release )) && args+=(--release)
(( native )) && scripts/native.sh "${args[@]}"
mkdir -p build
name="${version[0]#-Panibeam.versionName=}"
# What's new reads CHANGELOG.md into the app: a build that ships carries its own version's notes.
if (( dist || bundle )); then
  notes=$(sed -n 's/^## \([^ ]*\).*/\1/p' CHANGELOG.md | head -1)
  if [ "$notes" != "${name%%-*}" ]; then
    echo "build.sh: the newest heading in CHANGELOG.md is ${notes:-missing}, but the version is ${name%%-*}. Add its notes first." >&2
    exit 1
  fi
fi
# A phone runs arm64 only: a file without it installs and dies on launch.
arm64() {
  if ! unzip -l "$1" "$2lib/arm64-v8a/libanibeam.so" > /dev/null 2>&1; then
    echo "build.sh: $1 has no arm64-v8a code; refusing to put it in dist/" >&2
    exit 1
  fi
}
if (( bundle )); then
  gradle -Panibeam.play=true :app:bundleRelease
  cp app/build/outputs/bundle/release/app-release.aab build/Anibeam-release.aab
  ls -l build/Anibeam-release.aab
  if (( dist )); then
    arm64 build/Anibeam-release.aab base/
    mkdir -p dist
    cp build/Anibeam-release.aab "dist/Anibeam-$name.aab"
    echo "build.sh: dist/Anibeam-$name.aab"
  fi
elif (( release )); then
  gradle :app:assembleRelease
  cp app/build/outputs/apk/release/app-release.apk build/Anibeam.apk
  ls -l build/Anibeam.apk
  if (( dist )); then
    arm64 build/Anibeam.apk ""
    mkdir -p dist
    cp build/Anibeam.apk "dist/Anibeam-$name.apk"
    echo "build.sh: dist/Anibeam-$name.apk"
  fi
else
  gradle :app:assembleDebug
  cp app/build/outputs/apk/debug/app-debug.apk build/Anibeam-debug.apk
  ls -l build/Anibeam-debug.apk
fi
