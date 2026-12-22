#!/usr/bin/env bash
# Squash merges the open pull requests that are ready to go in on their own. automerge.yml
# runs it. Two kinds merge, both ready for review and aimed at main:
#
# - one by the owner labelled `automerge` (#1414);
# - one by one of AUTHORS, the iPhone and Mac contributors (#909), that changes only files the
#   iPhone or the Mac build reads (ONLY below). Any other of theirs is its author's to merge.
#
# Ready means GitHub would let the merge button work: no conflict, and the `ci` check main's
# ruleset requires has passed on the head commit. Nothing else holds a merge.
#
#   GH_REPO      owner/name
#   OWNER        the owner's login; by default the owner part of GH_REPO
#   AUTHORS      the contributors' GitHub logins, separated by spaces or commas; may be empty
#   PRS          the pull requests to look at; empty looks at every open one
#   MERGE_TOKEN  a token that merges, so main's push workflows start; when it is empty or may not
#                merge, GH_TOKEN merges and those workflows do not start
#   DRY_RUN      0 to merge; by default it only says what it would do
#
# It reads pull requests through the API only and never runs their code. What it cannot read is
# left waiting. A red check leaves the pull request open without a comment.
set -euo pipefail
: "${GH_REPO:?}"
OWNER="${OWNER:-${GH_REPO%%/*}}"
AUTHORS="${AUTHORS:-}"
PRS="${PRS:-}"
DRY_RUN="${DRY_RUN:-1}"
MERGE_TOKEN="${MERGE_TOKEN:-}"

# Everything else can change another platform, every Cargo.toml and workflow included.
# pick-jobs.sh runs the iPhone's checks for the same iPhone paths: change both together.
ONLY='^(apps/phone/ios/'
ONLY+='|apps/phone/src/(.+/)?(ios|metal)(\.rs$|/)'
ONLY+='|apps/phone/scripts/[^/]*ios[^/]*$'
ONLY+='|apps/desktop/packaging/macos/'
ONLY+=')'

say() { echo "#$1: $2"; }

# Whether a contributor's pull request changes only iPhone and Mac files. A renamed file counts
# at its old path too, so a shared file moved under ios/ is not one.
only_apple() {
  local files outside
  files="$(gh api --paginate "repos/$GH_REPO/pulls/$1/files" \
    --jq '.[] | .filename, (.previous_filename // empty)')" || { say "$1" "could not list the files"; return 1; }
  [ -n "$files" ] || return 1
  outside="$(grep -Evc "$ONLY" <<<"$files" || true)"
  [ "$outside" = 0 ] || { say "$1" "changes $outside file(s) outside iPhone and Mac, left to its author"; return 1; }
}

# One merge with the token in GH_TOKEN, pinned to the head looked at, so a later push stops it.
# GitHub merges a pull request that is part of a stack through another endpoint only (#1814),
# which takes no head and answers before it is done: read the head again, then wait for it.
# Returns 2 when the token itself may not merge, 1 for any other refusal.
put_merge() {
  local pr="$1" sha="$2" title="$3" out now
  out="$(gh api -X PUT "repos/$GH_REPO/pulls/$pr/merge" -f merge_method=squash -f sha="$sha" \
    -f commit_title="$title (#$pr)" 2>&1 >/dev/null)" && return 0
  if [[ "$out" == *"stacked PR"* ]]; then
    now="$(gh pr view "$pr" --json headRefOid --jq .headRefOid)"
    [ "$now" = "$sha" ] || { say "$pr" "has a newer head than ${sha:0:8}"; return 1; }
    if out="$(gh api -X PUT "repos/$GH_REPO/pulls/$pr/merge-async" -f merge_method=squash \
      -f merge_action=direct_merge 2>&1 >/dev/null)"; then
      for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
        [ "$(gh pr view "$pr" --json state --jq .state)" = MERGED ] && return 0
        sleep 5
      done
      out="GitHub took the merge of the stack and had not made it a minute later"
    fi
  fi
  say "$pr" "merge refused: $out"
  case "$out" in *"HTTP 401"* | *"HTTP 403"* | *"HTTP 404"*) return 2 ;; esac
  return 1
}

# The merge with MERGE_TOKEN, tried a few times, since GitHub refuses one while main moves. Only
# a token that may not merge falls back to the workflow's own, whose merge starts no workflow on
# main: no build of main and no deploy of the site.
merge() {
  local pr="$1" sha="$2" title="$3" code
  if [ -n "$MERGE_TOKEN" ]; then
    for wait in 5 15 0; do
      code=0
      GH_TOKEN="$MERGE_TOKEN" put_merge "$pr" "$sha" "$title" || code=$?
      case "$code" in
        0) say "$pr" "merged ${sha:0:8}"; return 0 ;;
        2) break ;;
      esac
      # Another run of this may have been first.
      if [ "$(gh pr view "$pr" --json state --jq .state)" = MERGED ]; then say "$pr" "merged already"; return 0; fi
      sleep "$wait"
    done
    [ "$code" = 2 ] || return 1
  fi
  put_merge "$pr" "$sha" "$title" || return 1
  say "$pr" "merged ${sha:0:8} with the workflow's token, so main's push workflows do not start"
}

# Waits for GitHub to move a stacked pull request to main, which it does a moment after it
# deletes the branch below.
on_main() {
  for _ in 1 2 3 4 5 6; do
    [ "$(gh pr view "$1" --json baseRefName --jq .baseRefName)" = main ] && return 0
    sleep 5
  done
  say "$1" "still not on main half a minute after the one below it merged"
  return 1
}

consider() {
  local pr="$1" info state sha title stacked next
  # GitHub works out whether a pull request can merge after it is asked, so ask a few times.
  for _ in 1 2 3 4 5; do
    info="$(gh pr view "$pr" --json state,isDraft,baseRefName,author,headRefOid,headRefName,mergeStateStatus,labels,title)" ||
      { say "$pr" "could not read it"; return 0; }
    state="$(jq -r .mergeStateStatus <<<"$info")"
    [ "$state" = UNKNOWN ] || break
    sleep 3
  done
  jq -e '.state == "OPEN" and (.isDraft | not) and .baseRefName == "main"' <<<"$info" >/dev/null || return 0
  if ! jq -e --arg owner "$OWNER" \
    '.author.login == $owner and any(.labels[]; .name == "automerge")' <<<"$info" >/dev/null; then
    jq -e --arg authors "$AUTHORS" '.author.login | IN($authors | splits("[ ,]+") | select(. != ""))' \
      <<<"$info" >/dev/null || return 0
    only_apple "$pr" || return 0
  fi
  # CLEAN: everything passed. UNSTABLE: `ci` passed, and some check nothing waits for did not.
  case "$state" in
    CLEAN | UNSTABLE) ;;
    *) say "$pr" "not ready: $state"; return 0 ;;
  esac
  sha="$(jq -r .headRefOid <<<"$info")"
  title="$(jq -r .title <<<"$info")"
  if [ "$DRY_RUN" != 0 ]; then
    say "$pr" "would merge ${sha:0:8}"
  else
    # GitHub moves the pull requests stacked on this one to main as it merges, and tells no
    # workflow when the workflow's own token merged it, so look at them from here.
    stacked="$(gh pr list --state open --base "$(jq -r .headRefName <<<"$info")" --json number --jq '.[].number')"
    merge "$pr" "$sha" "$title" || { failed=1; return 0; }
    for next in $stacked; do if on_main "$next"; then consider "$next"; fi; done
  fi
}

if [ -z "$PRS" ]; then
  PRS="$(gh pr list --state open --base main --limit 200 --json number --jq '.[].number')"
fi
failed=0
for pr in $PRS; do consider "$pr"; done
exit "$failed"
