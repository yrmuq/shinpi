#!/bin/sh
set -eu
before=${1:-}
after=${2:?HEAD required}
case "$before" in
    ''|0000000000000000000000000000000000000000) before=$(git mktree </dev/null) ;;
esac
status=0
git diff --quiet --no-renames "$before" "$after" -- . \
    ':(exclude)README.md' ':(exclude)VERSION' ':(exclude)renovate.json' ':(exclude).trivyignore.yaml' \
    ':(exclude).github/**' ':(exclude)docs/**' ':(exclude)chit/**' ':(exclude)assets/**' || status=$?
case "$status" in
    0) printf 'false\n' ;;
    1) printf 'true\n' ;;
    *) exit "$status" ;;
esac
