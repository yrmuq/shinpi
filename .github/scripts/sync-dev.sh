#!/bin/sh
set -eu
git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
for attempt in 1 2; do
    git fetch --no-tags origin refs/heads/main:refs/remotes/origin/main refs/heads/dev:refs/remotes/origin/dev
    before=$(git rev-parse origin/dev)
    if git merge-base --is-ancestor origin/main "$before"; then
        if [ "$REFRESH" = true ]; then
            gh workflow run dev.yml --ref dev -f refresh=true
        fi
        exit 0
    fi
    git switch --detach "$before"
    if ! git merge --no-ff origin/main -m 'Merge main into dev'; then
        git merge --abort
        printf 'Automatic main to dev sync stopped on a merge conflict.\n' >&2
        exit 1
    fi
    if git push origin HEAD:refs/heads/dev; then
        gh workflow run dev.yml --ref dev -f "before=$before" -f "refresh=$REFRESH"
        exit 0
    fi
done
exit 1
