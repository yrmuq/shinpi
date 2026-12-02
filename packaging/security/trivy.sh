#!/bin/sh
set -eu

target=$(realpath "${1:?repository checkout required}")
expected=${2:?expected commit required}
report=$(realpath -m "${3:?output directory required}")
test "$(git -C "$target" rev-parse HEAD)" = "$expected"
git -C "$target" diff --quiet HEAD
test -z "$(git -C "$target" ls-files --others --exclude-standard)"
mkdir -p "$report"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

version=0.77.0
digest=c9504e6ff8184b91e8e7266c84ad8538f76347f1e5488e07cb083855883cd9a6
archive="trivy_${version}_Linux-64bit.tar.gz"
test "$(uname -m)" = x86_64
curl -fLSs --retry 3 --max-time 120 \
    "https://github.com/aquasecurity/trivy/releases/download/v$version/$archive" -o "$scratch/$archive"
printf '%s  %s\n' "$digest" "$scratch/$archive" | sha256sum -c -
tar -xzf "$scratch/$archive" -C "$scratch" trivy
cd "$scratch"
"$scratch/trivy" fs --cache-dir "$scratch/cache" --download-db-only \
    --no-progress --skip-version-check --disable-telemetry
node --input-type=module - "$scratch/cache/db/metadata.json" "$report" <<'JS'
import fs from 'node:fs';
const metadata = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const updated = Date.parse(metadata.UpdatedAt);
const next = Date.parse(metadata.NextUpdate);
const now = Date.now();
if (!Number.isFinite(updated) || !Number.isFinite(next) ||
    updated > now || now - updated > 48 * 3600000 || next < now) {
    throw new Error('Trivy vulnerability database is stale or invalid');
}
fs.writeFileSync(`${process.argv[3]}/database.json`, JSON.stringify(metadata));
JS
"$scratch/trivy" fs --cache-dir "$scratch/cache" --skip-db-update \
    --scanners vuln --list-all-pkgs --ignorefile /dev/null --no-progress \
    --skip-version-check --disable-telemetry --format json --output "$report/trivy.json" "$target"
printf '%s\n' "$expected" > "$report/source-sha"
date -u +%FT%TZ > "$report/scanned-at"
