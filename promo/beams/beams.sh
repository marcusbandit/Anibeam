#!/usr/bin/env bash
# beams.py in the environment it needs, the same as ../story/film.sh.
"$(dirname "$0")/../story/fetch.sh" || exit
export FILM=beams
exec nice -n 10 uv run -q --python 3.13 --with skia-python==144.1 --with uharfbuzz --with numpy python "$(dirname "$0")/beams.py" "$@" 2> >(grep -v Fontconfig >&2)
