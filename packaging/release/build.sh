#!/bin/sh
set -eu
CHANNEL=${1:?channel required}
case "$CHANNEL" in
    stable) export SHINPI_DEV_DRAFT=false ;;
    prerelease) export SHINPI_DEV_DRAFT=true ;;
    *) echo "Unsupported release channel: $CHANNEL" >&2; exit 1 ;;
esac
sh packaging/appimage/build.sh
sh packaging/appimage/check.sh
sh packaging/flatpak/build.sh x86_64 "$CHANNEL"
