<div align="center">
  <img src="assets/logo.webp" alt="shinpi logo" width="80">
  <h1>shinpi</h1>

  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPLv3%2B-blue.svg" alt="License: GPL-3.0-or-later"></a>
</div>

---

> [!NOTE]
> **Active Development:** `shinpi` changes frequently and may contain bugs. Saved settings may become outdated after updates; `Reset` at the bottom of General restores appearance defaults. Support for individual HID devices still requires verification on physical hardware.

---

`shinpi` is a Linux tray application for checking device battery levels in one place. It uses Rust, `iced` and `iced_exwlshell` with software rendering. On KDE Plasma Wayland with layer-shell v4 or newer, the tray panel and its history share one layer surface. Settings open in a regular window. On X11 or Wayland without compatible layer-shell support, the desktop may show a taskbar entry for the panel.

After switching to this build, you can remove old shinpi window rules manually in KDE System Settings. shinpi no longer modifies KWin rules.

<p align="center">
  <img src="assets/screenshot.webp" alt="screenshot" width="59%">
</p>

---

## Features

- Battery readings through Linux `power_supply`, BlueZ, UPower, selected HID interfaces and Bluetooth RFCOMM.
- Manual device selection, custom names and icons, and saved readings for disconnected devices.
- A tray battery icon showing the lowest device level, with color, monochrome and orientation options.
- Low-battery notifications with a configurable threshold and shared repeat interval.
- Optional notification history and adjustable popup width.
- English and Russian interfaces, automatic language selection, and system, light and dark themes.

---

## Supported Devices

The [device catalog](docs/devices.md) lists models, receivers, connection modes and hardware verification status. Linux can report additional devices through system battery services. Shared receivers use a family name when they cannot identify the exact model.

For supported, paired earbuds, Shinpi uses the advertised Bluetooth service to read separate left, right and case levels when available. This requires BlueZ to allow the profile connection. PlayStation controllers over Bluetooth need full input reports from a game or Steam. Shinpi leaves the input mode unchanged.

After a missed HID response, automatic retries back off for up to five minutes. Use `Refresh` to retry immediately. MCHOSE GLW keyboards are polled every ten minutes to allow sleep. Saved readings remain visible during pauses and do not trigger alerts.

---

<details>
<summary><h2>Controls & Shortcuts</h2></summary>

| Input | Action |
| --- | --- |
| Left-click on tray | Toggle the device panel and refresh readings when opening. |
| Right-click on tray | Open the Refresh, Settings and Quit menu. |
| Gear icon | Open settings. |
| Icon theme in General → Appearance | Choose `Colored` or `Monochrome` for the tray battery icon. |
| Panel position in General → Appearance | Follow the nearest screen edge at the tray click or select a corner or edge midpoint. Automatic placement defaults to the bottom right without usable coordinates. On Wayland without layer-shell the compositor chooses the position. |
| `Add` | Choose a discovered device to display. |
| Pencil in Devices | Edit a device’s name and icon. Save applies changes. Click the top-right `×` or outside the editor to discard changes. |
| Red `×` on a device row | Remove a device from the panel. |
| Diagnostics in Settings → Devices | View source, access and notification errors in separate cards; close with the top-right `×`. |
| Open About | Check the latest stable version automatically when enabled; otherwise use `Check for updates` beside the version. Open the release page when an update is available. |
| Five quick clicks on the About logo | Show or hide Dev. The default window size is 600 × 650. Window dimensions, logo size, resize lock and Dev visibility are saved automatically. |
| Lock window resizing in Dev | Prevent manual window resizing (enabled by default). Unlocked settings window dimensions are saved when resized. |
| Icon sources in Dev | Expand or collapse icon format diagnostics. |
| Send test notification in Dev | Test the same desktop notification service independently of battery rules, inspect its reply or error, and review why each selected device can or cannot notify. |
| Automatically check for updates in Dev | Enable or disable checks when opening About. Automatic checks are off by default. |
| Reset in Dev | Restore the default window dimensions, logo size, resize lock and automatic update checks. |
| Reset at the bottom of General | Restore appearance defaults, including the history limit, and hide Dev; keep selected devices, notification rules and the update-check preference. |
| Panel size in General → Appearance | Scale the tray panel and notifications from 75% to 150% in 5% steps. The default is 100%. Existing panel widths are converted to the nearest supported scale using 300 px as the baseline. |
| Tiles per row in General → Appearance | Choose 3 to 6 columns in Tiles mode (default 3). Each tile is 92 × 92 at 100%. Empty slots keep the full width available for notifications. |
| Start with KDE in General | Launch at login. Enabled by default. |
| Enable notifications in General → Notifications | Switch off to stop desktop notifications, hide the triangle and erase local history. Test notifications are disabled too. |
| Recent notifications in General → Notifications | Set the number of recent entries to keep. Lowering the limit discards older entries; `0` clears and disables history. |
| Animations in General → Appearance | Select None for instant changes or Tray panel (default) to animate the panel and notification history. On Wayland without layer-shell, the desktop controls window transitions. |
| Triangle | Toggle notification history. |
| `×` on a notification | Dismiss the entry. |
| Pin icon | Keep the panel open when it loses focus. |
| Drag a row in Settings → Devices with the left mouse button | Change the saved device order in the tray panel. |
| Settings → General → Buttons type | Switch the tray panel between a list and a tile grid. |
| `Escape` | Close the unpinned panel. |
| `Tab`, `Enter`, `Space` | Navigate and activate toolbar controls. |
| `--window` | Open the panel at startup. |
| `--once` | Print readings and source warnings as JSON. |
| `--print-udev-rules` | Print access rules for supported HID devices. |
| `--help` | Show command-line help. |

The empty panel's `Add` button disappears after selecting a device; further devices are added through Settings. Sources are listed separately, so choose the source that works best for each device.

The mouse wheel scrolls settings content without changing field values or selections. Charging devices show a blue lightning bolt and blue battery text.

Discrete battery levels are displayed as estimates: Critical `10%`, Low `25%`, Normal `50%`, High `75%`, Full `100%`. These estimates use the same color scale and notification threshold as numeric readings.

Changing the notification toggle, threshold or repeat interval requests a fresh reading immediately. The threshold includes equality; a `20%` reading qualifies at a `20%` threshold. Notifications require a current reading from the selected source and pause while charging. The repeat interval applies per device even if its charge crosses the threshold or it starts charging between readings.

</details>

---

## Installation & Usage

### Architecture & Format Support

| Format | `x86_64` | `arm64` |
| --- | :---: | :---: |
| `AppImage` | ✅ | ❌ |
| `Flatpak` | ✅ | ❌ |

| Format | Native Wayland | Native X11 |
| --- | :---: | :---: |
| `AppImage` | ✅ | ✅ |
| `Flatpak` | ✅ | ✅ |

### Release Scheme

Stable `X.Y.0` releases ship feature development. Stable `X.Y.Z` releases with `Z > 0` deliver eligible weekly dependency and security updates or explicitly requested fixes. Each stable release provides a combined `SHA256SUMS` manifest.

Download the [latest stable release](https://github.com/yrmuq/shinpi/releases/latest) or browse [all releases](https://github.com/yrmuq/shinpi/releases). Development builds are kept in a private draft.

### AppImage

Requires `x86_64` Linux, working graphics drivers, a system D-Bus and a StatusNotifier-compatible tray. CI tests on Ubuntu 26.04 and Fedora 45. KDE Plasma is the primary desktop environment.

Get the AppImage from the [latest stable release](https://github.com/yrmuq/shinpi/releases/latest) or find an earlier build in the [release archive](https://github.com/yrmuq/shinpi/releases).

Import only `Shinpi-x86_64.AppImage` into [Gear Lever](https://flathub.org/apps/it.mijorus.gearlever) to install and integrate it with the desktop. The AppImage embeds a GitHub Releases URL that Gear Lever can use to find the stable `.zsync` file for delta updates.

### Flatpak

Install the `x86_64` stable branch with `Shinpi.flatpakref` from the stable release. It uses the signed repository at [yrmuq.github.io/shinpi](https://yrmuq.github.io/shinpi/). `arm64` packages are not built. A development test bundle does not replace this repository.

Packages are distributed through GitHub Releases; `shinpi` is not listed on Flathub. Open `Shinpi.flatpakref` in your software manager to install it. Subsequent updates use `flatpak update` or a compatible desktop software manager. [Warehouse](https://flathub.org/apps/io.github.flattool.Warehouse) can manage installed Flatpak applications. The standalone `.flatpak` bundle is an additional installation option; prefer `.flatpakref` to configure the signed update remote.

For existing user installations from 1.0.1 or earlier, import the new signing key once to keep your settings and resume updates. This also sets the current repository address. For a system installation, replace `--user` with `--system`.

```sh
(
  set -e
  key=$(mktemp)
  trap 'rm -f -- "$key"' EXIT
  curl -fsSL https://yrmuq.github.io/shinpi/shinpi.gpg -o "$key"
  echo "1e07b3ea09e4e1250fc5475cf5588eeb527a49c2b26b807fe008f44f23e6fa56  $key" | sha256sum -c -
  flatpak remote-modify --user --url=https://yrmuq.github.io/shinpi/ --gpg-import="$key" shinpi
  flatpak update --user io.github.yrmuq.shinpi
)
```

### HID Access

System battery sources work through the available kernel interfaces, BlueZ or UPower. Some supported HID receivers also need local device-access rules. If Diagnostics reports a permission error or you add a newly supported receiver, export the rules from the updated build, install them and reconnect the device. For Flatpak, use `flatpak run io.github.yrmuq.shinpi --print-udev-rules` for the export.

```sh
./Shinpi-x86_64.AppImage --print-udev-rules > 70-shinpi.rules
sudo install -m 0644 70-shinpi.rules /etc/udev/rules.d/70-shinpi.rules
sudo udevadm control --reload-rules
```

The application runs as a regular user. The rules use `uaccess` for the active local session.

---

## License & Attribution

`shinpi` is licensed under [GPL-3.0-or-later](LICENSE). See the [application error reference](docs/errors.md) for diagnostic codes. See [NOTICE](NOTICE), the [Breeze icon license](ui/icons/COPYING) and [bundled component notices](packaging/appimage/BUNDLED.txt) for attribution details.

| Component | Upstream | License | Integration Details |
| --- | --- | --- | --- |
| Breeze icons | [KDE/breeze-icons](https://github.com/KDE/breeze-icons) | `LGPL-3.0-or-later` | Bundled gear and pin icons. |
| `iced` | [iced-rs/iced](https://github.com/iced-rs/iced) | `MIT` | Interface and window management. |
| `iced_tiny_skia` | [iced-rs/iced](https://github.com/iced-rs/iced) | `MIT` | Text clipping in scrollable menus. |
| `iced_winit` | [iced-rs/iced](https://github.com/iced-rs/iced) | `MIT` | Synchronous window resizing on Wayland. |
| `iced_exwlshell` | [waycrate/exwlshelleventloop](https://github.com/waycrate/exwlshelleventloop) | `MIT` | Wayland tray panel. |
| `tiny-skia` | [RazrFalcon/tiny-skia](https://github.com/RazrFalcon/tiny-skia) | `BSD-3-Clause` | Software rendering. |
| `softbuffer` | [rust-windowing/softbuffer](https://github.com/rust-windowing/softbuffer) | `MIT OR Apache-2.0` | Wayland buffers with transparency. |
| `ksni` | [iovxw/ksni](https://github.com/iovxw/ksni) | `Unlicense` | StatusNotifier tray integration. |
| `zbus` | [z-galaxy/zbus](https://github.com/z-galaxy/zbus) | `MIT` | Desktop and device D-Bus interfaces. |
| `hidapi` | [ruabmbua/hidapi-rs](https://github.com/ruabmbua/hidapi-rs) | `BSD-3-Clause` | HID device access. |
| `resvg` | [linebender/resvg](https://github.com/linebender/resvg) | `Apache-2.0 OR MIT` | Tray icon rasterization. |
| BatteryHub | [krisgfx9/Wireless-Device-Battery-Monitor](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor) | `GPL-3.0-or-later` (upstream README) | Device IDs, protocol research and hardware reports. |
| `socket2` | [rust-lang/socket2](https://github.com/rust-lang/socket2) | `MIT OR Apache-2.0` | Bluetooth socket access. |
