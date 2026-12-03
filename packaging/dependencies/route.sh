#!/bin/sh
set -eu

repo=${GITHUB_REPOSITORY:?}
bot='dependabot[bot]'
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

only_action_refs() {
    git diff --unified=0 "$1" "$2" -- "$3" | awk '
        /^diff --git / || /^index / || /^--- / || /^\+\+\+ / { next }
        /^[+-]/ {
            mark=substr($0,1,1)
            line=substr($0,2)
            if (line !~ /^[[:space:]]*(-[[:space:]]+)?uses:[[:space:]]+[^[:space:]@]+@[^[:space:]]+([[:space:]]+#.*)?$/) {
                bad=1
                next
            }
            sub(/^[[:space:]]*(-[[:space:]]+)?uses:[[:space:]]+/, "", line)
            sub(/@.*/, "", line)
            if (mark == "-") old[++removed]=line
            else new[++added]=line
        }
        END {
            if (removed != added || !added) bad=1
            for (i=1; i<=removed; i++) if (old[i] != new[i]) bad=1
            exit bad
        }'
}

route() {
    pr=$1
    case "$pr" in ''|*[!0-9]*) return 1 ;; esac
    metadata=$(gh api "repos/$repo/pulls/$pr")
    if ! printf '%s\n' "$metadata" | jq -e --arg repo "$repo" '
        .state == "open" and (.draft | not) and .head.repo.full_name == $repo
    ' >/dev/null; then
        return 0
    fi
    author=$(printf '%s\n' "$metadata" | jq -er '.user.login')
    head=$(printf '%s\n' "$metadata" | jq -er '.head.sha')
    if [ -n "${CHECKED_HEAD:-}" ] && [ "$head" != "$CHECKED_HEAD" ]; then
        return 0
    fi
    ref=$(printf '%s\n' "$metadata" | jq -er '.head.ref')
    base=$(printf '%s\n' "$metadata" | jq -er '.base.ref')

    if [ "$base" = deps ]; then
        case "$author:$ref" in
            "$bot":*) ;;
            "${DEPENDENCY_ACTOR:-}":shinpi-deps-pin-appimagetool|"${DEPENDENCY_ACTOR:-}":shinpi-deps-security-*|"${DEPENDENCY_ACTOR:-}":shinpi-deps-trivy-*|"${DEPENDENCY_ACTOR:-}":shinpi-deps-waivers-*)
                test -n "${DEPENDENCY_ACTOR:-}" || return 0 ;;
            *) return 0 ;;
        esac
        merge "$pr" "$head"
        return
    fi
    if [ "$base" != main ] || [ "$author" != "$bot" ]; then
        return 0
    fi
    security "$pr" "$head"
}

merge() {
    number=$1
    expected=$2
    rules=$(gh api "repos/$repo/rules/branches/deps")
    if ! printf '%s\n' "$rules" | jq -e '
        any(.[]; .type == "required_status_checks"
            and .parameters.strict_required_status_checks_policy == true
            and any(.parameters.required_status_checks[]; .context == "check"))
    ' >/dev/null; then
        echo 'Configure a strict required check on deps before enabling dependency merges.' >&2
        return 1
    fi
    # GitHub enforces merge requirements and queues PRs with pending checks.
    gh pr merge "$number" --repo "$repo" --auto --merge --match-head-commit "$expected"
}

close_current() {
    live=$(gh api "repos/$repo/pulls/$number" --jq '.base.ref + ":" + .head.sha')
    test "$live" = "main:$candidate"
    current_deps=$(git ls-remote origin refs/heads/deps | cut -f1)
    test "$current_deps" = "$(git rev-parse origin/deps)"
    gh pr close "$number" --repo "$repo" --delete-branch
}

cargo_fixes_are_covered() {
    [ "$only_cargo" = true ] && [ "$unknown_dependency" = false ] &&
        [ -n "${DEPENDENCY_TOKEN:-}" ] && [ -n "${SHINPI_TOOLS:-}" ] || return 1
    GH_TOKEN="$DEPENDENCY_TOKEN" gh api --paginate "repos/$repo/dependabot/alerts?per_page=100" \
        > "$scratch/alerts-pages" || return 1
    jq -s 'add // []' "$scratch/alerts-pages" > "$scratch/alerts" || return 1
    "$SHINPI_TOOLS" check-dependency-advisories "$candidate" < "$scratch/alerts"
}

security() {
    number=$1
    expected=$2
    git fetch --no-tags origin main:refs/remotes/origin/main deps:refs/remotes/origin/deps
    git fetch --no-tags origin "refs/pull/$number/head"
    candidate=$(git rev-parse FETCH_HEAD)
    test "$candidate" = "$expected"
    ancestor=$(git merge-base origin/main "$candidate")
    git diff --name-status --no-renames "$ancestor" "$candidate" > "$scratch/changed"

    set --
    mixed=false
    unknown_dependency=false
    only_cargo=true
    tab=$(printf '\t')
    while IFS="$tab" read -r status path; do
        valid=false
        if [ "$status" = M ]; then
            case "$path" in
                Cargo.toml|Cargo.lock|packaging/tools/Cargo.toml) valid=true ;;
                */Cargo.toml|*/Cargo.lock) only_cargo=false; valid=true ;;
                .github/workflows/*.yml|.github/workflows/*.yaml|.github/actions/*/action.yml|.github/actions/*/action.yaml)
                    only_cargo=false
                    if only_action_refs "$ancestor" "$candidate" "$path"; then valid=true; fi ;;
            esac
        fi
        if [ "$valid" = true ]; then
            set -- "$@" "$path"
        else
            mixed=true
            case "$path" in
                *.md|assets/*) ;;
                *) unknown_dependency=true ;;
            esac
        fi
    done < "$scratch/changed"
    if [ "$#" -eq 0 ]; then
        echo "No supported dependency update found in PR #$number." >&2
        return 1
    fi

    git diff --binary "$ancestor" "$candidate" -- "$@" > "$scratch/fix.patch"
    export GIT_INDEX_FILE="$scratch/index"
    rm -f "$GIT_INDEX_FILE"
    git read-tree origin/deps
    tree=
    if git apply --cached --3way "$scratch/fix.patch"; then
        tree=$(git write-tree)
    fi
    unset GIT_INDEX_FILE
    if [ "$tree" = "$(git rev-parse 'origin/deps^{tree}')" ] && [ "$unknown_dependency" = false ]; then
        close_current
        return
    fi
    if cargo_fixes_are_covered; then
        close_current
        return
    fi
    if [ -z "$tree" ] || [ "$tree" = "$(git rev-parse 'origin/deps^{tree}')" ]; then
        echo "Cannot verify all dependency fixes from PR #$number on deps." >&2
        return 1
    fi

    : "${DEPENDENCY_TOKEN:?Set SHINPI_DEPENDENCY_TOKEN to retarget or replace PRs automatically}"
    if [ "$mixed" = false ]; then
        GH_TOKEN="$DEPENDENCY_TOKEN" gh pr edit "$number" --repo "$repo" --base deps
        return
    fi

    branch="shinpi-deps-security-$number"
    existing=$(gh pr list --repo "$repo" --head "$branch" --base deps --state open --json number --jq '.[0].number // empty')
    if [ -n "$existing" ]; then
        printf 'Replacement PR #%s already covers PR #%s.\n' "$existing" "$number"
        return
    fi
    commit=$(git -c user.name='github-actions[bot]' \
        -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
        commit-tree "$tree" -p origin/deps -m "Apply dependency changes from PR #$number")
    GH_TOKEN="$DEPENDENCY_TOKEN" gh auth setup-git
    GH_TOKEN="$DEPENDENCY_TOKEN" git push origin "$commit:refs/heads/$branch"
    GH_TOKEN="$DEPENDENCY_TOKEN" gh pr create --repo "$repo" --base deps --head "$branch" \
        --title "Apply dependency changes from PR #$number" \
        --body "Apply the dependency files from #$number. The original PR remains open until all fixes are verified."
}

if [ -n "${PR_NUMBER:-}" ]; then
    route "$PR_NUMBER"
else
    gh api --paginate "repos/$repo/pulls?state=open&per_page=100" --jq '.[]' > "$scratch/open"
    jq -r --arg head "${CHECKED_HEAD:-}" 'select($head == "" or .head.sha == $head) | .number' \
        "$scratch/open" > "$scratch/prs"
    status=0
    while IFS= read -r number; do
        PR_NUMBER="$number" sh "$0" || status=1
    done < "$scratch/prs"
    exit "$status"
fi
