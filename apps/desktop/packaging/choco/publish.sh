#!/usr/bin/env bash
# usage: publish.sh <version> [--push]          e.g. publish.sh 2.6.0 --push
# Packs the Chocolatey package (anibeam.<version>.nupkg) for the v<version> release's setup.exe,
# and with --push sends it to community.chocolatey.org, where a moderator checks it before
# choco install anibeam finds it (the first version waits longest). Run it after the GitHub
# release is published: the installer has to be downloadable for its checksum. It packs with
# choco when it is installed and in the chocolatey/choco container otherwise. --push reads the
# API key, CHOCO_API_KEY, from ~/.config/anibeam-release/choco.env.
#   CHOCO_OUT=<dir>   keeps the .nupkg there instead of a temporary folder
set -euo pipefail

version="${1:?usage: publish.sh <version> [--push]}"
push="${2:-}"
here="$(cd "$(dirname "$0")" && pwd)"
url="https://github.com/marcusbandit/Anibeam/releases/download/v$version/Anibeam-$version-windows-x64-setup.exe"
work="${CHOCO_OUT:-$(mktemp -d)}"
[ -n "${CHOCO_OUT:-}" ] || trap 'rm -rf "$work"' EXIT

key=""
if [ "$push" = --push ]; then
  env="$HOME/.config/anibeam-release/choco.env"
  # shellcheck disable=SC1090
  [ -r "$env" ] && . "$env"
  key="${CHOCO_API_KEY:-}"
  [ -n "$key" ] || { echo "publish.sh: put CHOCO_API_KEY=<your key> in $env" >&2; exit 1; }
fi

curl -fsSL -o "$work/setup.exe" "$url"
sha="$(sha256sum "$work/setup.exe" | cut -d' ' -f1)"
rm "$work/setup.exe"
mkdir -p "$work/pkg/tools"
sed "s|@VERSION@|$version|" "$here/anibeam.nuspec" > "$work/pkg/anibeam.nuspec"
sed "s|@URL@|$url|; s|@SHA256@|$sha|" "$here/tools/chocolateyinstall.ps1" > "$work/pkg/tools/chocolateyinstall.ps1"
cp "$here/tools/chocolateyuninstall.ps1" "$work/pkg/tools/"

choco_run() {
  if command -v choco >/dev/null; then (cd "$work/pkg" && choco "$@")
  else podman run --rm -v "$work/pkg:/pkg:Z" -w /pkg docker.io/chocolatey/choco:latest choco "$@"
  fi
}
choco_run pack anibeam.nuspec --out .
ls -l "$work/pkg/anibeam.$version.nupkg"
[ "$push" = --push ] || { echo "Not pushed. Run it again with --push to send it to Chocolatey."; exit 0; }
choco_run push "anibeam.$version.nupkg" --source https://push.chocolatey.org/ --api-key "$key"
