#!/usr/bin/env bash
# Prints commits merged since the last stable release for one app, as raw material when
# curating its entry in CHANGELOG.md before shipping.
#
#   scripts/changelog-draft.sh desktop
#   scripts/changelog-draft.sh phone
#   scripts/changelog-draft.sh desktop v2.4.0
set -euo pipefail
app="${1:-desktop}"
since="${2:-}"

case "$app" in
  desktop)
    pattern='v[0-9]*.[0-9]*.[0-9]*'
    # Include pre-move paths so commits merged between the last stable tag and the move stay visible.
    paths=(
      crates i18n apps/desktop apps/cli
      contract foundation net library releases metadata trackers downloads playback host core host-api room recs
      apps/linux
    )
    ;;
  phone)
    pattern='android-v[0-9]*.[0-9]*.[0-9]*'
    paths=(
      apps/phone crates i18n
      apps/android apps/desktop/src/problem.rs
      contract foundation net library releases metadata trackers downloads playback host core host-api room recs
    )
    ;;
  *)
    echo "usage: changelog-draft.sh [desktop|phone] [since-tag]" >&2
    exit 1
    ;;
esac

if [ -z "$since" ]; then
  since="$(git tag -l "$pattern" --sort=-v:refname | grep -v -- '-nightly\.' | grep -v -- '-pr\.' | head -n1 || true)"
fi

if [ -n "$since" ]; then
  echo "# Commits for $app since $since"
  range="$since..HEAD"
else
  echo "# Commits for $app (no previous stable tag found)"
  range="HEAD"
fi
echo
git log --no-merges --pretty=format:'%h %s' "$range" -- "${paths[@]}"
echo
