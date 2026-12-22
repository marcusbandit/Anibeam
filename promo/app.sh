#!/usr/bin/env bash
# usage: app.sh <root> <drive.json> <outdir> [anibeam args...]
# Runs the built app over a sandbox root and a drive script, with no network at all: nothing real
# (covers, titles, an account) can reach a frame. SCALE is the pixel ratio, W and H the window.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; repo="$(dirname "$here")"
root="$1" script="$2" out="$3"; shift 3
mkdir -p "$root" "$out"
root="$(realpath "$root")" out="$(realpath "$out")"   # the app takes the root as given, relative or not
bin="${ANIBEAM_BIN:-$repo/target/tester/anibeam}"
export ANIBEAM_THEMES_DIR="$repo/apps/desktop/themes" ANIBEAM_MPV_CONF="$repo/apps/desktop/mpv.conf"
export QT_SCALE_FACTOR="${SCALE:-2}" QT_FORCE_STDERR_LOGGING=1
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=rhi QSG_RHI_BACKEND=opengl
ns=(unshare -rn --pid --fork --kill-child --mount-proc); [ -n "${PROMO_IN_NS:-}" ] && ns=(env)   # room.sh already is in a closed one
log="$out/$(basename "$script" .json).log"
# Its own display number: from inside a process namespace another run's X lock looks abandoned
"${ns[@]}" xvfb-run -n "${DISPLAY_NO:-$((100 + $$ % 20000))}" -s "-screen 0 3840x2400x24" \
  "$bin" --root "$root" --drive "$script" --out "$out" --width "${W:-1440}" --height "${H:-900}" "$@" 2> "$log" || true
grep -E '^DRIVE (FAIL|EVAL|TEXTS)' "$log" || true
grep -q '^DRIVE DONE' "$log" || { echo "did not finish: $log"; tail -5 "$log"; exit 1; }
