#!/usr/bin/env bash
# usage: bundle.sh <out-dir>
# Turns target/release/anibeam.exe into <out-dir>/Anibeam (the folder the installer copies),
# <out-dir>/Anibeam-<ver>-windows-x64-setup.exe and a portable <out-dir>/Anibeam-<ver>-windows-x64.zip.
#   ANIBEAM_BIN   the binary to bundle (default: the workspace's target/release/anibeam.exe)
#   DEPS_PREFIX   where deps.sh put libmpv, MpvQt and qbittorrent-nox
#   ANIBEAM_BUNDLE_STEP  all (default), folder or pack. A signed build (#1748) runs folder,
#                 has the exes in <out-dir>/Anibeam signed, then runs pack for the zip and
#                 the installer, so both carry the signed exes.
# Runs in Git Bash on the runner, with Qt's bin (windeployqt) on PATH. The folder holds the
# app, Qt, the Downloads helper (qbittorrent-nox.exe beside the app) and what
# /usr/share/anibeam holds on Arch: themes\ and mpv.conf.
set -euo pipefail
export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*'

# D:/a/... rather than Git Bash's /d/a/...: path conversion is off, so every path a native
# tool (windeployqt, 7z, ISCC) is handed has to be one Windows reads.
mixed() { cygpath -m "$(cd "$1" && pwd)"; }
here="$(mixed "$(dirname "$0")")"
shell="$(mixed "$here/../..")"
repo="$(mixed "$shell/../..")"
mkdir -p "$1"
out="$(mixed "$1")"
bin="${ANIBEAM_BIN:-$repo/target/release/anibeam.exe}"
deps="${DEPS_PREFIX:?DEPS_PREFIX names the prefix deps.sh built into}"

# CI tells a build what it ships as: 2.4.0, 2.4.0-nightly.20261030.12 or 2.4.0-pr.280.3.
# Otherwise the PKGBUILD's pkgver rule: v2.0.0 -> 2.0.0, v2.0.0-21-gabc1234 ->
# 2.0.0.r21.gabc1234, described from stable tags only.
describe="$(git -C "$repo" describe --tags --match 'v*' --exclude 'v*-*' --dirty 2>/dev/null || echo v0.0.0)"
pkgver="${ANIBEAM_RELEASE_VERSION:-$(sed -E 's/^v//; s/-([0-9]+)-g/.r\1.g/; s/-dirty$/.dirty/' <<<"$describe")}"
short="$(grep -oE '^[0-9]+\.[0-9]+\.[0-9]+' <<<"$pkgver")"

app="$out/Anibeam"
step="${ANIBEAM_BUNDLE_STEP:-all}"
case "$step" in
  all | folder | pack) ;;
  *) echo "ANIBEAM_BUNDLE_STEP is $step; it takes all, folder or pack" >&2; exit 1 ;;
esac

if [ "$step" != pack ]; then
rm -rf "$app"
mkdir -p "$app"
cp "$bin" "$app/anibeam.exe"
cp "$deps/bin/qbittorrent-nox.exe" "$app/"
cp "$deps"/bin/*.dll "$app/"
# The icon is the channel the binary was built as, by the rule apps/desktop/build.rs uses on
# the same two variables: ANIBEAM_ICON when set, else a nightly version the nightly mark, a PR
# or local build the dev mark, a release the release mark.
release="${ANIBEAM_RELEASE_VERSION:-}"
case "${ANIBEAM_ICON:-}" in
  release | nightly | dev) kind="$ANIBEAM_ICON" ;;
  "") case "$release" in
      "" | *-pr.*) kind=dev ;;
      *-nightly*) kind=nightly ;;
      *) kind=release ;;
    esac ;;
  *) echo "ANIBEAM_ICON is $ANIBEAM_ICON; it takes release, nightly or dev" >&2; exit 1 ;;
esac
case "$kind" in
  release) ico=anibeam.ico ;;
  *) ico="anibeam-$kind.ico" ;;
esac
cp "$here/$ico" "$app/anibeam.ico"
cp -R "$shell/themes" "$app/themes"
cp "$shell/mpv.conf" "$app/mpv.conf"

echo "== windeployqt"
# The app's own QML module is compiled into the exe; --qmldir is how windeployqt learns which
# Qt Quick modules those files import. qbittorrent-nox adds Sql, Xml and the TLS and SQLite
# plugins; the libraries it shares with the app are copied once.
windeployqt --release --no-translations --no-system-d3d-compiler --compiler-runtime \
  --qmldir "$shell/qml" --dir "$app" "$app/anibeam.exe"
windeployqt --release --no-translations --no-system-d3d-compiler --compiler-runtime \
  --dir "$app" "$app/qbittorrent-nox.exe"
test -e "$app/plugins/sqldrivers/qsqlite.dll" || test -e "$app/sqldrivers/qsqlite.dll" || {
  echo "windeployqt left out the Qt SQLite driver qbittorrent-nox needs" >&2
  exit 1
}
# windeployqt's --compiler-runtime drops the installer for the runtime, not the DLLs; the DLLs
# beside the exe are what a machine without the redistributable needs.
rm -f "$app"/vc_redist*.exe
redist="$(cygpath -u "${VCToolsRedistDir:?run inside an MSVC developer environment}")"
cp "$redist"/x64/Microsoft.VC*.CRT/*.dll "$app/"

echo "== the app starts"
"$app/anibeam.exe" --version
fi
[ "$step" = folder ] && exit 0
test -f "$app/anibeam.exe" || { echo "no $app to pack: run the folder step first" >&2; exit 1; }

echo "== zip"
zip="$out/Anibeam-$pkgver-windows-x64.zip"
rm -f "$zip"
(cd "$out" && 7z a -tzip -mx=7 "$zip" Anibeam > /dev/null)

echo "== installer"
iscc="${ISCC:-C:/Program Files (x86)/Inno Setup 6/ISCC.exe}"
"$iscc" /Q "/DAppVersion=$short" "/DFullVersion=$pkgver" "/DSourceDir=$(cygpath -w "$app")" \
  "/DOutputDir=$(cygpath -w "$out")" "/DOutputName=Anibeam-$pkgver-windows-x64-setup" \
  "$(cygpath -w "$here/anibeam.iss")"
du -sh "$app" "$zip" "$out/Anibeam-$pkgver-windows-x64-setup.exe"
