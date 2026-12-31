#!/usr/bin/env bash
# The typefaces (all SIL Open Font License), once.
set -euo pipefail
build="$(cd "$(dirname "$0")" && pwd)/../build/story"; mkdir -p "$build/fonts"
get() { [ -s "$1" ] || { curl -sfL -o "$1.part" "$2" && mv "$1.part" "$1"; }; }
fonts=https://raw.githubusercontent.com/google/fonts/main/ofl
get "$build/fonts/fredoka.ttf" "$fonts/fredoka/Fredoka%5Bwdth,wght%5D.ttf"
get "$build/fonts/shantell.ttf" "$fonts/shantellsans/ShantellSans%5BBNCE,INFM,SPAC,wght%5D.ttf"
get "$build/fonts/jetbrains.ttf" "$fonts/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf"
