import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const versionPattern = /^\d+\.\d+\.\d+$/;
const order = (left, right) => {
    const a = left.split('.').map(Number);
    const b = right.split('.').map(Number);
    return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
};

export async function scanFindings(directory, expected) {
    const source = (await readFile(join(directory, 'source-sha'), 'utf8')).trim();
    const scanned = Date.parse((await readFile(join(directory, 'scanned-at'), 'utf8')).trim());
    if (!/^[a-f0-9]{40}$/.test(expected) || source !== expected ||
        !Number.isFinite(scanned) || scanned > Date.now() ||
        Date.now() - scanned > 24 * 3600000) {
        throw new Error('The vulnerability report is stale or covers another commit');
    }
    const database = JSON.parse(await readFile(join(directory, 'database.json'), 'utf8'));
    const updated = Date.parse(database.UpdatedAt);
    const expires = Date.parse(database.NextUpdate);
    if (!Number.isFinite(updated) || !Number.isFinite(expires) ||
        updated > scanned || scanned - updated > 48 * 3600000 || expires < scanned) {
        throw new Error('The vulnerability report used stale or unverified data');
    }
    const raw = JSON.parse(await readFile(join(directory, 'trivy.json'), 'utf8'));
    if (raw.SchemaVersion !== 2 || !Array.isArray(raw.Results) ||
        !raw.Results.some(result => result.Type === 'cargo' &&
            /(?:^|\/)Cargo\.lock$/.test(result.Target) && result.Packages?.length)) {
        throw new Error('Trivy did not cover the project Cargo.lock');
    }
    return raw.Results.flatMap(result => (result.Vulnerabilities ?? []).map(item => {
        if (![item.VulnerabilityID, item.PkgName, item.InstalledVersion, item.Severity]
            .every(value => typeof value === 'string' && value.length)) {
            throw new Error('Incomplete Trivy finding');
        }
        return { id: item.VulnerabilityID, package: item.PkgName,
            installed: item.InstalledVersion, severity: item.Severity,
            target: result.Target, platform: result.Type,
            path: item.PkgPath, purl: item.PkgIdentifier?.PURL,
            registry: item.PkgIdentifier?.PURL?.startsWith('pkg:cargo/'),
            fixed: item.FixedVersion ?? '' };
    }));
}

export function matchedWaivers(findings, policy, gate, now = Date.now()) {
    if (gate.SchemaVersion !== 2 || !Array.isArray(gate.Results) ||
        !gate.Results.some(result => result.Type === 'cargo' && result.Packages?.length)) {
        throw new Error('Waiver evaluation did not cover Cargo.lock');
    }
    const key = item => JSON.stringify([item.id, item.package, item.installed, item.target,
        item.platform, item.path, item.purl]);
    const original = new Map(findings.map(item => [key(item), item]));
    const waived = new Map();
    for (const result of gate.Results) {
        for (const item of result.ExperimentalModifiedFindings ?? []) {
            const index = /^shinpi-waiver:(\d+)$/.exec(item.Statement)?.[1];
            const entry = policy[index];
            const finding = item.Finding;
            if (item.Status !== 'ignored' || item.Type !== 'vulnerability' ||
                !entry || entry.id !== finding?.VulnerabilityID) {
                throw new Error('Unexpected Trivy waiver result');
            }
            const matched = original.get(key({ id: finding.VulnerabilityID, package: finding.PkgName,
                installed: finding.InstalledVersion, target: result.Target, platform: result.Type,
                path: finding.PkgPath, purl: finding.PkgIdentifier?.PURL }));
            if (!matched) throw new Error('Waived finding was absent from the complete scan');
            if (Date.parse(`${entry.expired_at}T00:00:00Z`) >= now) waived.set(matched, entry);
        }
    }
    return waived;
}

export async function activeWaivers(directory, findings) {
    const policy = JSON.parse(await readFile(join(directory, 'policy.json'), 'utf8'));
    if (!Array.isArray(policy)) throw new Error('Invalid waiver metadata');
    if (!policy.length) return new Map();
    const gate = JSON.parse(await readFile(join(directory, 'gate.json'), 'utf8'));
    return matchedWaivers(findings, policy, gate);
}

export async function releasedFix(finding) {
    if (!finding.fixed) return null;
    if (finding.platform !== 'cargo' ||
        !/^[a-zA-Z0-9_-]+$/.test(finding.package) ||
        !versionPattern.test(finding.installed)) {
        throw new Error(`The released fix for ${finding.id} needs verification against its upstream`);
    }
    const versions = finding.fixed.split(',').map(version => version.trim());
    if (!versions.every(version => versionPattern.test(version))) {
        throw new Error(`Unsupported fix version for ${finding.id}`);
    }
    for (const version of versions.sort(order)) {
        if (order(version, finding.installed) <= 0) continue;
        const url = `https://crates.io/api/v1/crates/${finding.package}/${version}`;
        const response = await fetch(url, {
            headers: { 'User-Agent': 'yrmuq/shinpi CI vulnerability reporting' },
            signal: AbortSignal.timeout(15000),
        });
        if (response.status === 404) continue;
        if (!response.ok) throw new Error(`crates.io returned ${response.status} for ${finding.package}`);
        const crate = (await response.json()).version;
        if (crate?.num === version && crate.crate === finding.package && crate.yanked === false) {
            return version;
        }
    }
    return null;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const [mode, directory, expected, output] = process.argv.slice(2);
    const findings = await scanFindings(directory, expected);
    if (mode === 'rescan') {
        const [id, name, platform] = output.split(':');
        if (findings.some(item => item.id === id && item.package === name && item.platform === platform)) {
            throw new Error(`The proposed update still has ${id} in ${name} (${platform})`);
        }
    } else {
        const waivers = await activeWaivers(directory, findings);
        const checked = [];
        for (const item of findings) {
            let fix;
            try {
                fix = await releasedFix(item);
            } catch (error) {
                checked.push({ ...item, fix: null, error: error.message });
                continue;
            }
            checked.push({ ...item, fix, waiver: waivers.get(item) });
        }
        const lines = checked.map(item =>
            `${item.severity} ${item.id} ${item.package} ${item.installed} (${item.platform}, ${item.target}) → ${item.fix ?? item.error ?? 'no applicable released fix'}`);
        const blocking = checked.filter(item => item.fix && ['HIGH', 'CRITICAL'].includes(item.severity));
        const exceptions = [...new Set(blocking.filter(item => item.waiver).map(item => item.waiver))];
        const summary = [lines.join('\n') || 'No vulnerabilities found.', ...exceptions.map(entry =>
            `Waiver for ${entry.id} (expires ${entry.expired_at}): ${entry.statement.replace(/\s+/g, ' ')}`)].join('\n');
        console.log(summary);
        if (process.env.GITHUB_STEP_SUMMARY) {
            await writeFile(process.env.GITHUB_STEP_SUMMARY, `${summary}\n`, { flag: 'a' });
        }
        if (output) await writeFile(output, JSON.stringify(checked));
        if (checked.some(item => item.error)) throw new Error('The fix verification is incomplete');
        if (mode === 'release' && blocking.some(item => !item.waiver)) {
            throw new Error('The release has HIGH/CRITICAL vulnerabilities with released fixes');
        }
    }
}
