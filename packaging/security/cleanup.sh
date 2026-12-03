#!/bin/sh
set -eu

report=$(realpath "${1:?Report directory required}")
source=${2:?Scanned SHA required}
repo=${GITHUB_REPOSITORY:?}
root=$(git rev-parse --show-toplevel)
git fetch --no-tags origin refs/heads/deps:refs/remotes/origin/deps
base=$(git rev-parse origin/deps)
if [ "$source" != "$base" ]; then
    printf 'deps advanced since the scan. Waiver cleanup will use the next exact report.\n'
    exit 0
fi
git cat-file -e "$base:.trivyignore.yaml" 2>/dev/null || exit 0

scratch=$(mktemp -d)
worktree="$scratch/source"
cleanup() {
    git worktree remove --force "$worktree"
    rmdir "$scratch"
}
git worktree add --detach "$worktree" "$base"
trap cleanup EXIT
node "$root/packaging/security/waivers.mjs" cleanup "$worktree/.trivyignore.yaml" "$report" "$source"
git -C "$worktree" diff --quiet -- .trivyignore.yaml && exit 0

branch="shinpi-deps-waivers-$base"
existing=$(gh pr list --repo "$repo" --base deps --head "$branch" --state open --json number --jq '.[0].number // empty')
test -z "$existing" || exit 0
git -C "$worktree" add -- .trivyignore.yaml
tree=$(git -C "$worktree" write-tree)
remote=$(git ls-remote origin "refs/heads/$branch" | cut -f1)
if [ -n "$remote" ]; then
    git fetch --no-tags origin "refs/heads/$branch"
    test "$(git rev-parse 'FETCH_HEAD^{tree}')" = "$tree"
    test "$(git rev-parse 'FETCH_HEAD^')" = "$base"
else
    git -C "$worktree" -c user.name='github-actions[bot]' \
        -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
        commit -m 'Remove expired and obsolete Trivy waivers'
    gh auth setup-git
    git -C "$worktree" push origin "HEAD:refs/heads/$branch"
fi
gh pr create --repo "$repo" --base deps --head "$branch" \
    --title 'Remove expired and obsolete Trivy waivers' \
    --body 'Removes expired waivers and advisories absent from the complete Trivy report for the current deps commit.'
