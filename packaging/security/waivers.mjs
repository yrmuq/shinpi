import { execFileSync } from 'node:child_process';
import { scanFindings } from './report.mjs';

const [mode, policy, report, sha] = process.argv.slice(2);
if (mode !== 'cleanup') throw new Error('Expected waiver cleanup');
const findings = await scanFindings(report, sha);
const entries = JSON.parse(execFileSync('yq', ['-o=json', '.vulnerabilities // []', policy], { encoding: 'utf8' }));
const reported = new Set(findings.map(finding => finding.id));
const expired = JSON.parse(execFileSync('yq', [
    '-o=json', '[.vulnerabilities | to_entries | .[] | select(.value.expired_at <= now) | .key]', policy,
], { encoding: 'utf8' }));
const removable = entries.flatMap((entry, index) => expired.includes(index) || !reported.has(entry.id) ? [index] : []);
if (removable.length) {
    const paths = removable.map(index => `.vulnerabilities[${index}]`).join(', ');
    execFileSync('yq', ['--inplace', `del(${paths})`, policy]);
}
