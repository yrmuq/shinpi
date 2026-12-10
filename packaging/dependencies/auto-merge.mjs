import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

const actionRef = /^\s*(?:-\s+)?uses:\s*([\w./-]+)@([a-f0-9]{40})\s+# (v\d+\.\d+\.\d+)\s*$/;
const semver = /^(\d+)\.(\d+)\.(\d+)(?:\+[\w.-]+)?$/;

export function compatibleUpdate(before, after) {
    const old = semver.exec(before), next = semver.exec(after);
    if (!old || !next) return false;
    const [major, minor, patch] = old.slice(1).map(Number);
    const [newMajor, newMinor, newPatch] = next.slice(1).map(Number);
    return major === newMajor && (major > 0
        ? newMinor > minor || (newMinor === minor && newPatch >= patch)
        : newMinor === minor && (minor > 0 ? newPatch >= patch : newPatch === patch));
}

function run(program, args, options = {}) {
    return execFileSync(program, args, { encoding: 'utf8', ...options }).trim();
}

function toml(source) {
    return JSON.parse(run('yq', ['-p=toml', '-o=json', '.', '-'], { input: source }));
}

function compatibleLock(old, next) {
    const versions = new Map();
    for (const { name, version, source } of next.package) {
        const key = JSON.stringify([name, source]);
        versions.set(key, [...(versions.get(key) ?? []), version]);
    }
    const previous = new Map();
    for (const { name, version, source } of old.package) {
        const key = JSON.stringify([name, source]);
        previous.set(key, [...(previous.get(key) ?? []), version]);
    }
    for (const [key, list] of previous) {
        const changed = (versions.get(key) ?? []).filter(version => !list.includes(version));
        if (changed.some(version => !list.some(prior => compatibleUpdate(prior, version)))) return false;
    }
    return true;
}

function safeManifest(old, next) {
    const dependencyKeys = ['dependencies', 'dev-dependencies', 'build-dependencies'];
    for (const key of dependencyKeys) {
        const before = old[key] ?? {}, after = next[key] ?? {};
        if (Object.keys(before).sort().join() !== Object.keys(after).sort().join()) return false;
        for (const name of Object.keys(before)) {
            const metadata = value => typeof value === 'string' ? { version: value } : value;
            const { version: oldVersion, ...oldFields } = metadata(before[name]);
            const { version: newVersion, ...newFields } = metadata(after[name]);
            if (JSON.stringify(oldFields) !== JSON.stringify(newFields)) return false;
            if (oldVersion !== newVersion) {
                const exact = value => {
                    const parts = value?.replace(/^[~^=]/, '').split('.') ?? [];
                    return parts.length && parts.every(part => /^\d+$/.test(part))
                        ? [...parts, '0', '0'].slice(0, 3).join('.') : '';
                };
                if (!compatibleUpdate(exact(oldVersion), exact(newVersion))) return false;
            }
        }
        delete old[key];
        delete next[key];
    }
    return JSON.stringify(old) === JSON.stringify(next);
}

function safeActions(before, after) {
    const old = before.split('\n'), next = after.split('\n');
    if (old.length !== next.length) return false;
    return old.every((line, index) => {
        if (line === next[index]) return true;
        const prior = actionRef.exec(line), proposed = actionRef.exec(next[index]);
        if (!prior || !proposed || prior[1] !== proposed[1] ||
            !compatibleUpdate(prior[3].slice(1), proposed[3].slice(1))) return false;
        const sha = run('gh', ['api', `repos/${proposed[1]}/commits/${proposed[3]}`, '--jq', '.sha']);
        return proposed[2] === sha;
    });
}

const workflow = /^\.github\/(?:workflows\/[\w-]+\.ya?ml|actions\/[\w-]+\/action\.ya?ml)$/;

function safePullRequest(mode, main, head) {
    const raw = run('git', ['diff', '--name-status', '--no-renames', main, head]);
    if (!raw) return false;
    const changed = raw.split('\n').map(line => line.split('\t'));
    if (changed.some(([operation]) => operation !== 'M')) return false;
    return changed.every(([, path]) => {
        if (mode === 'waiver') return path === '.trivyignore.yaml';
        if (mode === 'platform') {
            return workflow.test(path) || path === 'packaging/flatpak/io.github.yrmuq.shinpi.json' ||
                path === 'packaging/appimage/build.sh';
        }
        if (path === 'Cargo.lock') {
            return compatibleLock(toml(run('git', ['show', `${main}:${path}`])),
                toml(run('git', ['show', `${head}:${path}`])));
        }
        if (path === 'Cargo.toml' || path === 'packaging/tools/Cargo.toml') {
            return safeManifest(toml(run('git', ['show', `${main}:${path}`])),
                toml(run('git', ['show', `${head}:${path}`])));
        }
        if (workflow.test(path) && mode === 'dependabot') {
            return safeActions(run('git', ['show', `${main}:${path}`]),
                run('git', ['show', `${head}:${path}`]));
        }
        return false;
    });
}

function sync(repository) {
    run('gh', ['workflow', 'run', 'sync-dev.yml', '--repo', repository, '--ref', 'main']);
}

function mergeUpdates() {
    const { GITHUB_REPOSITORY: repo, DEPENDENCY_ACTOR: actor, CHECKED_HEAD: checked } = process.env;
    if (!repo || !/^[a-f0-9]{40}$/.test(checked ?? '')) throw new Error('Missing checked PR source');
    const api = (path, ...args) => run('gh', ['api', `repos/${repo}/${path}`, ...args]);
    const rules = JSON.parse(api('rules/branches/main'));
    if (!rules.some(rule => rule.type === 'required_status_checks' && rule.parameters.strict_required_status_checks_policy &&
        rule.parameters.required_status_checks.some(check => check.context === 'check'))) {
        throw new Error('Enable the strict check status on main before merging dependency PRs');
    }
    const listing = api('pulls?state=open&base=main&per_page=100', '--paginate', '--jq', '.[]');
    for (const json of listing.split('\n').filter(Boolean)) {
        const pr = JSON.parse(json);
        if (pr.draft || pr.head.repo?.full_name !== repo || pr.head.sha !== checked) continue;
        const mode = pr.user.login === 'dependabot[bot]' ? 'dependabot'
            : pr.user.login !== actor ? null
            : pr.head.ref.startsWith('shinpi-trivy-') ? 'triage'
            : pr.head.ref.startsWith('shinpi-waivers-') ? 'waiver'
            : pr.head.ref.startsWith('shinpi-platform-') ? 'platform'
            : null;
        if (!mode) continue;
        if (mode === 'triage') {
            const versions = /^<!-- shinpi-trivy-versions:([^:]+):([^:]+) -->$/m.exec(pr.body ?? '');
            if (!versions || !compatibleUpdate(versions[1], versions[2])) continue;
        }
        const state = JSON.parse(run('gh', ['pr', 'view', String(pr.number), '--repo', repo,
            '--json', 'mergeStateStatus,headRefOid']));
        if (state.headRefOid !== checked || state.mergeStateStatus !== 'CLEAN') continue;
        run('git', ['fetch', '--no-tags', 'origin', 'refs/heads/main:refs/remotes/origin/main',
            `refs/pull/${pr.number}/head`]);
        if (run('git', ['rev-parse', 'FETCH_HEAD']) !== checked) continue;
        const main = run('git', ['rev-parse', 'origin/main']);
        if (main !== run('git', ['merge-base', main, checked])) continue;
        if (!safePullRequest(mode, main, checked)) {
            console.log(`PR #${pr.number} requires manual review.`);
            continue;
        }
        run('gh', ['pr', 'merge', String(pr.number), '--repo', repo, '--merge', '--match-head-commit', checked]);
        sync(repo);
    }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) mergeUpdates();
