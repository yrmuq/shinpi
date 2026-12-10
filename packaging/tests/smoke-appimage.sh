#!/bin/sh
set -eu
session=${1:?display server required}
package="$PWD/dist/shinpi-x86_64.AppImage"
. /etc/os-release
case "$ID" in
    ubuntu)
        apt-get update -qq
        apt-get install -y --no-install-recommends dbus-daemon weston xvfb xauth x11-utils             libgl1 libegl1 libgl1-mesa-dri libegl-mesa0 libglx-mesa0 libfontconfig1             libwayland-client0 libx11-6 libxcb1 libxcursor1 libxi6 libxrandr2 libfreetype6 zlib1g fonts-dejavu-core
        ;;
    fedora)
        dnf install -y dbus-daemon weston xorg-x11-server-Xvfb xorg-x11-xauth xwininfo             libglvnd-glx libglvnd-egl mesa-dri-drivers mesa-libEGL fontconfig             libwayland-client libX11 libxcb libXcursor libXi libXrandr freetype zlib-ng-compat dejavu-sans-fonts
        ;;
    *) exit 1 ;;
esac
(cd dist && sha256sum -c shinpi-x86_64.AppImage.sha256)
install -m 755 "$package" /tmp/shinpi-x86_64.AppImage
if [ "$session" = x11 ]; then
    exec dbus-run-session -- xvfb-run -a sh packaging/tests/gui.sh appimage x11 /tmp/shinpi-x86_64.AppImage
fi
exec dbus-run-session -- sh packaging/tests/gui.sh appimage wayland /tmp/shinpi-x86_64.AppImage
