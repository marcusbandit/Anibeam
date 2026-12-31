#!/usr/bin/env bash
# Build the Rust half and put it where Gradle packs it, app/src/main/jniLibs/<abi>.
#
#   scripts/native.sh                    x86_64, the dev-phone profile (an emulator)
#   scripts/native.sh --release          arm64-v8a, the release profile (a phone)
#   scripts/native.sh --abi all          arm64-v8a and x86_64
#   scripts/native.sh clippy             lint what only Android compiles, and build nothing
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/scope.sh
scope 6000 "$@"

profile=dev-phone abis=() lint=0
while (( $# )); do
  case "$1" in
    clippy) lint=1 ;;
    --release) profile=release ;;
    --abi) shift; case "${1:-}" in
             all) abis=(arm64-v8a x86_64) ;;
             x86_64|arm64-v8a) abis=("$1") ;;
             *) echo "native.sh: --abi takes x86_64, arm64-v8a or all" >&2; exit 1 ;;
           esac ;;
    *) echo "native.sh: unknown argument $1" >&2; exit 1 ;;
  esac
  shift
done
if (( ${#abis[@]} == 0 )); then
  [ "$profile" = release ] && abis=(arm64-v8a) || abis=(x86_64)
fi

SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
NDK="${ANDROID_NDK_ROOT:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}"
TC="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
export ANDROID_NDK_ROOT="$NDK" ANDROID_NDK_HOME="$NDK" ANDROID_NDK="$NDK"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}"

libs=app/src/main/jniLibs
(( lint )) || rm -rf "$libs"
for abi in "${abis[@]}"; do
  case "$abi" in x86_64) triple=x86_64-linux-android ;; arm64-v8a) triple=aarch64-linux-android ;; esac
  up=$(echo "$triple" | tr 'a-z-' 'A-Z_') low=${triple//-/_}
  export "CARGO_TARGET_${up}_LINKER=$TC/${triple}26-clang"
  export "CC_${low}=$TC/${triple}26-clang" "CXX_${low}=$TC/${triple}26-clang++" "AR_${low}=$TC/llvm-ar"
  # 16 KB pages, which new phones have
  export "CARGO_TARGET_${up}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"
  command -v rustup >/dev/null && (cd rust && rustup target add "$triple" >/dev/null 2>&1 || true)
  scripts/fetch-mpv.sh "$abi"
  if (( lint )); then
    (cd rust && cargo clippy --locked --lib --target "$triple" -- -D warnings)
    continue
  fi
  # Only the emulator's build reaches the machine it runs on (10.0.2.2) in plain HTTP.
  features=()
  [ "$profile" != release ] && [ "$abi" = x86_64 ] && features=(--features emulator)
  echo "native.sh: $abi, $profile ${features[*]}"
  (cd rust && cargo build --locked --lib --profile "$profile" --target "$triple" "${features[@]}")
  mkdir -p "$libs/$abi"
  cp "${CARGO_TARGET_DIR:-rust/target}/$triple/$profile/libanibeam.so" "$libs/$abi/"
  # The player's libmpv and ffmpeg, which libanibeam.so links (scripts/fetch-mpv.sh)
  cp vendor/mpv/"$abi"/*.so "$libs/$abi/"
done
(( lint )) || ls -l "$libs"/*
