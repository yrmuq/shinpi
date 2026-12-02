#!/bin/sh
set -eu
export APPIMAGE_EXTRACT_AND_RUN=1
ARCH=$(uname -m)
dist/shinpi-$ARCH.AppImage --help
dist/shinpi-$ARCH.AppImage --once | target/debug/shinpi-tools check-readings
dist/shinpi-$ARCH.AppImage --print-udev-rules | cmp - packaging/70-shinpi.rules
(cd dist && sha256sum -c shinpi-$ARCH.AppImage.sha256)
expected=$(sh packaging/appimage/update-info.sh "$ARCH")
actual=$(env -u APPIMAGE_EXTRACT_AND_RUN dist/shinpi-$ARCH.AppImage --appimage-updateinformation)
test "$actual" = "$expected"
if [ -z "$expected" ]; then
    test ! -e "dist/shinpi-$ARCH.AppImage.zsync"
    exit 0
fi
test -s "dist/shinpi-$ARCH.AppImage.zsync"
target/debug/shinpi-tools check-zsync "dist/shinpi-$ARCH.AppImage"
