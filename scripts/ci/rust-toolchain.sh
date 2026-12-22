#!/usr/bin/env bash
# Installs the toolchain rust-toolchain.toml pins, with any targets named as arguments.
#
#   scripts/ci/rust-toolchain.sh [TARGET...]
#
# Some runner images already hold part of the pinned toolchain: one without rustc (#674), or one
# with a clippy rustup does not track, whose files block the clippy component (#650). When the
# install trips over what is there, it is removed and installed from nothing.
set -euo pipefail
cd "$(dirname "$0")/../.."

install() { rustup toolchain install && rustup component add rustc cargo rust-std; }

if ! install; then
  channel="$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)"
  home="$(rustup show home)"
  echo "The $channel toolchain on this runner is broken, installing it again."
  rm -rf "${home:?}/toolchains/${channel:?}"-* "$home/update-hashes/$channel"-*
  install
fi
if [ $# -gt 0 ]; then rustup target add "$@"; fi
rustc --version
