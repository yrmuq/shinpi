#!/bin/sh
set -eu
flatpak run io.github.yrmuq.shinpi --help
flatpak run io.github.yrmuq.shinpi --once | jq -e '(.devices | type == "array") and (.warnings | type == "array")'
flatpak run io.github.yrmuq.shinpi --print-udev-rules | cmp - packaging/70-shinpi.rules
ostree --repo=flatpak-repo remote delete --if-exists verify
ostree --repo=flatpak-repo remote add --gpg-import=flatpak-repo/shinpi.gpg verify "file://$PWD/flatpak-repo"
for ARCH in x86_64; do
    ostree --repo=flatpak-repo show --gpg-verify-remote=verify "app/io.github.yrmuq.shinpi/$ARCH/stable"
done
