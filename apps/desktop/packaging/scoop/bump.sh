#!/usr/bin/env bash
# usage: bump.sh <version>          e.g. bump.sh 2.6.0
# Points bucket/anibeam.json, the Scoop bucket that is this repo
# (scoop bucket add anibeam https://github.com/marcusbandit/Anibeam), at the v<version> release's
# portable zip. Run it after the GitHub release is published: the zip has to be downloadable for
# its checksum. The change then goes up on a branch and a PR like any other.
set -euo pipefail

version="${1:?usage: bump.sh <version>}"
root="$(cd "$(dirname "$0")/../../../.." && pwd)"
manifest="$root/bucket/anibeam.json"
url="https://github.com/marcusbandit/Anibeam/releases/download/v$version/Anibeam-$version-windows-x64.zip"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl -fsSL -o "$work/anibeam.zip" "$url"
sha="$(sha256sum "$work/anibeam.zip" | cut -d' ' -f1)"

python3 - "$manifest" "$version" "$url" "$sha" <<'PY'
import json, sys
path, version, url, sha = sys.argv[1:]
with open(path) as f:
    manifest = json.load(f)
manifest["version"] = version
manifest["architecture"]["64bit"].update(url=url, hash=sha)
with open(path, "w") as f:
    f.write(json.dumps(manifest, indent=4) + "\n")
PY
grep -E '"(version|hash)"' "$manifest"
