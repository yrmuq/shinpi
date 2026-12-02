import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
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

export function highestPublished(releases) {
    return releases.filter(item => version(item.tag_name) && !item.draft &&
        item.assets.some(asset => asset.name === assetName) &&
        item.assets.some(asset => asset.name === `${assetName}.zsync`))
        .sort((a, b) => compare(b.tag_name, a.tag_name))[0];
}

function checksum(bytes, algorithm) {
    return createHash(algorithm).update(bytes).digest('hex');
}

export function verifyControl(binary, control, url) {
    const end = control.indexOf('\n\n');
    if (end < 0) throw new Error('Missing zsync header delimiter');
    const header = control.subarray(0, end).toString('utf8');
    const fields = Object.fromEntries(header.split('\n').map(line => line.split(/: (.*)/).slice(0, 2)));
    if (fields.Filename !== assetName || Number(fields.Length) !== binary.length ||
        fields['SHA-1'] !== checksum(binary, 'sha1') ||
        header.split('\n').filter(line => line.startsWith('URL: ')).length !== 1 ||
        (url !== undefined && fields.URL !== url)) {
        throw new Error('AppImage and zsync file do not match');
    }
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
    const binary = fetch(assetName);
    verifyControl(binary, fetch(`${assetName}.zsync`));
    return { binary, url: releaseUrl + assetName };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const destination = process.argv[2];
    if (!destination) throw new Error('Missing update index directory');
    const data = execFileSync('gh', ['api', '--paginate', `repos/${repo}/releases?per_page=100`,
        '--jq', '.[] | {tag_name,draft,prerelease,assets}'],
        { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trim();
    const releases = data ? data.split('\n').map(line => JSON.parse(line)) : [];
    const target = highestPublished(releases);
    if (!target) throw new Error('No published AppImage and zsync pair');
    const { binary, url } = fetchPair(target);
    const scratch = mkdtempSync(join(tmpdir(), 'shinpi-zsync-'));
    try {
        const image = join(scratch, assetName);
        const control = join(scratch, `${assetName}.zsync`);
        writeFileSync(image, binary);
        execFileSync('zsyncmake', ['-u', url, '-f', assetName, '-o', control, image]);
        const generated = readFileSync(control);
        verifyControl(binary, generated, url);
        const path = join(destination, 'appimage', 'prerelease');
        mkdirSync(path, { recursive: true });
        writeFileSync(join(path, `${assetName}.zsync`), generated);
        console.log(`AppImage prerelease channel: ${target.tag_name}`);
    } finally {
        rmSync(scratch, { recursive: true, force: true });
    }
}
