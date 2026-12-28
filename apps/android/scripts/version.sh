#!/usr/bin/env bash
# The version this build ships as, as Gradle properties: name and code.
#
# The version is rust/Cargo.toml's unless CI says what it ships the build as in
# ANIBEAM_RELEASE_VERSION: 2.7.0 for a stable release, 2.7.0-nightly.20270113.41 for a nightly,
# 2.7.0-pr.280.3 for a pull request's test build. Android installs an update only over a lower
# code, so the code follows the train: a local build of a version first, then a test build,
# then its nightlies by run number, then the stable release. A test build sits below every
# nightly, so it installs over a stable release and is replaced by the next one.
#   2.7.0 local 307000000   2.7.0-pr.280.3 307000001   2.7.0-nightly.<day>.41 307000041
#   2.7.0 stable 307009999
# Every code starts from 100000000. The Compose app's first four nightlies went out numbered
# 3.0.0, with codes from 300000416 to 300000433, and 2.7.0 has to install over them.
set -euo pipefail
cd "$(dirname "$0")/.."
crate=$(sed -n '0,/^version = "\(.*\)"/s//\1/p' rust/Cargo.toml)
name="${ANIBEAM_RELEASE_VERSION:-$crate}"
base="${name%%-*}"
if [ "$base" != "$crate" ]; then
  echo "version.sh: ANIBEAM_RELEASE_VERSION $name is not a build of $crate (rust/Cargo.toml)." >&2
  exit 1
fi
case "$name" in
  "$base") step=$([ -n "${ANIBEAM_RELEASE_VERSION:-}" ] && echo 9999 || echo 0) ;;
  "$base"-nightly.*.*) step="${name##*.}"; [[ "$step" =~ ^[1-9][0-9]*$ ]] || step=99999
    if [ "$step" = 1 ]; then
      echo "version.sh: $name: a nightly's run number must be above 1, which a test build's code takes." >&2
      exit 1
    fi ;;
  "$base"-pr.*.*) step=1 ;;
  *) echo "version.sh: $name is neither a stable version, a nightly nor a test build." >&2; exit 1 ;;
esac
IFS=. read -r major minor patch <<<"$base"
# Google Play takes no code above 2100000000, which major 19 stays under.
if (( major > 19 || minor > 99 || patch > 99 || step > 9999 )); then
  echo "version.sh: $name does not fit the versionCode scheme." >&2
  exit 1
fi
echo "-Panibeam.versionName=$name"
echo "-Panibeam.versionCode=$(( 100000000 + ((major * 100 + minor) * 100 + patch) * 10000 + step ))"
