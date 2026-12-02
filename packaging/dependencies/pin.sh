#!/bin/sh
set -eu

: "${GH_TOKEN:?Set SHINPI_DEPENDENCY_TOKEN to a repository token with contents and pull requests write access}"
git fetch origin deps:refs/remotes/origin/deps
branch=shinpi-deps-pin-appimagetool
pr=$(gh pr list --repo "$GITHUB_REPOSITORY" --state open --base deps --head "$branch" --json number --jq '.[0].number // empty')
if [ -n "$pr" ]; then
    printf 'Pin update is already pending in PR #%s.\n' "$pr"
    exit 0
fi
git switch --detach origin/deps
before=$(git rev-parse HEAD)
"$SHINPI_TOOLS" pin-tool
git diff --quiet -- packaging/appimage/build.sh && exit 0
git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
git add -- packaging/appimage/build.sh
git commit -m 'Update the pinned appimagetool'
gh auth setup-git
# If a prior run pushed the same patch before opening its PR, retain that branch.
git fetch origin
if git show-ref --verify --quiet "refs/remotes/origin/$branch"; then
    git diff --quiet HEAD "origin/$branch" ||
        { echo "A different pin update already exists on $branch" >&2; exit 1; }
    git merge-base --is-ancestor "$before" "origin/$branch" ||
        { echo "Existing pin update is based on an older deps" >&2; exit 1; }
else
    git push origin "HEAD:refs/heads/$branch"
fi
gh pr create --repo "$GITHUB_REPOSITORY" --base deps --head "$branch" \
    --title 'Update the pinned appimagetool' --body 'Refresh the verified appimagetool download pin.'
