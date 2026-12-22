#!/usr/bin/env bash
# Puts the rendered shots and the soundtrack together.  usage: cut.sh draft|full      ends up in promo/build/diorama/
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; mode="${1:-draft}"; build="$here/../build/diorama"; cd "$build/$mode"
rate=60; [ "$mode" = draft ] && rate=30
eval "$(python3 -c "
import sys; sys.path.insert(0, '$here'); import timeline as T
print(f'episode={T.EPISODE:.4f} devices={T.DEVICES:.4f} lists={T.LISTS - T.DEVICES:.4f} end={T.END - T.DEVICES:.4f} length={T.LENGTH:.4f}')")"
[ -f ../score.wav ] || uv run -q --with numpy --with scipy python "$here/music.py" ../score.wav
in=(); for shot in files episode devices lists end; do in+=(-framerate "$rate" -pattern_type glob -i "$shot/*.png"); done
sum() { python3 -c "print(round($1, 4))"; }
ffmpeg -v error -y "${in[@]}" -i ../score.wav -filter_complex "
[1]trim=duration=$(sum "$devices-$episode+.15"),setpts=PTS-STARTPTS[ep];
[0][ep]xfade=fade:duration=0.3:offset=$(sum "$episode-.15")[a];
[2][3]xfade=fade:duration=0.4:offset=$(sum "$lists-.2")[b];[b][4]xfade=fade:duration=0.4:offset=$(sum "$end-.2")[c];
[a][c]concat=n=2:v=1,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p[v]" -map '[v]' -map 5:a -t "$length" \
  -c:v libx264 -preset slow -crf 16 -aq-mode 3 -colorspace bt709 -color_primaries bt709 -color_trc bt709 -c:a aac -b:a 256k -movflags +faststart new.mp4
mv new.mp4 ../anibeam-diorama$([ "$mode" = draft ] && echo -draft).mp4
