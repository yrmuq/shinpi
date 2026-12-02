import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { assignUpdates, updateControl } from '../packaging/appimage/publish-index.mjs';
import { scanFindings } from '../packaging/security/report.mjs';

const asset = 'shinpi-x86_64.AppImage';
const releases = (tag_name, prerelease, draft = false) => ({
    tag_name, prerelease, draft, assets: [{ name: asset }, { name: `${asset}.zsync` }],
});

test('the prerelease index uses numerical versions, ignores drafts and retains the current pair at the top', () => {
    const list = [releases('v0.9.0', false), releases('v0.10.2', true),
        releases('v0.10.10', true), releases('v1.0.0', false, true)];
    assert.deepEqual(assignUpdates(list).map(([source, target]) => [source, target.tag_name]),
        [['v0.10.10', 'v0.10.10'], ['v0.10.2', 'v0.10.10']]);
    list.unshift(releases('v0.11.0', false));
    assert.deepEqual(assignUpdates(list).map(([source, target]) => [source, target.tag_name]),
        [['v0.10.10', 'v0.11.0'], ['v0.10.2', 'v0.11.0']]);
});

test('the index preserves zsync checksums and rejects a different AppImage', () => {
    const binary = Buffer.from('final AppImage bytes');
    const sha = createHash('sha1').update(binary).digest('hex');
    const header = `Filename: ${asset}\nURL: ${asset}\nLength: ${binary.length}\nSHA-1: ${sha}\n\n`;
    const control = Buffer.concat([Buffer.from(header), Buffer.from([36, 90, 0, 255])]);
    const url = `https://github.com/yrmuq/shinpi/releases/download/v0.10.0/${asset}`;
    const updated = updateControl(binary, control, url);
    assert.deepEqual(updated, Buffer.concat([
        Buffer.from(header.replace(`URL: ${asset}`, `URL: ${url}`)), control.subarray(header.length),
    ]));
    assert.throws(() => updateControl(Buffer.from('another AppImage'), control, url), /do not match/);
});

test('a report must cover the selected commit and include the Cargo package target', async () => {
    const directory = await mkdtemp(join(tmpdir(), 'shinpi-trivy-report-'));
    const sha = 'a'.repeat(40);
    try {
        await writeFile(join(directory, 'source-sha'), `${sha}\n`);
        await writeFile(join(directory, 'scanned-at'), `${new Date().toISOString()}\n`);
        await writeFile(join(directory, 'database.json'), JSON.stringify({
            UpdatedAt: new Date(Date.now() - 60000).toISOString(),
            NextUpdate: new Date(Date.now() + 3600000).toISOString(),
        }));
        const path = join(directory, 'trivy.json');
        await writeFile(path, JSON.stringify({
            SchemaVersion: 2, Results: [{ Type: 'cargo', Target: 'Cargo.lock', Packages: [{ Name: 'test' }] }],
        }));
        assert.deepEqual(await scanFindings(directory, sha), []);
        await assert.rejects(() => scanFindings(directory, 'b'.repeat(40)), /another commit/);
        await writeFile(path, '{"SchemaVersion":2,"Results":[]}');
        await assert.rejects(() => scanFindings(directory, sha), /did not cover/);
    } finally {
        await rm(directory, { recursive: true, force: true });
    }
});
