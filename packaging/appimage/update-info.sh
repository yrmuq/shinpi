#!/bin/sh
set -eu

arch=${1:?architecture required}
if [ "${SHINPI_DEV_DRAFT:-false}" = true ]; then exit 0; fi

case "${SHINPI_APPIMAGE_CHANNEL:-stable}" in
    stable)
        printf 'gh-releases-zsync|yrmuq|shinpi|latest|shinpi-%s.AppImage.zsync\n' "$arch" ;;
    prerelease)
        printf 'zsync|https://yrmuq.github.io/shinpi/appimage/prerelease/shinpi-%s.AppImage.zsync\n' "$arch" ;;
    *)
        echo 'Unknown AppImage update channel' >&2
        exit 1 ;;
esac
