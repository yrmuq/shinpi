#!/bin/sh
set -eu
export APPIMAGE_EXTRACT_AND_RUN=1
root=$(pwd)
inspection=$(mktemp -d)
trap 'find "$inspection" -depth -delete' EXIT
package="$root/dist/Shinpi-$(uname -m).AppImage"
(cd "$inspection" && env -u APPIMAGE_EXTRACT_AND_RUN "$package" --appimage-extract >/dev/null)
find "$inspection/squashfs-root" \( -type f -o -type l \) -name '*.so*' -printf '%f\n' |
while IFS= read -r library; do
    if sh packaging/appimage/excluded-library.sh "$library"; then
        printf 'AppImage contains an excluded library: %s\n' "$library" >&2
        exit 1
    fi
done
ARCH=$(uname -m)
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
