#!/usr/bin/env bash
# Puts the rendered shots and the soundtrack together.  usage: cut.sh draft|full      ends up in promo/build/diorama/
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; mode="${1:-draft}"; build="$here/../build/diorama"; cd "$build/$mode"
rate=60; [ "$mode" = draft ] && rate=30
[ -f ../score.wav ] || uv run -q --with numpy --with scipy python "$here/music.py" ../score.wav
# Only the way into the episode is a crossfade, every other cut is hard. The episode's folder also holds what the screens in the devices shot show
eval "$(python3 -c "
import sys; sys.path.insert(0, '$here'); import timeline as T
r = $rate; first = -(-round(T.SHOTS['episode'][0] * 60) * r // 60); last = -(-round(T.FLASH[0] * 60) * r // 60)
print(f'start={first / r:.6f} count={last - first} length={T.LENGTH:.4f} fade={2 * T.FADE:.4f}')")"
in=(); for shot in files episode rocket robot whale sword devices lists end; do in+=(-framerate "$rate" -pattern_type glob -i "$shot/*.png"); done
ffmpeg -v error -y "${in[@]}" -i ../score.wav -filter_complex "
[1]trim=end_frame=$count,setpts=PTS-STARTPTS[ep];[0][ep]xfade=fade:duration=$fade:offset=$start[a];
[a][2][3][4][5][6][7][8]concat=n=8:v=1,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[v]" -map '[v]' -map 9:a -t "$length" \
  -c:v libx264 -preset slow -crf 16 -aq-mode 3 -colorspace bt709 -color_primaries bt709 -color_trc bt709 -c:a aac -b:a 256k -movflags +faststart new.mp4
mv new.mp4 ../anibeam-diorama$([ "$mode" = draft ] && echo -draft).mp4
