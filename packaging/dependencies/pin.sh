#!/bin/sh
set -eu
repo=${GITHUB_REPOSITORY:?}
test -n "${GH_TOKEN:?Set SHINPI_DEPENDENCY_TOKEN}"
git fetch --no-tags origin refs/heads/main:refs/remotes/origin/main
git switch --detach origin/main
base=$(git rev-parse HEAD)
branch="shinpi-platform-$base"
existing=$(gh pr list --repo "$repo" --base main --state open --json headRefName --jq '[.[] | select(.headRefName | startswith("shinpi-platform-"))] | length')
test "$existing" -eq 0 || exit 0

ubuntu=$(curl -fsSL --retry 3 https://changelogs.ubuntu.com/meta-release-lts |
    awk '/^Version: [0-9]+\.[0-9]+.* LTS$/ { split($2, parts, "."); version=parts[1] "." parts[2] } /^Supported: 1$/ && version != "" { print version; version="" }' |
    sort -V | tail -1)
fedora=$(gh api repos/docker-library/official-images/contents/library/fedora -H 'Accept: application/vnd.github.raw+json' |
    sed -nE 's/^Tags: ([0-9]+), latest$/\1/p')
flatpak=$(flatpak remote-ls --user --runtime --arch=x86_64 --columns=application,branch flathub |
    awk '$1 == "org.freedesktop.Platform" && $2 ~ /^[0-9][0-9]\.[0-9][0-9]$/ { print $2 }' | sort -V | tail -1)
printf '%s\n' "$ubuntu" | grep -Eq '^[0-9]{2}\.04$'
printf '%s\n' "$fedora" | grep -Eq '^[0-9]+$'
printf '%s\n' "$flatpak" | grep -Eq '^[0-9]{2}\.[0-9]{2}$'
runners=$(gh api repos/actions/runner-images/contents/README.md -H 'Accept: application/vnd.github.raw+json')
printf '%s\n' "$runners" | grep -Fq "ubuntu-$ubuntu"
printf '%s\n' "$runners" | grep -Fq "ubuntu-$ubuntu-arm"

sed -i -E "s/(runs-on: ubuntu-)[0-9]{2}\.04/\1$ubuntu/" .github/workflows/*.yml
sed -i -E "s/(ubuntu:)[0-9]{2}\.04/\1$ubuntu/g; s/(fedora:)[0-9]+/\1$fedora/g" .github/workflows/appimage-smoke.yml
sed -i -E "s/(\x22runtime-version\x22: \x22)[0-9]{2}\.[0-9]{2}/\1$flatpak/" packaging/flatpak/io.github.yrmuq.shinpi.json
"$SHINPI_TOOLS" pin-tool
git diff --quiet && exit 0

git add -- .github/workflows packaging/flatpak/io.github.yrmuq.shinpi.json packaging/appimage/build.sh
git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit -m 'Update pinned build and test platforms'
gh auth setup-git
remote=$(git ls-remote origin "refs/heads/$branch" | cut -f1)
if [ -n "$remote" ]; then
    git fetch --no-tags origin "refs/heads/$branch"
    git diff --quiet FETCH_HEAD HEAD
else
    git push origin "HEAD:refs/heads/$branch"
fi
gh pr create --repo "$repo" --base main --head "$branch" \
    --title 'Update pinned build and test platforms' \
    --body 'Refresh the supported Ubuntu LTS runners, smoke-test images, Flatpak runtime, and available AppImage tooling pins.'
