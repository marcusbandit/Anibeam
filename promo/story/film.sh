#!/usr/bin/env bash
# film.py in the environment it needs: Skia draws, HarfBuzz sets the type.
"$(dirname "$0")/fetch.sh" || exit
exec nice -n 10 uv run -q --python 3.13 --with skia-python==144.1 --with uharfbuzz --with numpy python "$(dirname "$0")/film.py" "$@" 2> >(grep -v Fontconfig >&2)
