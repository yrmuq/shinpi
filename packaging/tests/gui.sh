#!/bin/sh
set -eu

format=${1:?package format required}
session=${2:?display server required}
package=${3:?AppImage path or Flatpak application ID required}
gui_test_dir=$(mktemp -d)
app_pid=
compositor_pid=
cleanup() {
    if [ -n "$app_pid" ]; then kill "$app_pid" 2>/dev/null || true; fi
    if [ -n "$compositor_pid" ]; then kill "$compositor_pid" 2>/dev/null || true; fi
    rm -rf "$gui_test_dir"
}
trap cleanup EXIT
export LIBGL_ALWAYS_SOFTWARE=1 APPIMAGE_EXTRACT_AND_RUN=1

if [ "$session" = wayland ]; then
    unset DISPLAY WAYLAND_SOCKET
    export XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-shinpi-test
    export XDG_RUNTIME_DIR="$gui_test_dir/runtime"
    mkdir -m 700 "$XDG_RUNTIME_DIR"
    weston --no-config --backend=headless-backend.so --socket="$WAYLAND_DISPLAY" --idle-time=0 \
        --log="$gui_test_dir/compositor.log" &
    compositor_pid=$!
    i=0
    while [ ! -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]; do
        i=$((i + 1))
        if [ "$i" -ge 60 ] || ! kill -0 "$compositor_pid" 2>/dev/null; then
            cat "$gui_test_dir/compositor.log" >&2
            exit 1
        fi
        sleep 0.25
    done
    export WAYLAND_DEBUG=client
else
    unset WAYLAND_DISPLAY WAYLAND_SOCKET
    export XDG_SESSION_TYPE=x11
fi

if [ "$format" = flatpak ]; then
    if [ "$session" = wayland ]; then
        set -- flatpak run --nosocket=x11 --nosocket=fallback-x11 --env=WAYLAND_DEBUG=client "$package"
    else
        set -- flatpak run --nosocket=wayland "$package"
    fi
else
    set -- "$package"
fi

"$@" --window > "$gui_test_dir/app.log" 2>&1 &
app_pid=$!
i=0
while kill -0 "$app_pid" 2>/dev/null && [ "$i" -lt 100 ]; do
    if [ "$session" = wayland ]; then
        if grep -Eq 'wl_surface[^.]*\.attach\(wl_buffer' "$gui_test_dir/app.log"; then
            printf '%s rendered a native Wayland surface\n' "$format"
            exit 0
        fi
    else
        if xwininfo -root -tree | grep -q 'shinpi-devices'; then
            printf '%s opened a native X11 window\n' "$format"
            exit 0
        fi
    fi
    i=$((i + 1))
    sleep 0.25
done
cat "$gui_test_dir/app.log" >&2
echo "$format did not render on $session" >&2
exit 1
