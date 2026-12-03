#!/usr/bin/env bash
# usage: publish.sh <version>          e.g. publish.sh 2.1.0
# Points the AUR's anibeam (built from the v<version> tag) and anibeam-bin (the release's
# Anibeam-<version>-linux-x86_64.tar.zst) at that version and pushes both, so the two never
# drift apart. Run it after the GitHub release is published: the tag's tarball and the release
# asset have to exist for their checksums. Needs an AUR account whose SSH key ~/.ssh/config
# hands to aur.archlinux.org.
#   AUR_DRY_RUN=1   do everything but the push, and print each commit
#   AUR_NO_IDS=1    publish anibeam without the release's app ids
#   AUR_IDS_FILE    where those ids are, ~/.config/anibeam-release/aur.env by default
#
# The repo holds no app ids, so anibeam's PKGBUILD leaves them empty and this fills them into
# the published copy, from a file with ANIBEAM_DISCORD_CLIENT_ID, ANIBEAM_ANILIST_CLIENT_ID and
# ANIBEAM_MAL_CLIENT_ID lines. That copy is public: anyone can read the ids on the AUR. Only that
# file is read, never the environment or .env.local, so no id is published by accident.
#
# Each PKGBUILD comes from the tag being published, not from this checkout, so the recipe
# matches the source it builds: a hotfix of an older version gets that version's package().
# A tag from before anibeam-bin existed (#235) has no anibeam-bin PKGBUILD, and only anibeam
# is published. Both packages are prepared, checksums and all, before either is pushed, so a
# missing release asset stops the run with the AUR untouched.
set -euo pipefail

version="${1:?usage: publish.sh <version>}"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
tag="v$version"
ids_file="${AUR_IDS_FILE:-${XDG_CONFIG_HOME:-$HOME/.config}/anibeam-release/aur.env}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

git -C "$repo" fetch -q origin tag "$tag" 2> /dev/null || true
git -C "$repo" rev-parse -q --verify "refs/tags/$tag^{commit}" > /dev/null \
  || { echo "publish.sh: no tag $tag; publish after the release is out" >&2; exit 1; }

# fill_id <PKGBUILD> <name> <pattern>: the ids file's ANIBEAM_<NAME>_CLIENT_ID, in the PKGBUILD's
# empty _<name>_client_id. The value itself is never printed.
fill_id() {
  local var="ANIBEAM_${2^^}_CLIENT_ID" id
  # Read as a line, never run as shell: a slip in the file must not print an id
  id="$(sed -nE "s/^[[:space:]]*(export )?$var=//p" "$ids_file" | tail -n 1 | tr -d "\"'[:space:]")"
  if [[ ! "$id" =~ ^$3$ ]]; then
    echo "publish.sh: $var in $ids_file is missing or not an id of that kind" >&2
    return 1
  fi
  sed -i "s/^_$2_client_id=\$/_$2_client_id=$id/" "$1"
  if ! grep -qx "_$2_client_id=$id" "$1"; then
    echo "publish.sh: the PKGBUILD has no empty _$2_client_id= line to fill" >&2
    return 1
  fi
}

# fill_ids <PKGBUILD>: the release's app ids. A PKGBUILD that names none (anibeam-bin, or a tag
# from before #1164) stays as it is.
fill_ids() {
  grep -q '^_discord_client_id=' "$1" || return 0
  if [ -n "${AUR_NO_IDS:-}" ]; then
    echo "publish.sh: AUR_NO_IDS is set; this build has no Discord presence or one-click sign-in"
    return 0
  fi
  if [ ! -f "$ids_file" ]; then
    echo "publish.sh: no $ids_file with the app ids to publish (see the top of this script);" \
      "AUR_NO_IDS=1 publishes without them" >&2
    return 1
  fi
  fill_id "$1" discord '[0-9]{17,20}' && fill_id "$1" anilist '[0-9]{1,7}' \
    && fill_id "$1" mal '[0-9a-f]{32}'
}

# prepare <package>: that tag's PKGBUILD at this version with the source's real checksum and
# its .SRCINFO, in $work/<package>. Returns 1 when the tag has no PKGBUILD for it and 2 when a
# step fails. Chained by hand: set -e does not hold inside a function its caller tests.
prepare() {
  local name="$1" dir="$work/$1"
  mkdir -p "$dir"
  git -C "$repo" show "$tag:apps/desktop/packaging/aur/$name/PKGBUILD" > "$dir/PKGBUILD" 2> /dev/null \
    || git -C "$repo" show "$tag:apps/linux/packaging/aur/$name/PKGBUILD" > "$dir/PKGBUILD" 2> /dev/null \
    || return 1
  if ! { sed -i -e "s/^pkgver=.*/pkgver=$version/" -e "s/^pkgrel=.*/pkgrel=1/" "$dir/PKGBUILD" \
    && fill_ids "$dir/PKGBUILD" \
    && (cd "$dir" && updpkgsums && makepkg --printsrcinfo > .SRCINFO) \
    && grep -E '^\s*(pkgver|sha256sums) =' "$dir/.SRCINFO"; }; then
    echo "publish.sh: could not prepare $name $version" >&2
    return 2
  fi
}

# bump_rel <dir>: a version the AUR already has, published again with a changed PKGBUILD (other
# ids, say), takes the next pkgrel, or nobody who installed it is offered the change.
bump_rel() {
  local dir="$1" rel
  grep -qx "pkgver=$version" "$dir/aur/PKGBUILD" 2> /dev/null || return 0
  rel="$(sed -n 's/^pkgrel=//p' "$dir/aur/PKGBUILD")"
  sed -i "s/^pkgrel=.*/pkgrel=$rel/" "$dir/PKGBUILD"
  cmp -s "$dir/PKGBUILD" "$dir/aur/PKGBUILD" || sed -i "s/^pkgrel=.*/pkgrel=$((rel + 1))/" "$dir/PKGBUILD"
  (cd "$dir" && makepkg --printsrcinfo > .SRCINFO)
}

# push <package>: the prepared files, committed to the package's AUR repo and pushed.
push() {
  local name="$1" dir="$work/$1"
  git clone -q "ssh://aur@aur.archlinux.org/$name.git" "$dir/aur"
  bump_rel "$dir"
  cp "$dir/PKGBUILD" "$dir/.SRCINFO" "$dir/aur/"
  git -C "$dir/aur" add PKGBUILD .SRCINFO
  if git -C "$dir/aur" diff --cached --quiet; then
    echo "$name $version is already on the AUR"
    return 0
  fi
  git -C "$dir/aur" commit -q -m "$name $version"
  if [ -n "${AUR_DRY_RUN:-}" ]; then
    git -C "$dir/aur" show --stat HEAD
    return 0
  fi
  git -C "$dir/aur" push -q origin HEAD:master
  echo "https://aur.archlinux.org/packages/$name"
}

packages=(anibeam)
rc=0; prepare anibeam || rc=$?
[ "$rc" = 0 ] || { [ "$rc" = 1 ] && echo "publish.sh: $tag has no anibeam PKGBUILD" >&2; exit 1; }
rc=0; prepare anibeam-bin || rc=$?
case "$rc" in
  0) packages+=(anibeam-bin) ;;
  1) echo "publish.sh: $tag predates anibeam-bin; publishing anibeam only" ;;
  *) exit 1 ;;
esac
for name in "${packages[@]}"; do push "$name"; done
