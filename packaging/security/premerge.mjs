import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { scanFindings } from './report.mjs';

const repository = process.env.GITHUB_REPOSITORY;
const merge = process.argv[2];
if (!/^[0-9a-f]{40}$/.test(merge)) throw new Error('Expected the merge source SHA');
const run = (program, ...args) => execFileSync(program, args, { encoding: 'utf8' }).trim();
const dev = run('git', 'rev-parse', `${merge}^2`);
const listing = run('gh', 'api',
    `repos/${repository}/actions/workflows/trivy.yml/runs?event=workflow_dispatch&branch=dev&head_sha=${dev}&status=success`);
const mergedAt = Date.parse(run('git', 'show', '-s', '--format=%cI', merge));
const scan = JSON.parse(listing).workflow_runs.find(item => item.head_sha === dev &&
    item.conclusion === 'success' && Date.parse(item.updated_at) <= mergedAt &&
    item.display_title === `Trivy pre-merge ${dev}`);
if (!scan) throw new Error(`Missing a successful pre-merge Trivy run on ${dev}`);
const report = mkdtempSync(join(tmpdir(), 'shinpi-premerge-'));
try {
    run('gh', 'run', 'download', String(scan.id), '--name', 'trivy-report', '--dir', report);
    await scanFindings(report, dev, mergedAt);
} finally {
    rmSync(report, { recursive: true, force: true });
}
