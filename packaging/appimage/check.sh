#!/bin/sh
set -eu
export APPIMAGE_EXTRACT_AND_RUN=1
ARCH=$(uname -m)
file packaging/appimage/build/AppDir/.DirIcon | grep -F "PNG image data, 256 x 256"
dist/Shinpi-$ARCH.AppImage --help
dist/Shinpi-$ARCH.AppImage --once | jq -e '(.devices | type == "array") and (.warnings | type == "array")'
dist/Shinpi-$ARCH.AppImage --print-udev-rules | cmp - packaging/70-shinpi.rules
if [ "${CHANNEL:-}" = test ]; then
    sudo apt-get install -y --no-install-recommends xvfb xauth python3-dbus-next python3-pil
    XDG_SESSION_TYPE=x11 dbus-run-session -- xvfb-run -a /usr/bin/python3 \
        packaging/tests/live-theme.py "dist/Shinpi-$ARCH.AppImage"
fi
