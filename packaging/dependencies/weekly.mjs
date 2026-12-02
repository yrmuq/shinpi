import { execFileSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const weekMs = 7 * 86400000;
const branch = 'refs/heads/deps';

export function weeklySource(created, activity, head) {
    const cutoff = new Date(created);
    if (!Number.isFinite(cutoff.getTime())) throw new Error('Invalid workflow creation time');
    const start = cutoff.getTime();
    cutoff.setUTCDate(cutoff.getUTCDate() - (cutoff.getUTCDay() + 2) % 7);
    cutoff.setUTCHours(17, 0, 0, 0);
    if (cutoff.getTime() > start) cutoff.setTime(cutoff.getTime() - weekMs);
    if (activity[0]?.after !== head) throw new Error('GitHub activity does not yet match the deps branch');
    const previous = cutoff.getTime() - weekMs;
    const candidate = activity.find(event => Date.parse(event.timestamp) <= cutoff.getTime());
    if (!candidate) throw new Error('No recorded deps commit at the cutoff');
    const unchanged = Date.parse(candidate.timestamp) <= previous ||
        candidate.after === activity.find(event => Date.parse(event.timestamp) <= previous)?.after;
    if (!/^[0-9a-f]{40}$/.test(candidate.after) || /^0+$/.test(candidate.after)) {
        throw new Error('No deps branch at the cutoff');
    }
    return { cutoff: cutoff.toISOString().slice(0, 10), source: unchanged ? '' : candidate.after };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const run = (program, ...args) => execFileSync(program, args, { encoding: 'utf8' }).trim();
    const { GITHUB_REPOSITORY: repo, GITHUB_RUN_ID: id, GITHUB_OUTPUT: output } = process.env;
    const created = run('gh', 'api', `repos/${repo}/actions/runs/${id}`, '--jq', '.created_at');
    const log = run('gh', 'api', '--paginate', '--jq', '.[] | {after,timestamp}',
        `repos/${repo}/activity?ref=${encodeURIComponent(branch)}&direction=desc&per_page=100`);
    const activity = log ? log.split('\n').map(line => JSON.parse(line)) : [];
    const head = run('git', 'ls-remote', '--exit-code', 'origin', branch).split('\t')[0];
    const { cutoff, source } = weeklySource(created, activity, head);
    appendFileSync(output, `cutoff=${cutoff}\nsource=${source}\n`);
    console.log(`Friday cutoff ${cutoff} 17:00 UTC: ${source || 'no changes since last week'}`);
}
