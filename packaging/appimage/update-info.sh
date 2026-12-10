#!/bin/sh
set -eu

arch=${1:?architecture required}
if [ "${SHINPI_DEV_DRAFT:-false}" = true ]; then exit 0; fi
printf 'gh-releases-zsync|yrmuq|shinpi|latest|shinpi-%s.AppImage.zsync\n' "$arch"
