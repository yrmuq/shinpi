import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const assetName = 'shinpi-x86_64.AppImage';
const repo = 'yrmuq/shinpi';

function version(tag) {
    return /^v(\d+)\.(\d+)\.(\d+)$/.exec(tag)?.slice(1).map(Number);
}

function compare(first, second) {
    const a = version(first);
    const b = version(second);
    return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
}

export function assignUpdates(releases) {
    const published = releases.filter(item => version(item.tag_name) && !item.draft &&
        item.assets.some(asset => asset.name === assetName) &&
        item.assets.some(asset => asset.name === `${assetName}.zsync`))
        .sort((a, b) => compare(b.tag_name, a.tag_name));
    const newest = published[0];
    return published.filter(item => item.prerelease)
        .map(item => [item.tag_name, compare(newest.tag_name, item.tag_name) > 0 ? newest : item]);
}

function checksum(bytes, algorithm) {
    return createHash(algorithm).update(bytes).digest('hex');
}

export function updateControl(binary, control, url) {
    const end = control.indexOf('\n\n');
    if (end < 0) throw new Error('Missing zsync header delimiter');
    const header = control.subarray(0, end).toString('utf8');
    const fields = Object.fromEntries(header.split('\n').map(line => line.split(/: (.*)/).slice(0, 2)));
    if (fields.Filename !== assetName || Number(fields.Length) !== binary.length ||
        fields['SHA-1'] !== checksum(binary, 'sha1') ||
        header.split('\n').filter(line => line.startsWith('URL: ')).length !== 1) {
        throw new Error('AppImage and zsync file do not match');
    }
    const updated = header.replace(/^URL: .+$/m, `URL: ${url}`);
    return Buffer.concat([Buffer.from(updated), control.subarray(end)]);
}

function fetchPair(release) {
    const releaseUrl = `https://github.com/${repo}/releases/download/${release.tag_name}/`;
    const fetch = name => {
        const asset = release.assets.find(item => item.name === name);
        const url = `${releaseUrl}${name}`;
        if (asset.browser_download_url !== url || !/^sha256:[a-f0-9]{64}$/.test(asset.digest)) {
            throw new Error(`Missing trusted digest or unexpected URL for ${name}`);
        }
        const bytes = execFileSync('curl', ['-fLSs', '--retry', '3', '--max-time', '60', url],
            { maxBuffer: 128 * 1024 * 1024 });
        if (`sha256:${checksum(bytes, 'sha256')}` !== asset.digest) {
            throw new Error(`GitHub digest mismatch for ${name}`);
        }
        return bytes;
    };
    return updateControl(fetch(assetName), fetch(`${assetName}.zsync`), releaseUrl + assetName);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const destination = process.argv[2];
    if (!destination) throw new Error('Missing update index directory');
    const data = execFileSync('gh', ['api', '--paginate', `repos/${repo}/releases?per_page=100`,
        '--jq', '.[] | {tag_name,draft,prerelease,assets}'],
        { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trim();
    const releases = data ? data.split('\n').map(line => JSON.parse(line)) : [];
    const pairs = new Map();
    for (const [installed, target] of assignUpdates(releases)) {
        if (!pairs.has(target.tag_name)) pairs.set(target.tag_name, fetchPair(target));
        const path = join(destination, 'appimage', 'prerelease', installed);
        mkdirSync(path, { recursive: true });
        writeFileSync(join(path, `${assetName}.zsync`), pairs.get(target.tag_name));
        console.log(`${installed} → ${target.tag_name}`);
    }
}
