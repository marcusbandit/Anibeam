#!/usr/bin/env bash
# The whole film, picture and sound. usage: render.sh [draft]      ends up in promo/build/story/
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; build="$here/../build/story"; mkdir -p "$build"
"$here/fetch.sh"
size=(1080 60); [ "${1:-}" = draft ] && size=(540 30)
uv run -q --with numpy --with scipy python "$here/music.py" "$build/score.wav" & music=$!
"$here/film.sh" "$build/film.mp4" "${size[@]}"
wait $music
ffmpeg -v error -y -i "$build/film.mp4" -i "$build/score.wav" -map 0:v -map 1:a -c:v copy -c:a aac -b:a 192k -movflags +faststart "$build/new.mp4"
mv "$build/new.mp4" "$build/anibeam-story.mp4"
