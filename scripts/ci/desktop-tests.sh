#!/usr/bin/env bash
# How much of the desktop's Rust tests a build has to run, from what changed since a tree
# whose tests passed (#1594). nightly.yml asks against the newest build of main that
# succeeded, full-ci.yml against a pull request's base. Prints one word:
#
#   none   only the QML (apps/desktop/qml/) and the bundled mpv.conf changed. No Rust test
#          reads either. The build still compiles the QML into the shell with qmlcachegen,
#          which fails on a broken file, and the smoke tests open the pages.
#   shell  the shipped themes (apps/desktop/themes/) changed too, and nothing else: the
#          shell's own tests parse them (src/theme/), the core's never do.
#   all    anything else, or no tree to compare with. A file this list does not name is never
#          taken to be harmless.
#
# Docs, the website and Markdown never count, except the two CHANGELOG.md files the apps
# compile in, as in full-ci.yml's gate. The comparison is between the two trees, not the
# commits between them, so whatever the base's tests passed on is what is compared.
#
#   scripts/ci/desktop-tests.sh BASE [HEAD]    the files that differ from BASE to HEAD
#   scripts/ci/desktop-tests.sh --files A B    these files
#   scripts/ci/desktop-tests.sh --self-test    the cases at the bottom of this file
set -euo pipefail

# The paths on stdin, one a line, to the level they need.
level() {
  local f level=none seen=false
  while IFS= read -r f; do
    case "$f" in
      "") ;;
      CHANGELOG.md | */CHANGELOG.md) echo all; return ;;
      site/* | docs/* | *.md) ;;
      apps/desktop/qml/* | apps/desktop/mpv.conf) seen=true ;;
      apps/desktop/themes/*) seen=true level=shell ;;
      *) echo all; return ;;
    esac
  done
  # Nothing the desktop builds from changed: nothing says a test may go, so all of them run.
  if [ "$seen" = true ]; then echo "$level"; else echo all; fi
}

self_test() {
  local failed=0 want files got
  while IFS='|' read -r want files; do
    [ -n "$want" ] || continue
    got="$(tr ' ' '\n' <<<"$files" | level)"
    if [ "$got" != "$want" ]; then
      echo "desktop-tests.sh: [$files] gave $got, not $want" >&2
      failed=1
    fi
  done <<'CASES'
none|apps/desktop/qml/Main.qml
none|apps/desktop/qml/pages/HomePage.qml apps/desktop/mpv.conf
none|apps/desktop/qml/ui/Card.qml docs/releasing.md site/index.html README.md
none|apps/desktop/qml/README.md apps/desktop/qml/shell/Rail.qml
shell|apps/desktop/themes/rose-pine.yaml
shell|apps/desktop/qml/Main.qml apps/desktop/themes/anibeam-dark.yaml
all|apps/desktop/qml/Main.qml apps/desktop/build.rs
all|apps/desktop/qml/Main.qml apps/desktop/src/main.rs
all|apps/desktop/qml/Main.qml i18n/en/desktop.ftl
all|apps/desktop/qml/Main.qml apps/desktop/CHANGELOG.md
all|apps/desktop/qml/Main.qml apps/phone/Cargo.toml
all|apps/desktop/qml/Main.qml .github/workflows/linux.yml
all|apps/desktop/qml/Main.qml Cargo.lock
all|apps/desktop/themes/rose-pine.yaml crates/core/src/lib.rs
all|apps/desktop/assets/icons/play.svg
all|docs/releasing.md
all|
CASES
  [ "$failed" = 0 ] && echo "desktop-tests.sh: self-test passed" >&2
  return "$failed"
}

case "${1:-}" in
  --self-test) self_test ;;
  --files) shift; printf '%s\n' "$@" | level ;;
  -*) sed -n '2,/^set -euo/{/^set -euo/d;s/^# \{0,1\}//;p}' "$0" >&2; exit 2 ;;
  *)
    base="${1:-}" head="${2:-HEAD}"
    if [ -z "$base" ] || ! git cat-file -e "$base^{commit}" 2>/dev/null || ! git cat-file -e "$head^{commit}" 2>/dev/null; then
      echo all
      exit 0
    fi
    git diff --name-only --no-renames "$base" "$head" | level
    ;;
esac
