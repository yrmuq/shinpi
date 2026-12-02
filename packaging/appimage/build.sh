#!/bin/sh
# Copyright (C) 2026 yrmuq.
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu

ROOT="$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)"
PACK="$ROOT/packaging/appimage"
APPDIR="$PACK/build/AppDir"
CACHE="$PACK/build/cache"
DIST="$ROOT/dist"
mkdir -p "$CACHE" "$DIST"

ARCH=$(uname -m)
case "$ARCH" in
    x86_64) ;;
    *) echo "Unsupported architecture: $ARCH" >&2; exit 1 ;;
esac
TOOL="$CACHE/appimagetool-x86_64.AppImage"
TOOL_URL="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
TOOL_SHA="e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03"
if [ ! -s "$TOOL" ] || ! echo "$TOOL_SHA  $TOOL" | sha256sum -c - >/dev/null 2>&1; then
    curl -fL --retry 3 -o "$TOOL.part" "$TOOL_URL"
    echo "$TOOL_SHA  $TOOL.part" | sha256sum -c -
    mv "$TOOL.part" "$TOOL"
fi
chmod +x "$TOOL"

cd "$ROOT"
cargo build --locked --release
BIN="${CARGO_TARGET_DIR:-$ROOT/target}/release/shinpi"
test -x "$BIN"

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
    "$APPDIR/usr/share/doc/shinpi"
cp "$BIN" "$APPDIR/usr/bin/shinpi"
mkdir -p "$APPDIR/usr/share/shinpi/languages"
cp "$ROOT"/languages/*.ini "$APPDIR/usr/share/shinpi/languages/"
cp "$ROOT/LICENSE" "$ROOT/NOTICE" "$ROOT/README.md" "$PACK/BUNDLED.txt" \
    "$ROOT/ui/icons/COPYING" "$ROOT/packaging/70-shinpi.rules" \
    "$APPDIR/usr/share/doc/shinpi/"
mkdir -p "$APPDIR/usr/share/doc/shinpi/assets"
cp "$ROOT/assets/icon.svg" "$ROOT/assets/logo.webp" "$ROOT/assets/screenshot.webp" "$APPDIR/usr/share/doc/shinpi/assets/"

# Graphics and display transports stay on the host with its GPU driver.
ldd "$BIN" | awk '/=>/ { print $3 }' | while read -r lib; do
    [ -f "$lib" ] || continue
    base=$(basename "$lib")
    case "$base" in
        libc.so*|libm.so*|libdl.so*|libpthread.so*|librt.so*|libresolv.so*|libutil.so*|ld-linux*) continue ;;
        libGL.so*|libEGL.so*|libGLdispatch.so*|libGLX.so*|libOpenGL.so*|libGLESv2.so*|libGLX_mesa.so*|libEGL_mesa.so*|libglapi.so*|libdrm.so*|libgbm.so*|libgallium*.so*|libwayland-*.so*|libxkbcommon*.so*) continue ;;
    esac
    cp -L "$lib" "$APPDIR/usr/lib/$base"
done
# Slint loads its X11 keyboard support at runtime, so ldd does not see it.
for soname in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
    lib=$(ldconfig -p | awk -v name="$soname" '$1 == name && $0 ~ /x86-64/ {print $NF; exit}')
    if [ ! -f "$lib" ]; then
        printf 'Missing AppImage library: %s\n' "$soname" >&2
        exit 1
    fi
    cp -L "$lib" "$APPDIR/usr/lib/$soname"
done
find "$APPDIR/usr/lib" -type f -printf '%f\n' | sort > "$APPDIR/usr/share/doc/shinpi/LIBS.txt"
mkdir -p "$APPDIR/usr/share/doc/shinpi/system-licenses"
for package in libfontconfig1 libfreetype6 libpng16-16t64 libbrotli1 libexpat1 libbz2-1.0 zlib1g libgcc-s1 libstdc++6 libxkbcommon0 libxkbcommon-x11-0 libxcb-xkb1; do
    if [ -f "/usr/share/doc/$package/copyright" ]; then
        cp -L "/usr/share/doc/$package/copyright" "$APPDIR/usr/share/doc/shinpi/system-licenses/$package"
    fi
done

cp "$PACK/AppRun" "$APPDIR/AppRun"
chmod +x "$APPDIR/AppRun"
cp "$ROOT/packaging/io.github.yrmuq.shinpi.desktop" "$APPDIR/shinpi.desktop"
cp "$APPDIR/shinpi.desktop" "$APPDIR/usr/share/applications/io.github.yrmuq.shinpi.desktop"
cp "$ROOT/assets/icon.svg" "$APPDIR/shinpi.svg"
cp "$APPDIR/shinpi.svg" "$APPDIR/.DirIcon"
cp "$APPDIR/shinpi.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/shinpi.svg"

OUT="$DIST/shinpi-$ARCH.AppImage"
update_info=$(sh "$PACK/update-info.sh" "$ARCH")
# zsyncmake writes its output in the working directory.
cd "$DIST"
set -- "shinpi-$ARCH.AppImage"
if [ -z "$update_info" ]; then
    rm -f "$1.zsync"
    APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$ARCH" "$TOOL" --no-appstream "$APPDIR" "$OUT"
else
    APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$ARCH" "$TOOL" --no-appstream \
        -u "$update_info" "$APPDIR" "$OUT"
    set -- "$1" "$1.zsync"
fi
chmod +x "$OUT"
sha256sum "$@" > "shinpi-$ARCH.AppImage.sha256"
