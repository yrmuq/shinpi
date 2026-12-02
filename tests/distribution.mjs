import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { highestPublished, verifyControl } from '../packaging/appimage/publish-index.mjs';
import { weeklySource } from '../packaging/dependencies/weekly.mjs';
import { scanFindings } from '../packaging/security/report.mjs';

const asset = 'shinpi-x86_64.AppImage';
const releases = (tag_name, prerelease, draft = false) => ({
    tag_name, prerelease, draft, assets: [{ name: asset }, { name: `${asset}.zsync` }],
});

test('the prerelease channel uses numerical versions and ignores drafts', () => {
    const list = [releases('v0.9.0', false), releases('v0.10.2', true),
        releases('v0.10.10', true), releases('v1.0.0', false, true)];
    assert.equal(highestPublished(list).tag_name, 'v0.10.10');
    list.unshift(releases('v0.11.0', false));
    assert.equal(highestPublished(list).tag_name, 'v0.11.0');
});

test('the channel verifies the release URL and exact AppImage bytes', () => {
    const binary = Buffer.from('final AppImage bytes');
    const sha = createHash('sha1').update(binary).digest('hex');
    const url = `https://github.com/yrmuq/shinpi/releases/download/v0.10.0/${asset}`;
    const header = `Filename: ${asset}\nURL: ${url}\nLength: ${binary.length}\nSHA-1: ${sha}\n\n`;
    const control = Buffer.concat([Buffer.from(header), Buffer.from([36, 90, 0, 255])]);
    verifyControl(binary, control, url);
    assert.throws(() => verifyControl(binary, control, `${url}.bad`), /do not match/);
    assert.throws(() => verifyControl(Buffer.from('another AppImage'), control, url), /do not match/);
});

test('a late run excludes arrivals after Friday 20:00 Moscow and skips unchanged weeks', () => {
    const older = 'a'.repeat(40), included = 'b'.repeat(40), later = 'c'.repeat(40);
    const activity = [
        { after: later, timestamp: '2026-12-04T17:00:01Z' },
        { after: included, timestamp: '2026-12-04T17:00:00Z' },
        { after: older, timestamp: '2026-11-27T16:30:00Z' },
    ];
    assert.deepEqual(weeklySource('2026-12-05T02:25:00Z', activity, later),
        { cutoff: '2026-12-04', source: included });
    assert.deepEqual(weeklySource('2026-12-18T17:15:00Z', activity, later),
        { cutoff: '2026-12-18', source: '' });
    assert.throws(() => weeklySource('2026-12-05T02:25:00Z', activity, older), /does not yet match/);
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
