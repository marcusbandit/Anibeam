#!/usr/bin/env bash
# Renders shots on this machine's graphics card.  usage: render.sh draft|full [shot...]
# draft: 540p at 30 frames a second, a few minutes. full: 1440p at 60, over an hour. A second run carries on where the first stopped.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; mode="${1:-draft}"; shift || true
args=(--size 1440 --samples 96 --out full); [ "$mode" = draft ] && args=(--size 540 --samples 40 --step 2 --out draft)
[ $# -gt 0 ] || set -- episode files rocket robot whale sword devices lists end       # the devices show the episode, so it goes first
[ -f "$here/../build/diorama/outlines.json" ] || uv run -q --with fonttools python "$here/outlines.py" "$here/../build/diorama"
for shot in "$@"; do
  blender -b --factory-startup -P "$here/film.py" -- "$shot" "${args[@]}" 2>&1 | grep --line-buffered -E '^DONE|Error|error:|Traceback|line [0-9]'
done
