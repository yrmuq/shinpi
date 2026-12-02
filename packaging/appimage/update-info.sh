#!/bin/sh
set -eu

arch=${1:?architecture required}
if [ "${SHINPI_DEV_DRAFT:-false}" = true ]; then exit 0; fi

case "${SHINPI_APPIMAGE_CHANNEL:-stable}" in
    stable)
        printf 'gh-releases-zsync|yrmuq|shinpi|latest|shinpi-%s.AppImage.zsync\n' "$arch" ;;
    prerelease)
        version=$(sed -n 's/^version = "\([0-9][0-9]*\.[0-9][0-9]*\.[1-9][0-9]*\)"$/\1/p' Cargo.toml)
        test -n "$version"
        printf 'zsync|https://yrmuq.github.io/shinpi/appimage/prerelease/v%s/shinpi-%s.AppImage.zsync\n' \
            "$version" "$arch" ;;
    *)
        echo 'Unknown AppImage update channel' >&2
        exit 1 ;;
esac
