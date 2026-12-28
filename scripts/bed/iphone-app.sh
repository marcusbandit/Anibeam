#!/usr/bin/env bash
# The iPhone app for the simulator, built from the commit the release was built from: no
# release carries a simulator build. The workflow keeps the result by commit, so only the
# first run of a build waits the half hour.
#   usage: iphone-app.sh OUT   (needs $SHA and $PHONE)
set -euo pipefail
out="$1"
if [ -d "$out/Anibeam.app" ]; then
  echo "iphone-app.sh: kept from an earlier run of $SHA"
  exit 0
fi
src="${RUNNER_TEMP:-/tmp}/bed-src"
git fetch -q --depth 1 origin "$SHA"
git worktree add -f --detach "$src" FETCH_HEAD
xcode="$(ls -d /Applications/Xcode_26*.app 2> /dev/null | sort -V | tail -1)"
[ -n "$xcode" ] && sudo xcode-select -s "$xcode"
command -v xcodegen > /dev/null || brew install --quiet xcodegen
(cd "$src" && scripts/ci/rust-toolchain.sh aarch64-apple-ios-sim)
(cd "$src/apps/phone" && ANIBEAM_NIGHTLY=1 ANIBEAM_RELEASE_VERSION="${PHONE#android-v}" scripts/build-ios.sh)
mkdir -p "$out"
ditto "$src/apps/phone/build/ios/Build/Products/Debug-iphonesimulator/Anibeam.app" "$out/Anibeam.app"
git worktree remove --force "$src"
