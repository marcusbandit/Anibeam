#!/usr/bin/env bash
# The whole film from nothing: artwork, demo library, screens, music, picture, sound.
# usage: render.sh [out.mp4]          needs a tester build (see README.md)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; build="$here/build"; root="$build/root"
out="${1:-$build/anibeam-promo.mp4}"
mkdir -p "$build/cap"

python3 "$here/fetch.py"
if [ ! -f "$build/seeded" ]; then
  echo '[{"wait": 1500}]' > "$build/open.json"
  "$here/app.sh" "$root" "$build/open.json" "$build/cap"      # the app makes its own tables
  python3 "$here/seed.py" "$root"
  touch "$build/seeded"
fi
python3 "$here/capture.py"
uv run -q --with numpy --with scipy python "$here/music.py" "$build/score.wav" & music=$!
"$here/film.sh" "$build/film.mp4"
wait $music
ffmpeg -v error -y -i "$build/film.mp4" -i "$build/score.wav" -map 0:v -map 1:a -c:v copy -c:a aac -b:a 256k -movflags +faststart "$out"
echo "$out"
