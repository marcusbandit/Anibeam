#!/usr/bin/env bash
# usage: start.sh linux|windows|macos|android|iphone
# Runs $SUITE on this runner, with a screen that draws on the CPU where there is none.
set -euo pipefail
python="$(command -v python3 || command -v python)"
args=(scripts/bed/run.py --platform "$1" --suite "$SUITE" --only "${ONLY:-}" --out testbed-out --files "$ANIBEAM_FILES")
case "$1" in
  android | iphone) args+=(--build "$PHONE") ;;
  *) args+=(--build "$BUILD" --app "$ANIBEAM_APP") ;;
esac
if [ -d testbed-tools ]; then chmod +x testbed-tools/*; args+=(--tools testbed-tools); fi
if [ "$1" = linux ] || [ "$1" = android ]; then
  XDG_RUNTIME_DIR="$(mktemp -d)" && chmod 700 "$XDG_RUNTIME_DIR" && export XDG_RUNTIME_DIR
  exec dbus-run-session -- xvfb-run -a -s "-screen 0 1920x1200x24" "$python" "${args[@]}"
fi
exec "$python" "${args[@]}"
