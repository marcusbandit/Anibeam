#!/usr/bin/env bash
# Build the app inside a hard memory cap.
#
#   scripts/build.sh                 build/Anibeam-debug.apk for an emulator, Rust included
#   scripts/build.sh --kotlin        the same without building the Rust half again
#   scripts/build.sh --release       build/Anibeam.apk for a phone: minified, arm64
#   scripts/build.sh --release --abi all    the same for a phone and an emulator
#   scripts/build.sh gradle <args>   any Gradle command
#
# ANIBEAM_KEYSTORE, ANIBEAM_KEYSTORE_PASS and ANIBEAM_KEY_ALIAS pick the signing key; the
# default is ~/.android/debug.keystore.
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

native=1 release=0 args=()
while (( $# )); do
  case "$1" in
    --kotlin) native=0 ;;
    --release) release=1; args+=(--release) ;;
    --abi) args+=(--abi "${2:-}"); shift ;;
    *) echo "build.sh: unknown argument $1" >&2; exit 1 ;;
  esac
  shift
done
(( native )) && scripts/native.sh "${args[@]}"
mkdir -p build
if (( release )); then
  gradle :app:assembleRelease
  cp app/build/outputs/apk/release/app-release.apk build/Anibeam.apk
  ls -l build/Anibeam.apk
else
  gradle :app:assembleDebug
  cp app/build/outputs/apk/debug/app-debug.apk build/Anibeam-debug.apk
  ls -l build/Anibeam-debug.apk
fi
