import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { scanFindings, releasedFix, activeWaivers } from './report.mjs';
import { compatibleUpdate } from '../dependencies/auto-merge.mjs';

const [report, expected] = process.argv.slice(2);
const repo = process.env.GITHUB_REPOSITORY;
if (!repo || !/^[\w.-]+\/[\w.-]+$/.test(repo)) throw new Error('Invalid repository');

function run(program, args, dir = process.cwd(), env = process.env) {
    return execFileSync(program, args, { cwd: dir, env, encoding: 'utf8' }).trim();
}

function versions(lock, name) {
    return lock.split(/^\[\[package\]\]$/m).slice(1)
        .filter(entry => entry.match(/^name = "([^"]+)"$/m)?.[1] === name)
        .map(entry => entry.match(/^version = "([^"]+)"$/m)?.[1]);
}

const allFindings = await scanFindings(report, expected);
const waivers = await activeWaivers(report, allFindings);
const findings = allFindings.filter(item => !waivers.has(item));
if (!findings.some(item => item.fixed)) process.exit(0);
if (!process.env.GH_TOKEN) throw new Error('Missing SHINPI_DEPENDENCY_TOKEN');
run('git', ['fetch', 'origin', 'refs/heads/main:refs/remotes/origin/main']);
const base = run('git', ['rev-parse', 'origin/main']);
if (base !== expected) {
    console.log('main advanced since the scan. Trivy will rescan before proposing changes.');
    process.exit(0);
}
const lock = run('git', ['show', `${base}:Cargo.lock`]);
const listing = run('gh', ['api', '--paginate', `repos/${repo}/pulls?state=open&base=main&per_page=100`,
    '--jq', '.[] | {number, headRefName: .head.ref}']);
const open = listing ? listing.split('\n').map(line => JSON.parse(line)) : [];
const known = [];
for (const pr of open) {
    run('git', ['fetch', '--no-tags', 'origin', `refs/pull/${pr.number}/head`]);
    known.push({ ...pr, lock: run('git', ['show', 'FETCH_HEAD:Cargo.lock']) });
}
const cargoEnv = { ...process.env };
delete cargoEnv.GH_TOKEN;
delete cargoEnv.GITHUB_TOKEN;
const processed = new Set();
const scratch = mkdtempSync(join(tmpdir(), 'shinpi-security-'));
let failed = false;
try {
    for (const item of findings) {
        const fix = await releasedFix(item);
        if (!fix) continue;
        if (!/^[\w.-]+$/.test(item.id)) throw new Error('Invalid advisory ID');
        if (!/(?:^|\/)Cargo\.lock$/.test(item.target) ||
            item.platform !== 'cargo') throw new Error('Unsupported dependency manifest');
        if (!versions(lock, item.package).includes(item.installed)) continue;
        const key = `${item.package}@${item.installed}`;
        if (processed.has(key)) continue;
        if (known.some(pr => {
            const updated = versions(pr.lock, item.package);
            return updated.includes(fix) && !updated.includes(item.installed);
        })) continue;

        const branch = `shinpi-trivy-${item.id.toLowerCase()}-${item.package.toLowerCase()}`;
        if (open.some(pr => pr.headRefName === branch)) continue;
        const dir = join(scratch, 'checkout');
        run('git', ['worktree', 'add', '--detach', dir, base]);
        try {
            const updates = ['update', '--package', key, '--precise', fix];
            try {
                run('cargo', updates, dir, cargoEnv);
            } catch (error) {
                if (compatibleUpdate(item.installed, fix)) throw error;
                const workspace = JSON.parse(run('cargo', ['metadata', '--no-deps', '--format-version', '1'], dir, cargoEnv));
                const owners = workspace.packages.filter(owner => owner.dependencies.some(edge =>
                    edge.name === item.package && edge.rename === null && edge.kind === null && edge.target === null));
                if (!owners.length) throw new Error('The required major update is constrained by an upstream dependency');
                for (const owner of owners) {
                    run('cargo', ['add', '--package', owner.name, `${item.package}@${fix}`], dir, cargoEnv);
                }
            }
            const changed = run('git', ['diff', '--name-only'], dir).split('\n');
            const supported = new Set(['Cargo.lock', 'Cargo.toml', 'packaging/tools/Cargo.toml']);
            const updated = versions(run('cat', ['Cargo.lock'], dir), item.package);
            if (!changed.includes('Cargo.lock') || changed.some(path => !supported.has(path)) ||
                !updated.includes(fix) || updated.includes(item.installed)) {
                throw new Error('Cargo could not apply the released fix to the affected version');
            }
            run('git', ['add', '--', ...changed], dir);
            run('git', ['-c', 'user.name=github-actions[bot]', '-c',
                'user.email=41898282+github-actions[bot]@users.noreply.github.com', 'commit',
                '-m', `Fix ${item.id} in ${item.package}`], dir);
            run('gh', ['auth', 'setup-git'], dir);
            run('git', ['push', 'origin', `HEAD:refs/heads/${branch}`], dir);
            const body = `Updates ${item.package} from ${item.installed} to ${fix} on main.\n\n` +
                `<!-- shinpi-trivy:${item.id}:${item.package}:${item.platform} -->\n` +
                `<!-- shinpi-trivy-versions:${item.installed}:${fix} -->`;
            run('gh', ['pr', 'create', '--repo', repo, '--base', 'main', '--head', branch,
                '--title', `Fix ${item.id} in ${item.package}`, '--body', body], dir);
            processed.add(key);
        } catch (error) {
            failed = true;
            console.error(`${item.id} ${item.package}: ${error.message}`);
        } finally {
            run('git', ['worktree', 'remove', '--force', dir]);
        }
    }
} finally {
    rmSync(scratch, { recursive: true, force: true });
}
if (failed) process.exitCode = 1;
