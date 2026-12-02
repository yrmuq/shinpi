<div align="center">
  <img src="assets/logo.webp" alt="shinpi logo" width="80">
  <h1>shinpi</h1>

  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPLv3%2B-blue.svg" alt="License: GPL-3.0-or-later"></a>
</div>

---

> [!NOTE]
> **Active Development:** `shinpi` changes frequently and may contain bugs. Saved settings may become outdated after updates; `Reset` at the bottom of General restores appearance defaults. Support for individual HID devices still requires verification on physical hardware.

---

`shinpi` is a Linux tray application for checking device battery levels in one place. Built with Rust, Slint and FemtoVG, it provides native windows styled for KDE Plasma without a browser engine.

<p align="center">
  <img src="assets/screenshot.webp" alt="screenshot" width="59%">
</p>

---

## Features

- Battery readings through Linux `power_supply`, BlueZ, UPower and selected HID receivers.
- Manual device selection, custom names and icons, and saved readings for disconnected devices.
- A tray battery icon showing the lowest device level, with color, monochrome and orientation options.
- Low-battery notifications with a configurable threshold and shared repeat interval.
- Optional notification history and adjustable popup width.
- English and Russian interfaces, automatic language selection, and system, light and dark themes.

---

<details>
<summary><h2>Controls & Shortcuts</h2></summary>

| Input | Action |
| --- | --- |
| Left-click on tray | Toggle the device panel and refresh readings when opening. |
| Right-click on tray | Open the Refresh, Settings and Quit menu. |
| Gear icon | Open settings. |
| Icon theme in General → Appearance | Choose `Colored` or `Monochrome` for the tray battery icon. |
| `Add` | Choose a discovered device to display. |
| Pencil in Settings | Change a device's name and icon. |
| Red `×` in Settings | Remove a device from the panel. |
| Diagnostics in Settings → Devices | View source, access and notification errors in separate cards; close with the top-right `×`. |
| Open About | Check the latest stable version automatically when enabled; otherwise use `Check for updates` beside the version. Open the release page when an update is available. |
| Five quick clicks on the About logo | Show or hide Dev. Window dimensions, logo size, resize lock and Dev visibility are saved automatically. |
| Lock window resizing in Dev | Prevent manual window resizing (enabled by default). Unlocked settings window dimensions are saved when resized. |
| Icon sources in Dev | Expand or collapse icon format diagnostics. |
| Send test notification in Dev | Test the same desktop notification service independently of battery rules, inspect its reply or error, and review why each selected device can or cannot notify. |
| Automatically check for updates in Dev | Enable or disable checks when opening About (enabled by default); the preference is saved. |
| Reset in Dev | Restore the default window dimensions, logo size, resize lock and automatic update checks. |
| Reset at the bottom of General | Restore appearance defaults, including the history limit, and hide Dev; keep selected devices, notification rules and the update-check preference. |
| Panel width and Recent notifications in General → Appearance | Set the panel width and the number of recent entries to keep. Lowering the limit discards older entries; `0` clears and disables history. |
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
| `AppImage` | ✅ | Unverified |
| `Flatpak` | ✅ | ✅ |

### Release scheme

Stable releases use `X.Y.0`. Versions with a non-zero final component, such as `X.Y.1`, are automatic dependency-update prereleases.

Download the [latest stable release](https://github.com/yrmuq/shinpi/releases/latest), or browse [all releases](https://github.com/yrmuq/shinpi/releases). Development builds remain in the `dev` draft and are not the stable update source.

### AppImage

Requires `x86_64` Linux with `glibc` 2.39 or newer, working graphics drivers, a system D-Bus and a StatusNotifier-compatible tray. KDE Plasma is the primary desktop environment.

Native X11 also requires the system `libxkbcommon-x11` library (`libxkbcommon-x11` on Fedora, `libxkbcommon-x11-0` on Debian and Ubuntu).

Download `shinpi-x86_64.AppImage` from the [latest stable release](https://github.com/yrmuq/shinpi/releases/latest). Use [Gear Lever](https://flathub.org/apps/it.mijorus.gearlever) to install and integrate it with the desktop. The AppImage embeds a stable GitHub Releases update source. Its companion `.zsync` enables delta updates. Prerelease AppImages use a separate update source that offers the highest newer published version by number, including stable releases. An upgrade to stable switches to the stable source. Import the AppImage itself; Gear Lever reads its update metadata.

### Flatpak

Install the `x86_64` stable branch with `shinpi.flatpakref` from the stable release. It uses the signed repository at [yrmuq.github.io/shinpi](https://yrmuq.github.io/shinpi/). `arm64` packages are not built. A development test bundle does not replace this repository.

Packages are distributed through GitHub Releases; `shinpi` is not listed on Flathub. Open `shinpi.flatpakref` in your software manager to install it. Subsequent updates use `flatpak update` or a compatible desktop software manager. [Warehouse](https://flathub.org/apps/io.github.flattool.Warehouse) can manage installed Flatpak applications. The standalone `.flatpak` bundle is an additional installation option; prefer `.flatpakref` to configure the signed update remote.

### HID Access

System battery sources work through the available kernel interfaces, BlueZ or UPower. Some supported HID receivers also need local device-access rules. If Diagnostics reports a permission error, export and install the rules, then reconnect the device:

```sh
./shinpi-x86_64.AppImage --print-udev-rules > 70-shinpi.rules
sudo install -m 0644 70-shinpi.rules /etc/udev/rules.d/70-shinpi.rules
sudo udevadm control --reload-rules
```

The application runs as a regular user. The rules use `uaccess` for the active local session.

---

## License & Attribution

`shinpi` is licensed under [GPL-3.0-or-later](LICENSE). See [NOTICE](NOTICE), the [Breeze icon license](ui/icons/COPYING) and [bundled component notices](packaging/appimage/BUNDLED.txt) for attribution details.

| Component | Upstream | License | Integration Details |
| --- | --- | --- | --- |
| Breeze icons | [KDE/breeze-icons](https://github.com/KDE/breeze-icons) | `LGPL-3.0-or-later` | Bundled gear and pin icons. |
| `slint` | [slint-ui/slint](https://github.com/slint-ui/slint) | `GPL-3.0-only` or [alternative terms](https://github.com/slint-ui/slint/blob/master/LICENSE.md) | Native interface with FemtoVG rendering. |
| `ksni` | [iovxw/ksni](https://github.com/iovxw/ksni) | `Unlicense` | StatusNotifier tray integration. |
| `zbus` | [z-galaxy/zbus](https://github.com/z-galaxy/zbus) | `MIT` | Desktop and device D-Bus interfaces. |
| `hidapi` | [ruabmbua/hidapi-rs](https://github.com/ruabmbua/hidapi-rs) | `BSD-3-Clause` | HID device access. |
| `resvg` | [linebender/resvg](https://github.com/linebender/resvg) | `Apache-2.0 OR MIT` | Tray icon rasterization. |
