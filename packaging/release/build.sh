#!/bin/sh
set -eu
export SHINPI_DEV_DRAFT=false
sh packaging/appimage/build.sh
sh packaging/appimage/check.sh
sh packaging/flatpak/build.sh x86_64 stable
