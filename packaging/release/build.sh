#!/bin/sh
set -eu
CHANNEL=${1:?channel required}
case "$CHANNEL" in
    stable|prerelease) ;;
    *) echo "Unsupported release channel: $CHANNEL" >&2; exit 1 ;;
esac
export SHINPI_DEV_DRAFT=false SHINPI_APPIMAGE_CHANNEL="$CHANNEL"
sh packaging/appimage/build.sh
sh packaging/appimage/check.sh
sh packaging/flatpak/build.sh x86_64 "$CHANNEL"
