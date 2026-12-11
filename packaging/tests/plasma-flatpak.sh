#!/bin/sh
set -eu

app=io.github.yrmuq.shinpi
probe=$(mktemp -d "$HOME/.shinpi-plasma-test.XXXXXX")
kwin_pid=
shell_pid=
app_pid=
trace_pid=
cleanup() {
    for pid in "$trace_pid" "$app_pid" "$shell_pid" "$kwin_pid"; do
        if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; fi
    done
    grep -E "SHINPI-|set_app_id|error" "$probe/app.log" 2>/dev/null | tail -25 || true
    grep -E 'SHINPI-PROBE|shinpi|Scripting|QML' "$probe/kwin.log" 2>/dev/null | tail -40 || true
    rm -rf "$probe"
}
trap cleanup EXIT
unset DISPLAY WAYLAND_SOCKET
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=KDE KDE_FULL_SESSION=true
export XDG_RUNTIME_DIR="$probe/run" XDG_CONFIG_HOME="$probe/config"
export WAYLAND_DISPLAY=wayland-shinpi-plasma LIBGL_ALWAYS_SOFTWARE=1 QT_QUICK_BACKEND=software
export QT_QPA_PLATFORM=wayland
mkdir -m 700 "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME"
printf '[Icons]\nTheme=Papirus\n' > "$XDG_CONFIG_HOME/kdeglobals"

wait_for() {
    label=$1
    shift
    for _ in $(seq 1 80); do
        if "$@"; then return 0; fi
        sleep 0.25
    done
    printf 'Timed out waiting for %s\n' "$label" >&2
    tail -30 "$probe/kwin.log" "$probe/plasma.log" 2>/dev/null || true
    return 1
}

kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen --socket "$WAYLAND_DISPLAY" \
    > "$probe/kwin.log" 2>&1 &
kwin_pid=$!
wait_for 'KWin Wayland' test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
dbus-update-activation-environment XDG_RUNTIME_DIR XDG_CONFIG_HOME XDG_SESSION_TYPE XDG_CURRENT_DESKTOP QT_QPA_PLATFORM WAYLAND_DISPLAY
kbuildsycoca6 --noincremental > "$probe/kbuildsycoca.log" 2>&1
plasmashell --no-respawn > "$probe/plasma.log" 2>&1 &
shell_pid=$!

dbus() { gdbus call --session "$@"; }
watcher_items() {
    dbus --dest org.kde.StatusNotifierWatcher --object-path /StatusNotifierWatcher \
        --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems
}
wait_for 'Plasma system tray' sh -c 'gdbus call --session --dest org.kde.StatusNotifierWatcher --object-path /StatusNotifierWatcher --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems >/dev/null 2>&1'

cat > "$probe/placement.js" <<'JS'
const timer = new QTimer();
timer.interval = 250;
timer.timeout.connect(() => {
    const surfaces = workspace.windowList();
    const popup = surfaces.find(window => window.caption === "shinpi-devices");
    if (!popup) { return; }
    const panel = surfaces.find(window => window.dock && String(window.resourceClass) === "plasmashell");
    const geometry = rect => ({ x: rect.x, y: rect.y, width: rect.width, height: rect.height });
    console.log("SHINPI-PROBE " + JSON.stringify({
        popup: geometry(popup.frameGeometry),
        panel: panel ? geometry(panel.frameGeometry) : null,
        resourceClass: String(popup.resourceClass),
        skipTaskbar: popup.skipTaskbar,
        wayland: !popup.x11Client
    }));
});
timer.start();
JS
id=$(dbus --dest org.kde.KWin --object-path /Scripting --method org.kde.kwin.Scripting.loadScript "$probe/placement.js" shinpi-ci-probe | sed -nE 's/^\((int32 )?([0-9]+),\)$/\2/p')
test -n "$id"
dbus --dest org.kde.KWin --object-path "/Scripting/Script$id" --method org.kde.kwin.Script.run

flatpak run --command=sh "$app" -c '
    printf "Flatpak host config: %s\n" "${HOST_XDG_CONFIG_HOME:-$HOME/.config}"
    grep -H "^Theme=" "${HOST_XDG_CONFIG_HOME:-$HOME/.config}/kdeglobals" /run/host/share/icons/Papirus/index.theme || true
    test -r /run/host/share/icons/Papirus/index.theme
'
flatpak run --nosocket=x11 --nosocket=fallback-x11 --env=WAYLAND_DEBUG=client "$app" > "$probe/app.log" 2>&1 &
app_pid=$!

find_item() {
    for item in $(watcher_items 2>/dev/null | grep -oE ':[0-9.]+/[A-Za-z0-9_/]+' || true); do
        service=${item%%/*}
        object=/${item#*/}
        if dbus --dest "$service" --object-path "$object" \
            --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierItem Id 2>/dev/null | grep -q "'shinpi'"; then
            return 0
        fi
    done
    return 1
}
wait_for 'Shinpi tray registration' find_item
wait_for 'Shinpi process' pgrep -x shinpi
sudo timeout 18s strace -f -e trace=openat -s 256 -o "$probe/icons.log" -p "$(pgrep -n -x shinpi)" &
trace_pid=$!
wait_for 'file access tracer' test -f "$probe/icons.log"
dbus --dest "$service" --object-path "$object" --method org.kde.StatusNotifierItem.Activate 1150 775
wait_for 'Shinpi popup' grep -q SHINPI-PROBE "$probe/kwin.log"
grep 'SHINPI-PROBE' "$probe/kwin.log" | tail -1
grep 'Papirus' "$probe/icons.log" | tail -12 || true
