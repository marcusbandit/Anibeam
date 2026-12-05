#!/usr/bin/env bash
# usage: publish.sh <version> [--submit]          e.g. publish.sh 2.6.0 --submit
# Writes the winget manifests for the v<version> release's setup.exe (MarcusRosado.Anibeam, so
# winget install MarcusRosado.Anibeam finds it) and prints them. With --submit it opens the pull
# request to microsoft/winget-pkgs from your fork, through the GitHub API, without cloning that
# repo. Run it after the GitHub release is published: the installer has to be downloadable for
# its checksum. Microsoft's bots check the PR and install it in a Windows sandbox; a moderator
# merges it, usually within a few days. The first PR also asks you to sign Microsoft's CLA.
# WINGET_OUT=<dir> keeps the manifests there instead of a temporary folder, for checking them.
set -euo pipefail

version="${1:?usage: publish.sh <version> [--submit]}"
submit="${2:-}"
id="MarcusRosado.Anibeam"
dir="manifests/m/MarcusRosado/Anibeam/$version"
url="https://github.com/marcusbandit/Anibeam/releases/download/v$version/Anibeam-$version-windows-x64-setup.exe"
work="${WINGET_OUT:-$(mktemp -d)}"
[ -n "${WINGET_OUT:-}" ] || trap 'rm -rf "$work"' EXIT

curl -fsSL -o "$work/setup.exe" "$url"
sha="$(sha256sum "$work/setup.exe" | cut -d' ' -f1 | tr a-f A-F)"
released="$(gh release view "v$version" -R marcusbandit/Anibeam --json publishedAt -q .publishedAt | cut -c1-10)"
mkdir -p "$work/$dir"

cat > "$work/$dir/$id.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.version.1.12.0.schema.json

PackageIdentifier: $id
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.12.0
YAML

# The installer is Inno Setup, per user and without an administrator prompt; the product code is
# its AppId (apps/desktop/packaging/windows/anibeam.iss) with Inno's _is1 on the end.
cat > "$work/$dir/$id.installer.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.1.12.0.schema.json

PackageIdentifier: $id
PackageVersion: $version
InstallerLocale: en-US
InstallerType: inno
Scope: user
InstallModes:
- interactive
- silent
- silentWithProgress
UpgradeBehavior: install
ProductCode: '{6F3B2A51-5E0C-4C7B-9A0E-2B7D3E4A1C90}_is1'
ReleaseDate: $released
AppsAndFeaturesEntries:
- DisplayName: Anibeam
  ProductCode: '{6F3B2A51-5E0C-4C7B-9A0E-2B7D3E4A1C90}_is1'
Installers:
- Architecture: x64
  InstallerUrl: $url
  InstallerSha256: $sha
ManifestType: installer
ManifestVersion: 1.12.0
YAML

cat > "$work/$dir/$id.locale.en-US.yaml" <<YAML
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.defaultLocale.1.12.0.schema.json

PackageIdentifier: $id
PackageVersion: $version
PackageLocale: en-US
Publisher: Marcus Rosado
PublisherUrl: https://github.com/marcusbandit
PublisherSupportUrl: https://github.com/marcusbandit/Anibeam/issues
PrivacyUrl: https://anibeam.app/privacy/
PackageName: Anibeam
PackageUrl: https://anibeam.app
License: GPL-3.0-or-later
LicenseUrl: https://github.com/marcusbandit/Anibeam/blob/main/LICENSE
ShortDescription: Browse, play and track a local anime library
Moniker: anibeam
Tags:
- anime
- anilist
- media-player
- myanimelist
- video
ReleaseNotesUrl: https://anibeam.app/whats-new/
ManifestType: defaultLocale
ManifestVersion: 1.12.0
YAML

for f in "$work/$dir"/*.yaml; do printf '==> %s\n' "$dir/$(basename "$f")"; cat "$f"; done
[ "$submit" = --submit ] || { echo "Not submitted. Run it again with --submit to open the PR."; exit 0; }

# The fork, brought up to date, gets a branch with the three files, and the PR goes from there
me="$(gh api user -q .login)"
fork="$me/winget-pkgs"
gh repo fork microsoft/winget-pkgs --clone=false >/dev/null 2>&1 || true
gh repo sync "$fork" -b master >/dev/null
branch="anibeam-$version"
base="$(gh api "repos/$fork/git/ref/heads/master" -q .object.sha)"
gh api -X POST "repos/$fork/git/refs" -f ref="refs/heads/$branch" -f sha="$base" >/dev/null
for f in "$work/$dir"/*.yaml; do
  gh api -X PUT "repos/$fork/contents/$dir/$(basename "$f")" -f branch="$branch" \
    -f message="$id $version: $(basename "$f")" -f content="$(base64 -w0 < "$f")" >/dev/null
done
if gh api "repos/microsoft/winget-pkgs/contents/manifests/m/MarcusRosado/Anibeam" >/dev/null 2>&1; then
  title="New version: $id version $version"
else
  title="New package: $id version $version"
fi
gh pr create -R microsoft/winget-pkgs --base master --head "$me:$branch" --title "$title" \
  --body "Anibeam $version, the per-user Inno Setup installer from its GitHub release: https://github.com/marcusbandit/Anibeam/releases/tag/v$version"
