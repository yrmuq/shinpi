#!/bin/sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"
report=$(realpath -m "${1:?output directory required}")
refs() {
    git fetch --no-tags origin main dev deps >&2
    git rev-parse origin/main origin/dev origin/deps
}

previous=$(refs)
source=$(git rev-parse origin/dev)
worktree=$(mktemp -d)
git worktree add --detach "$worktree" "$source"
trap 'git worktree remove "$worktree"' EXIT
sh packaging/security/trivy.sh "$worktree" "$source" "$report"
node packaging/security/report.mjs release "$report" "$source" "$report/findings.json"
test "$(refs)" = "$previous" ||
    { echo 'Repository branches moved; run a fresh pre-merge scan.' >&2; exit 1; }
