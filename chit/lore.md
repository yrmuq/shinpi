## Required Behavior

- Compare development builds against their stable base so the same stable version never appears as an update.

- Default to tray animations and manual update checks. Preserve explicitly saved values.

- Turning off notifications clears local history including test entries and hides the triangle. Preserve the configured history limit for reactivation.
- Start with KDE defaults to enabled. Respect a saved opt-out across upgrades and appearance resets.

- In Settings, reserve the accent border for the selected tab. Use neutral borders for other controls, including hovered and focused inputs.
- On Plasma Wayland with compatible layer-shell, never map a regular window for the tray panel, even briefly. Systems without layer-shell may show a taskbar entry.
- Leave existing KWin window rules untouched. They may contain user customizations.

- Do not build or publish aarch64 AppImage or Flatpak packages until that support is explicitly requested.
- Keep the About attribution table limited to Component, Upstream and Integration Details so the table fits the settings window.
- Appearance Reset preserves devices, saved readings, notification timestamps, notification rules and the update-check preference, and applies the default history limit; Dev Reset restores window dimensions, logo size, the resize lock and automatic update checks.

- Keep the last phone percentage when KDE Connect goes offline. Clear the charging bolt because the saved reading cannot confirm an active charger.
- Battery polling and enabled low-charge notifications continue while all application windows are closed.
- Keep each device's last successful notification timestamp across charge fluctuations and charging so Repeat every limits notification frequency.
- Reclaim hidden UI components without losing the selected settings tab or popup pin state; periodic UI refreshes must only visit visible windows.
- Reuse decoded SVG images through a bounded cache so repeated refreshes do not retain an unbounded set of images.
- When notifications and panel history are enabled, write Dev test notifications to it even if the system notification service rejects them.
- Apply Recent notifications as a storage limit so dismissing an entry cannot reveal older entries; zero disables history while desktop notifications continue.
- Treat the instance counter of a directly attached USB HID device as transient and keep selections separate by source, USB port and interface when a hardware address or serial is unavailable.

- Reserve the full grid width even when there are fewer devices than columns so notification text always has the same amount of space.

- Keep the tray layer at a constant height as notifications change. Limit its input region to the visible area so unused space passes clicks through.

## Compatibility Workarounds

- Keep dropdowns shadow-free until the software renderer clips shadows to the redraw area. Repainting a hovered row otherwise darkens neighboring rows.

- Keep the iced_tiny_skia patch until cached text uses measured glyph bounds for clipping. Otherwise partially visible options overlap the menu button.

- Flatpak can keep the old `kdeglobals` file after KDE replaces it. Use the Settings portal for live system colors across windows and the tray. Retain the file fallback until all supported desktops expose a usable color preference.

- softbuffer 0.4.8 drops the alpha channel on Wayland. Keep ARGB8888 on both creation and resize until iced supports transparent software buffers upstream.

- iced_winit 0.14.1 ignores synchronous resize results on Wayland, stretching the previous buffer. Keep the local fix until upstream updates the viewport after programmatic resize.

## External Compatibility Constraints

- Keep the Flatpak app ID and remote name stable. Earlier installations need the new signing key imported once to keep receiving updates.

- `flatpak-builder --run` rejects `--user`; the sandbox launch check passes only `--arch`, because that mode has a separate option table from the build command.
