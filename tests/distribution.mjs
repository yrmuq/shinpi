import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { highestPublished, verifyControl } from '../packaging/appimage/publish-index.mjs';
import { weeklySource } from '../packaging/dependencies/weekly.mjs';
import { matchedWaivers, scanFindings } from '../packaging/security/report.mjs';
import { removableWaivers } from '../packaging/security/waivers.mjs';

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

test('only active native matches waive a finding, and obsolete entries are cleaned separately', () => {
    const now = Date.parse('2026-12-03T12:00:00Z');
    const active = { id: 'TEST-1', expired_at: '2026-12-05', statement: 'Scoped test waiver' };
    const expired = { ...active, expired_at: '2026-12-03' };
    const obsolete = { ...active, id: 'TEST-2' };
    const finding = { id: active.id, package: 'crate', installed: '1.0.0',
        target: 'Cargo.lock', platform: 'cargo' };
    const otherScope = { ...finding, target: 'tools/Cargo.lock' };
    const modified = { Type: 'vulnerability', Status: 'ignored', Statement: 'shinpi-waiver:0',
        Finding: { VulnerabilityID: active.id, PkgName: 'crate', InstalledVersion: '1.0.0' } };
    const gate = { SchemaVersion: 2, Results: [{ Type: 'cargo', Target: 'Cargo.lock',
        Packages: [{}], ExperimentalModifiedFindings: [modified] }] };

    assert.deepEqual([...matchedWaivers([finding, otherScope], [active], gate, now)], [[finding, active]]);
    assert.equal(matchedWaivers([finding], [expired], gate, now).size, 0);
    assert.throws(() => matchedWaivers([otherScope], [active], gate, now), /absent from the complete scan/);
    assert.deepEqual(removableWaivers([active, expired, obsolete], [finding], now), [1, 2]);
});

test('native Trivy matches the policy scope and keeps the original finding visible',
    { skip: process.env.SHINPI_TEST_TRIVY !== 'true' }, async () => {
        const directory = await mkdtemp(join(tmpdir(), 'shinpi-native-waiver-'));
        try {
            const vulnerability = { VulnerabilityID: 'TEST-1', PkgName: 'crate',
                InstalledVersion: '1.0.0', Severity: 'HIGH' };
            const raw = {
                SchemaVersion: 2, ArtifactName: 'scan-target', ArtifactType: 'filesystem',
                Results: ['Cargo.lock', 'tools/Cargo.lock'].map(Target => ({
                    Target, Class: 'lang-pkgs', Type: 'cargo', Packages: [{ Name: 'crate', Version: '1.0.0' }],
                    Vulnerabilities: [vulnerability],
                })),
            };
            const until = new Date(Date.now() + 2 * 86400000).toISOString().slice(0, 10);
            const policy = { vulnerabilities: [{ id: 'TEST-1', paths: ['Cargo.lock'],
                expired_at: until, statement: 'Scoped test waiver' }] };
            const policyFile = join(directory, 'policy.yaml');
            const source = join(directory, 'trivy.json');
            const normalized = join(directory, 'gate-policy.yaml');
            const output = join(directory, 'gate.json');
            await writeFile(policyFile, JSON.stringify(policy));
            await writeFile(source, JSON.stringify(raw));
            execFileSync(process.execPath, ['packaging/security/waivers.mjs', 'prepare',
                policyFile, directory, normalized]);
            execFileSync('trivy', ['convert', '--format', 'json', '--show-suppressed',
                '--ignorefile', normalized, '--output', output, source]);
            const findings = raw.Results.map(result => ({ id: 'TEST-1', package: 'crate',
                installed: '1.0.0', target: result.Target, platform: 'cargo' }));
            const gate = JSON.parse(await readFile(output, 'utf8'));
            assert.deepEqual([...matchedWaivers(findings, policy.vulnerabilities, gate).keys()], [findings[0]]);
            assert.deepEqual(JSON.parse(await readFile(source, 'utf8')), raw);
        } finally {
            await rm(directory, { recursive: true, force: true });
        }
    });
