#!/bin/sh
set -eu
export APPIMAGE_EXTRACT_AND_RUN=1
ARCH=$(uname -m)
file packaging/appimage/build/AppDir/.DirIcon | grep -F "PNG image data, 256 x 256"
dist/Shinpi-$ARCH.AppImage --help
dist/Shinpi-$ARCH.AppImage --once | jq -e '(.devices | type == "array") and (.warnings | type == "array")'
dist/Shinpi-$ARCH.AppImage --print-udev-rules | cmp - packaging/70-shinpi.rules
