#!/usr/bin/env bash
# usage: install.sh linux|windows|macos|android|iphone
# Puts the release $BUILD on this runner the way a person does, and what the checks need
# beside it. Leaves the app's path in $ANIBEAM_APP and the release's files in $ANIBEAM_FILES.
set -euo pipefail
files="$PWD/testbed-files"
mkdir -p "$files"
fetch() {
  if [[ "$1" =~ ^[0-9]+$ ]]; then
    # The files a run of linux.yml, windows.yml or macos.yml made from a branch
    gh run download "$1" -R "$GITHUB_REPOSITORY" -D "$files/run" -p 'anibeam-*'
    find "$files/run" -type f -exec mv {} "$files/" \;
  else
    gh release download "$1" -R "$GITHUB_REPOSITORY" -D "$files" --clobber "${@:2}"
  fi
}

case "$1" in
  linux)
    sudo apt-get update -qq
    sudo apt-get install -y -qq xvfb xauth libgl1-mesa-dri ffmpeg fonts-dejavu-core fonts-noto-cjk dbus > /dev/null
    fetch "$BUILD" -p '*.deb' -p '*.AppImage' -p '*.rpm'
    sudo apt-get install -y -qq "$files"/anibeam_*_amd64.deb > /dev/null
    app=/usr/bin/anibeam ;;
  windows)
    fetch "$BUILD" -p '*-setup.exe' -p '*.zip'
    setup="$(ls "$files"/*-setup.exe)"
    # Inno's own silent switches; the leading // keeps Git Bash from reading a path
    MSYS_NO_PATHCONV=1 "$setup" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/LOG=$(cygpath -w "$files/setup.log")"
    app="$(cygpath -m "$LOCALAPPDATA")/Programs/Anibeam/anibeam.exe"
    command -v ffmpeg > /dev/null || {
      curl -fsSL --retry 5 -o "$RUNNER_TEMP/ffmpeg.zip" \
        https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip
      7z x -y -bso0 -bsp0 "-o$(cygpath -w "$RUNNER_TEMP/ffmpeg")" "$(cygpath -w "$RUNNER_TEMP/ffmpeg.zip")"
      cygpath -w "$(dirname "$(find "$RUNNER_TEMP/ffmpeg" -name ffmpeg.exe | head -1)")" >> "$GITHUB_PATH"
    } ;;
  macos)
    fetch "$BUILD" -p '*.dmg'
    hdiutil attach -nobrowse -quiet -mountpoint /tmp/anibeam-dmg "$files"/*.dmg
    ditto /tmp/anibeam-dmg/Anibeam.app /Applications/Anibeam.app
    hdiutil detach -quiet /tmp/anibeam-dmg
    xattr -dr com.apple.quarantine /Applications/Anibeam.app 2> /dev/null || true
    app=/Applications/Anibeam.app/Contents/MacOS/anibeam
    command -v ffmpeg > /dev/null || brew install --quiet ffmpeg ;;
  android)
    fetch "$PHONE" -p '*.apk'
    # The released ones an update starts from, each in a folder of its own
    for old in android-v2.5.1 android-v2.1.1; do
      gh release download "$old" -R "$GITHUB_REPOSITORY" -D "$files/$old" --clobber -p '*.apk'
    done
    # The emulator needs KVM, which the runner has but keeps to root
    echo 'KERNEL=="kvm", GROUP="kvm", MODE="0666", OPTIONS+="static_node=kvm"' | sudo tee /etc/udev/rules.d/99-kvm4all.rules > /dev/null
    sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=kvm
    sudo apt-get update -qq
    sudo apt-get install -y -qq ffmpeg sqlite3 aria2 xvfb xauth libgl1-mesa-dri fonts-dejavu-core dbus > /dev/null
    # The desktop app of the same nightly, the computer the phone streams from
    fetch "$BUILD" -p '*.deb'
    sudo apt-get install -y -qq "$files"/anibeam_*_amd64.deb > /dev/null
    echo "ANIBEAM_DESKTOP=/usr/bin/anibeam" >> "$GITHUB_ENV"
    scripts/bed/phone-avd.sh
    app="" ;;
  iphone)
    fetch "$PHONE" -p '*.ipa'
    gh release download android-v2.5.1 -R "$GITHUB_REPOSITORY" -D "$files/android-v2.5.1" --clobber -p '*.ipa'
    # The desktop app of the same nightly, whose library the iPhone shows
    fetch "$BUILD" -p '*.dmg'
    hdiutil attach -nobrowse -quiet -mountpoint /tmp/anibeam-dmg "$files"/*.dmg
    ditto /tmp/anibeam-dmg/Anibeam.app /Applications/Anibeam.app
    hdiutil detach -quiet /tmp/anibeam-dmg
    xattr -dr com.apple.quarantine /Applications/Anibeam.app 2> /dev/null || true
    command -v ffmpeg > /dev/null || brew install --quiet ffmpeg
    # A build that fails is the install check's to report, so the IPA's check still runs
    if scripts/bed/iphone-app.sh "$PWD/testbed-iphone" > "$files/iphone-build.log" 2>&1; then
      ditto "$PWD/testbed-iphone/Anibeam.app" "$files/Anibeam-simulator.app"
    else
      tail -n 60 "$files/iphone-build.log"
    fi
    # idb taps the native tab bar and menu by their accessibility labels
    { brew tap -q facebook/fb && { brew trust facebook/fb || true; } && brew install -q idb-companion &&
      python3 -m pip install -q --break-system-packages fb-idb; } || echo "::warning::idb did not install"
    app="" ;;
esac
{
  echo "ANIBEAM_APP=$app"
  echo "ANIBEAM_FILES=$(command -v cygpath > /dev/null && cygpath -m "$files" || echo "$files")"
} >> "$GITHUB_ENV"
if [ -n "$app" ]; then "$app" --version; fi
