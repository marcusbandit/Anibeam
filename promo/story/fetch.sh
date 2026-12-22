#!/usr/bin/env bash
# The typefaces (all SIL Open Font License) and MyAnimeList's own wordmark, once.
set -euo pipefail
build="$(cd "$(dirname "$0")" && pwd)/../build/story"; mkdir -p "$build/fonts" "$build/logos"
get() { [ -s "$1" ] || curl -sfL -o "$1" "$2"; }
fonts=https://raw.githubusercontent.com/google/fonts/main/ofl
get "$build/fonts/fredoka.ttf" "$fonts/fredoka/Fredoka%5Bwdth,wght%5D.ttf"
get "$build/fonts/shantell.ttf" "$fonts/shantellsans/ShantellSans%5BBNCE,INFM,SPAC,wght%5D.ttf"
get "$build/fonts/overpass.ttf" "$fonts/overpass/Overpass%5Bwght%5D.ttf"
get "$build/logos/mal-logo-xsmall@2x.png" "https://cdn.myanimelist.net/images/mal-logo-xsmall@2x.png"
