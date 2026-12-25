#!/usr/bin/env bash
# The whole film, picture and sound. usage: render.sh [draft]      ends up in promo/build/story/
# FILM=beams makes the one in the website's style instead, with the same sound.
set -euo pipefail
export FILM="${FILM:-story}"; film="$FILM"; here="$(cd "$(dirname "$0")" && pwd)"; build="$here/../build/$film"; mkdir -p "$build"
draws="$here/film.sh"; [ "$film" = beams ] && draws="$here/../beams/beams.sh"
size=(1440 60); [ "${1:-}" = draft ] && size=(540 30)
uv run -q --with numpy --with scipy python "$here/music.py" "$build/score.wav" & music=$!
"$draws" "$build/film.mp4" "${size[@]}"
wait $music
ffmpeg -v error -y -i "$build/film.mp4" -i "$build/score.wav" -map 0:v -map 1:a -c:v copy -c:a aac -b:a 192k -movflags +faststart "$build/new.mp4"
mv "$build/new.mp4" "$build/anibeam-$film.mp4"
