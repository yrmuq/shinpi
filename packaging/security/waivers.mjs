import { execFileSync } from 'node:child_process';
import { existsSync, lstatSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { scanFindings } from './report.mjs';

export function expiry(entry) {
    const value = entry.expired_at;
    const time = Date.parse(`${value}T00:00:00Z`);
    if (typeof value !== 'string' || !Number.isFinite(time) ||
        new Date(time).toISOString().slice(0, 10) !== value) {
        throw new Error(`Invalid expired_at for ${entry.id}`);
    }
    return time;
}

function readPolicy(file) {
    if (!existsSync(file)) return [];
    if (!lstatSync(file).isFile()) throw new Error('Waiver policy must be a regular file');
    const data = execFileSync('yq', ['-o=json', '.', file], { encoding: 'utf8' });
    const entries = JSON.parse(data)?.vulnerabilities ?? [];
    if (!Array.isArray(entries)) throw new Error('Expected a vulnerabilities list in the waiver policy');
    return entries;
}

export function removableWaivers(entries, findings, now = Date.now()) {
    const reported = new Set(findings.map(finding => finding.id));
    return entries.flatMap((entry, index) => expiry(entry) < now || !reported.has(entry.id) ? [index] : []);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const [mode, file, report, argument] = process.argv.slice(2);
    const entries = readPolicy(file);
    if (mode === 'prepare') {
        const now = Date.now();
        for (const entry of entries) {
            const scope = [entry.paths, entry.purls].filter(value => value !== undefined);
            if (typeof entry.id !== 'string' || !/^[\w.-]+$/.test(entry.id) ||
                typeof entry.statement !== 'string' || !entry.statement.trim() ||
                !scope.some(values => Array.isArray(values) && values.length) ||
                !scope.every(values => Array.isArray(values) &&
                    values.every(value => typeof value === 'string' && value.trim())) ||
                expiry(entry) > now + 30 * 86400000) {
                throw new Error('Each waiver requires an advisory, scope, reason and expiration within 30 days');
            }
        }
        writeFileSync(join(report, 'policy.json'), JSON.stringify(entries));
        if (entries.length) {
            // Trivy does not use statement for filtering, so carry the exact entry index in it.
            writeFileSync(argument, JSON.stringify({
                vulnerabilities: entries.map((entry, index) => ({
                    ...entry, expired_at: new Date(expiry(entry)).toISOString(), statement: `shinpi-waiver:${index}`,
                })),
            }));
        }
    } else if (mode === 'cleanup') {
        const contents = await scanFindings(report, argument);
        const indices = removableWaivers(entries, contents);
        if (indices.length) {
            const paths = indices.map(index => `.vulnerabilities[${index}]`).join(', ');
            execFileSync('yq', ['--inplace', `del(${paths})`, file]);
        }
    } else {
        throw new Error('Unknown waiver operation');
    }
}
