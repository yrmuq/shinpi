#!/bin/sh
set -eu

destination=${1:?Pages directory required}
source=https://yrmuq.github.io/shinpi
mkdir -p "$destination"
for file in shinpi.gpg summary summary.sig; do
    curl -fLSs --retry 3 "$source/$file" -o "$destination/$file"
done
ostree --repo="$destination" init --mode=archive
ostree --repo="$destination" remote add --gpg-import="$destination/shinpi.gpg" previous "$source/"
ostree --repo="$destination" pull --mirror previous
ostree --repo="$destination" show --gpg-verify-remote=previous app/io.github.yrmuq.shinpi/x86_64/stable
# Preserve the signature bytes paired with the mirrored summary.
for file in summary summary.sig; do
    curl -fLSs --retry 3 "$source/$file" -o "$destination/$file"
done
