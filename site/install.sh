#!/bin/sh
# Anibeam's installer for Linux and Mac:  curl -fsSL https://anibeam.app/install.sh | sh
# The newest nightly instead:              curl -fsSL https://anibeam.app/install.sh | ANIBEAM_CHANNEL=nightly sh
#
# On Linux it installs the AppImage in ~/.local/bin, with a menu entry and its icon, on every
# distro: the AppImage updates itself from Settings > About on whichever track it came from, stable
# or nightly. The system's own package is there for those who pick it, with ANIBEAM_PACKAGE=1 or
# the Arch, Debian and Fedora tabs on anibeam.app/download; it then updates with the system instead:
#   Arch and its family    anibeam-bin from the AUR with yay or paru, which it needs
#   Ubuntu, Debian         the apt repo on anibeam.app, then apt install anibeam
#   Fedora                 the dnf repo on anibeam.app, then dnf install anibeam
#   anything else          no package: the AppImage is the way in
# On a Mac (Apple silicon): the Homebrew cask when brew is there, otherwise the dmg's app copied
# into /Applications. A nightly comes as the AppImage on every Linux, and as the dmg on a Mac: the
# package repos, the AUR and the Homebrew cask carry stable releases only.
# It asks for sudo only for the system's own package manager: with ANIBEAM_PACKAGE=1, or to update
# a copy the system's packages already installed. On a Mac it needs none. Read it first if you like:
# https://anibeam.app/install.sh
# Everything runs from main at the very end, so a download cut off half way runs nothing.
#   ANIBEAM_BASE      where the repos live (default https://anibeam.app), for testing
#   ANIBEAM_PACKAGE   set to 1 to install the system's own package (AUR, apt, dnf) on Linux.
#                     A copy already installed from the system's packages is updated that way
#                     without it, so running this again on stable never leaves two copies
#   ANIBEAM_APPIMAGE  set to 1 to install the AppImage even beside a copy from the packages
#   ANIBEAM_CHANNEL   stable (the default) or nightly
set -eu

base="${ANIBEAM_BASE:-https://anibeam.app}"
repo="marcusbandit/Anibeam"
channel="${ANIBEAM_CHANNEL:-stable}"

say() { printf '\033[1;33m==>\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" > /dev/null 2>&1; }

# The release links the site keeps (tools/releases.py), read once and only by the routes that
# download a file; empty when they cannot be had.
releases="" read=""
read_releases() {
  [ -n "$read" ] && return
  read=1
  releases="$(curl -fsSL --max-time 20 "$base/releases.json" 2> /dev/null)" || releases=""
}

# The newest file of one kind (appimage, dmg) on the channel's release, asked of GitHub first so a
# site deploy that failed after a release never hands out the one before it (#1612). When GitHub
# cannot be reached, the links the site keeps.
asset() {
  if [ "$channel" = nightly ]; then
    # GitHub lists the newest release first. A stable release newer than every nightly is the
    # newest build there is, the same rule releases.py keeps, so it counts too; test builds
    # (-pr.) do not.
    url="$(curl -fsSL --max-time 20 "https://api.github.com/repos/$repo/releases?per_page=30" 2> /dev/null \
      | grep -oiE "\"browser_download_url\": *\"[^\"]*/Anibeam-[0-9.]+(-nightly\.[0-9.]+)?-$2\"" | head -n 1 \
      | sed 's/.*"\(https[^"]*\)"/\1/')" || url=""
  else
    url="$(curl -fsSL --max-time 20 "https://api.github.com/repos/$repo/releases/latest" 2> /dev/null \
      | grep -o "\"browser_download_url\": *\"[^\"]*$2\"" | head -n 1 | sed 's/.*"\(https[^"]*\)"/\1/')" || url=""
  fi
  [ -n "$url" ] && return
  read_releases
  if [ "$channel" = nightly ]; then range='/"nightly":/,/"phone":/p'; else range='/"stable":/,/"nightly":/p'; fi
  url="$(printf '%s\n' "$releases" | sed -n "$range" \
    | grep -o "\"$1\": *\"[^\"]*\"" | head -n 1 | sed 's/.*"\(https[^"]*\)"/\1/')" || url=""
}

# Nightly asked for, but the site says no nightly is newer than the stable release: the stable
# release goes in the way a nightly would, and Settings moves it onto Nightly later.
pick_channel() {
  case "$channel" in
    stable) return ;;
    nightly) nightly_route=1 ;;
    *) fail "ANIBEAM_CHANNEL is stable or nightly, not $channel" ;;
  esac
  read_releases
  if printf '%s\n' "$releases" | grep -q '"nightly": *null'; then
    say "No nightly is newer than the stable release yet, so the stable release goes in."
    say "Pick Nightly in Settings > About > Updates to move to the next nightly once it is out"
    channel=stable
  fi
}
nightly_route=""

# ANIBEAM_PACKAGE and ANIBEAM_APPIMAGE, read the way people write them: 1, yes, true or on asks;
# empty, 0, no, false or off does not. Anything else is a typo, and guessing would install the
# wrong thing. Asking for both cannot be met.
package="" appimage_asked=""
flag() {
  case "$(printf '%s' "$2" | tr '[:upper:]' '[:lower:]')" in
    "" | 0 | no | false | off) ;;
    1 | yes | true | on) echo 1 ;;
    *) fail "$1 is 1, yes, true or on to ask, or 0, no, false, off or unset not to; not $2" ;;
  esac
}
pick_package() {
  package="$(flag ANIBEAM_PACKAGE "${ANIBEAM_PACKAGE:-}")" || exit 1
  appimage_asked="$(flag ANIBEAM_APPIMAGE "${ANIBEAM_APPIMAGE:-}")" || exit 1
  if [ -n "$package" ] && [ -n "$appimage_asked" ]; then
    fail "ANIBEAM_PACKAGE and ANIBEAM_APPIMAGE ask for different installs; set one of them"
  fi
}

# Whether the system's packages own the copy in /usr/bin: a file put there by hand or by a build
# from source is not something apt, dnf or the AUR can update.
packaged() {
  [ -x /usr/bin/anibeam ] || return 1
  case "$1" in
    arch) pacman -Qqo /usr/bin/anibeam > /dev/null 2>&1 ;;
    debian) dpkg-query -W -f='${Status}' anibeam 2> /dev/null | grep -q 'install ok installed' ;;
    fedora) rpm -q anibeam > /dev/null 2>&1 ;;
    *) return 1 ;;
  esac
}

# The dmg's app, not notarized: macOS would stop its first launch, so the quarantine flag that
# a browser or Homebrew sets on it is taken off, as the README tells people to do by hand.
unquarantine() {
  say "Clearing the quarantine flag on $1: the app is not notarized, so macOS would block its first launch"
  xattr -dr com.apple.quarantine "$1" 2> /dev/null || true
}

mac() {
  [ "$(uname -m)" = arm64 ] || fail "Anibeam for Mac is built for Apple silicon only."
  if [ -n "$nightly_route" ]; then
    have brew && say "Nightly comes as the dmg, not the Homebrew cask, which carries stable releases only"
  elif have brew; then
    say "Installing Anibeam with Homebrew"
    brew tap marcusbandit/anibeam "https://github.com/$repo" < /dev/null
    brew install --cask marcusbandit/anibeam/anibeam < /dev/null
    unquarantine /Applications/Anibeam.app
    return
  fi
  say "Finding the newest $channel dmg"
  asset dmg 'macos-arm64\.dmg'
  [ -n "$url" ] || fail "Could not find the dmg on the newest $channel release: https://github.com/$repo/releases"
  work="$(mktemp -d)"
  say "Downloading $(basename "$url")"
  curl -fL --progress-bar "$url" -o "$work/Anibeam.dmg"
  hdiutil attach -nobrowse -quiet -mountpoint "$work/mnt" "$work/Anibeam.dmg"
  apps=/Applications
  [ -w "$apps" ] || { apps="$HOME/Applications"; mkdir -p "$apps"; }
  rm -rf "$apps/Anibeam.app"
  ditto "$work/mnt/Anibeam.app" "$apps/Anibeam.app"
  hdiutil detach -quiet "$work/mnt"
  rm -rf "$work"
  unquarantine "$apps/Anibeam.app"
  say "Anibeam is in $apps. It updates itself from Settings > About"
}

# Only the system package managers need root; the AppImage goes in the home folder.
sudo=""
need_root() {
  [ "$(id -u)" -eq 0 ] && return
  if [ -n "$package" ]; then
    have sudo || fail "sudo is needed to install with the system's package manager. Leave ANIBEAM_PACKAGE unset to install the AppImage in your home folder instead"
  else
    have sudo || fail "sudo is needed to update the copy from the system's packages. Run this again with ANIBEAM_APPIMAGE=1 to install the AppImage in your home folder instead"
  fi
  sudo=sudo
}

# A repo file goes in place only once it has fully arrived, so a failed download never leaves
# an empty one behind for apt or dnf to trip on.
put() {
  tmp="$(mktemp)"
  curl -fsSL "$1" -o "$tmp" || { rm -f "$tmp"; fail "Could not download $1"; }
  $sudo install -m 644 "$tmp" "$2"
  rm -f "$tmp"
}

id="" like=""
family() { case " $id $like " in *" $1 "*) return 0 ;; esac; return 1; }

# `curl | sh` hands the script to sh on stdin, so nothing here may stop and read an answer
# from it, nor eat the rest of it: every package manager runs non-interactive with stdin closed.
arch() {
  # The AUR has anibeam-bin and anibeam, built from source; a copy from either updates as itself
  aur="$(pacman -Qqo /usr/bin/anibeam 2> /dev/null)" || aur=anibeam-bin
  for helper in paru yay; do
    if have "$helper"; then
      say "Installing $aur from the AUR with $helper"
      "$helper" -S --needed --noconfirm "$aur" < /dev/null
      return
    fi
  done
  # anibeam-bin needs anirss, an AUR package too, which makepkg alone cannot fetch. The package
  # was asked for, or is already here: installing the AppImage instead is not what was wanted.
  if [ -n "$package" ]; then
    fail "anibeam-bin comes from the AUR, which needs yay or paru. Install one, or leave ANIBEAM_PACKAGE unset to install the AppImage"
  fi
  fail "Anibeam came from the AUR, and no yay or paru is here to update it. Update $aur the way you installed it, or run this again with ANIBEAM_APPIMAGE=1 to install the AppImage"
}

debian() {
  need_root
  say "Adding the Anibeam apt repo"
  $sudo install -d -m 755 /etc/apt/sources.list.d
  put "$base/apt/anibeam.sources" /etc/apt/sources.list.d/anibeam.sources
  $sudo apt-get update < /dev/null
  say "Installing Anibeam"
  $sudo apt-get install -y anibeam < /dev/null
}

fedora() {
  need_root
  say "Adding the Anibeam dnf repo"
  put "$base/rpm/anibeam.repo" /etc/yum.repos.d/anibeam.repo
  # dnf install leaves a copy that is already there as it is; dnf upgrade moves it on
  if packaged fedora; then
    say "Updating Anibeam"
    $sudo dnf upgrade -y anibeam < /dev/null
  else
    say "Installing Anibeam"
    $sudo dnf install -y anibeam < /dev/null
  fi
}

# The AppImage mounts itself with FUSE, which needs /dev/fuse and a fusermount on PATH (fuse3 has
# fusermount3). Without them it still starts when told to unpack itself first, which is slower.
appimage_checks() {
  extract=""
  if [ ! -e /dev/fuse ] || ! { have fusermount3 || have fusermount; }; then
    extract="APPIMAGE_EXTRACT_AND_RUN=1 "
    say "FUSE is missing, so the menu entry has Anibeam unpack itself on every start. Install fuse3 and run this again for a faster start"
  fi
  missing_libs
}

# The libraries the bundle leaves to the host that a desktop can lack: the graphics stack, fonts
# and sound, from the deb's and rpm's dependencies. Each missing one is named with its package.
lib_package() {
  if family debian; then
    case "$1" in
      libEGL.so.1) echo libegl1 ;; libGL.so.1) echo libgl1 ;; libgbm.so.1) echo libgbm1 ;;
      libdrm.so.2) echo libdrm2 ;; libxkbcommon-x11.so.0) echo libxkbcommon-x11-0 ;;
      libxcb-cursor.so.0) echo libxcb-cursor0 ;; libfontconfig.so.1) echo libfontconfig1 ;;
      libfreetype.so.6) echo libfreetype6 ;; libharfbuzz.so.0) echo libharfbuzz0b ;;
      libfribidi.so.0) echo libfribidi0 ;;
      libasound.so.2)
        if apt-cache show libasound2t64 > /dev/null 2>&1; then echo libasound2t64; else echo libasound2; fi ;;
    esac
  elif family fedora || [ "$id" = fedora ]; then
    case "$1" in
      libEGL.so.1) echo mesa-libEGL ;; libGL.so.1) echo mesa-libGL ;; libgbm.so.1) echo mesa-libgbm ;;
      libdrm.so.2) echo libdrm ;; libxkbcommon-x11.so.0) echo libxkbcommon-x11 ;;
      libxcb-cursor.so.0) echo xcb-util-cursor ;; libfontconfig.so.1) echo fontconfig ;;
      libfreetype.so.6) echo freetype ;; libharfbuzz.so.0) echo harfbuzz ;;
      libfribidi.so.0) echo fribidi ;; libasound.so.2) echo alsa-lib ;;
    esac
  elif family arch; then
    case "$1" in
      libEGL.so.1 | libGL.so.1) echo libglvnd ;; libgbm.so.1) echo mesa ;; libdrm.so.2) echo libdrm ;;
      libxkbcommon-x11.so.0) echo libxkbcommon-x11 ;; libxcb-cursor.so.0) echo xcb-util-cursor ;;
      libfontconfig.so.1) echo fontconfig ;; libfreetype.so.6) echo freetype2 ;;
      libharfbuzz.so.0) echo harfbuzz ;; libfribidi.so.0) echo fribidi ;; libasound.so.2) echo alsa-lib ;;
    esac
  fi
}

missing_libs() {
  ldconfig=""
  for c in ldconfig /sbin/ldconfig /usr/sbin/ldconfig; do
    if have "$c"; then ldconfig="$c"; break; fi
  done
  [ -n "$ldconfig" ] || return 0
  libs="$("$ldconfig" -p 2> /dev/null)" || return 0
  missing="" pkgs=""
  for lib in libEGL.so.1 libGL.so.1 libgbm.so.1 libdrm.so.2 libxkbcommon-x11.so.0 libxcb-cursor.so.0 \
    libfontconfig.so.1 libfreetype.so.6 libharfbuzz.so.0 libfribidi.so.0 libasound.so.2; do
    case "$libs" in *"$lib (libc6,x86-64)"*) continue ;; esac
    missing="$missing $lib"
    pkg="$(lib_package "$lib")"
    case " $pkgs " in *" $pkg "*) ;; *) pkgs="$pkgs $pkg" ;; esac
  done
  [ -n "$missing" ] || return 0
  say "Anibeam needs libraries this system lacks:$missing"
  pkgs="${pkgs# }"
  [ -n "$pkgs" ] || return 0
  if family debian; then
    say "Install them with: sudo apt install $pkgs"
  elif family fedora || [ "$id" = fedora ]; then
    say "Install them with: sudo dnf install $pkgs"
  elif family arch; then
    say "Install them with: sudo pacman -S --needed $pkgs"
  fi
}

appimage() {
  appimage_checks
  say "Finding the newest $channel AppImage"
  asset appimage 'x86_64\.AppImage'
  [ -n "$url" ] || fail "Could not find the AppImage on the newest $channel release: https://github.com/$repo/releases"
  bin="$HOME/.local/bin"
  mkdir -p "$bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/512x512/apps"
  say "Downloading $(basename "$url")"
  curl -fL --progress-bar "$url" -o "$bin/anibeam.part"
  chmod 755 "$bin/anibeam.part"
  mv "$bin/anibeam.part" "$bin/anibeam"
  curl -fsSL "$base/img/icon.png" -o "$HOME/.local/share/icons/hicolor/512x512/apps/com.marcusrosado.Anibeam.png" || true
  # APPIMAGELAUNCHER_DISABLE: AppImageLauncher, where it is installed, would otherwise offer to
  # "integrate" the file on its first run and move it to ~/Applications, away from this entry
  cat > "$HOME/.local/share/applications/com.marcusrosado.Anibeam.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Anibeam
Comment=Your anime folder, as a library you can watch and track
Exec=env APPIMAGELAUNCHER_DISABLE=1 ${extract}"$bin/anibeam" %u
Icon=com.marcusrosado.Anibeam
Categories=AudioVideo;Video;Player;
Terminal=false
MimeType=x-scheme-handler/anibeam;x-scheme-handler/magnet;
EOF
  # Room links (anibeam://room/<code>) and magnet links open in Anibeam
  update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
  case ":$PATH:" in *":$bin:"*) ;; *) say "Add $bin to your PATH to start it as anibeam" ;; esac
  [ -z "$extract" ] || say "Without FUSE, start it from a shell with: APPIMAGE_EXTRACT_AND_RUN=1 anibeam"
  say "The AppImage updates itself from Settings > About"
}

main() {
  have curl || fail "curl is needed"
  read_releases
  pick_channel
  pick_package
  if [ "$(uname -s)" = Darwin ]; then
    if [ -n "$package" ] || [ -n "$appimage_asked" ]; then
      say "ANIBEAM_PACKAGE and ANIBEAM_APPIMAGE are for Linux; on a Mac, Homebrew or the dmg goes in as always"
    fi
    mac
    say "Anibeam is installed. Open it from Launchpad or Applications"
    return
  fi
  [ "$(uname -s)" = Linux ] || fail "This installer is for Linux and Mac. Windows: $base/download/"
  [ "$(uname -m)" = x86_64 ] || fail "Anibeam is built for x86_64 Linux only for now."
  if [ -r /etc/os-release ]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    id="${ID:-}"
    like="${ID_LIKE:-}"
  fi
  route=""
  if family arch && have pacman; then
    route=arch
  elif family debian && have apt-get; then
    route=debian
  elif { family fedora || [ "$id" = fedora ]; } && have dnf; then
    route=fedora
  fi
  if [ -n "$nightly_route" ] || [ -n "$appimage_asked" ]; then
    # Nightly or the AppImage asked for: the AppImage, on its own track. A nightly that had to
    # start on the stable release still comes this way, since only the AppImage moves onto Nightly
    if [ -n "$package" ] && [ -n "$route" ]; then
      if [ "$channel" = nightly ]; then
        say "Nightly comes as the AppImage: the AUR and the apt and dnf repos carry stable releases only"
      else
        say "Only the AppImage can move onto Nightly later, so it goes in instead of the package"
      fi
    fi
    # A copy from the system's packages stays as it is: the menu entry this writes opens the
    # AppImage, but anibeam typed in a shell may still find the packaged one first
    if [ -x /usr/bin/anibeam ]; then
      say "Anibeam in /usr/bin stays as it is; the menu opens the AppImage. Remove the other copy to keep one"
    fi
    appimage
  elif [ -n "$package" ] || packaged "$route"; then
    [ -n "$route" ] || fail "There is no package of Anibeam for this system. Leave ANIBEAM_PACKAGE unset to install the AppImage"
    if [ -z "$package" ]; then
      say "Anibeam is installed from the system's packages, so this updates that copy. Run this again with ANIBEAM_APPIMAGE=1 to switch to the AppImage"
    fi
    "$route"
  else
    if [ -x /usr/bin/anibeam ]; then
      say "Anibeam in /usr/bin did not come from the system's packages and stays as it is; the menu opens the AppImage"
    fi
    appimage
  fi
  say "Anibeam is installed. Open it from your app menu, or run anibeam"
}

main "$@"
