#!/bin/sh
set -eu
export APPIMAGE_EXTRACT_AND_RUN=1
ARCH=$(uname -m)
file packaging/appimage/build/AppDir/.DirIcon | grep -F "PNG image data, 256 x 256"
dist/Shinpi-$ARCH.AppImage --help
dist/Shinpi-$ARCH.AppImage --once | target/debug/shinpi-tools check-readings
dist/Shinpi-$ARCH.AppImage --print-udev-rules | cmp - packaging/70-shinpi.rules
expected=$(sh packaging/appimage/update-info.sh "$ARCH")
actual=$(env -u APPIMAGE_EXTRACT_AND_RUN dist/Shinpi-$ARCH.AppImage --appimage-updateinformation)
test "$actual" = "$expected"
if [ -z "$expected" ]; then
    test ! -e "dist/Shinpi-$ARCH.AppImage.zsync"
    exit 0
fi
test -s "dist/Shinpi-$ARCH.AppImage.zsync"
target/debug/shinpi-tools check-zsync "dist/Shinpi-$ARCH.AppImage"
