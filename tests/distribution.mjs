import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { matchedWaivers, scanFindings } from '../packaging/security/report.mjs';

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

test('only exact native Trivy matches waive a finding', () => {
    const active = { id: 'TEST-1', expired_at: '2026-12-05', statement: 'Scoped test waiver' };
    const finding = { id: active.id, package: 'crate', installed: '1.0.0',
        target: 'Cargo.lock', platform: 'cargo' };
    const otherScope = { ...finding, target: 'tools/Cargo.lock' };
    const modified = { Type: 'vulnerability', Status: 'ignored', Statement: active.statement,
        Finding: { VulnerabilityID: active.id, PkgName: 'crate', InstalledVersion: '1.0.0' } };
    const gate = { SchemaVersion: 2, Results: [{ Type: 'cargo', Target: 'Cargo.lock',
        Packages: [{}], ExperimentalModifiedFindings: [modified] }] };

    assert.deepEqual([...matchedWaivers([finding, otherScope], [active], gate)], [[finding, active]]);
    assert.throws(() => matchedWaivers([otherScope], [active], gate), /absent from the complete scan/);
});

test('native Trivy matches the policy scope and keeps the original finding visible',
    { skip: process.env.TEST_NATIVE_TRIVY !== 'true' }, async () => {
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
            const until = new Date(Date.now() + 2 * 86400000).toISOString();
            const policy = { vulnerabilities: [{ id: 'TEST-1', paths: ['Cargo.lock'],
                expired_at: until, statement: 'Scoped test waiver' }] };
            const policyFile = join(directory, '.trivyignore.yaml');
            const source = join(directory, 'trivy.json');
            const output = join(directory, 'gate.json');
            await writeFile(policyFile, JSON.stringify(policy));
            await writeFile(source, JSON.stringify(raw));
            execFileSync('trivy', ['convert', '--format', 'json', '--show-suppressed',
                '--ignorefile', policyFile, '--output', output, source]);
            const findings = raw.Results.map(result => ({ id: 'TEST-1', package: 'crate',
                installed: '1.0.0', target: result.Target, platform: 'cargo' }));
            const gate = JSON.parse(await readFile(output, 'utf8'));
            assert.deepEqual([...matchedWaivers(findings, policy.vulnerabilities, gate).keys()], [findings[0]]);
            assert.deepEqual(JSON.parse(await readFile(source, 'utf8')), raw);
        } finally {
            await rm(directory, { recursive: true, force: true });
        }
    });
