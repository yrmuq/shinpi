# lore

## Required Behavior

- Do not build or publish aarch64 AppImage or Flatpak packages until that support is explicitly requested.
- Keep the About attribution table limited to Component, Upstream and Integration Details, matching yoin's dev UI; the user explicitly excluded a License column.
- Appearance Reset preserves devices, saved readings, notification timestamps, notification rules and the update-check preference, and applies the default history limit; Dev Reset restores window dimensions, logo size, the resize lock and automatic update checks.

- Battery polling and low-charge notifications continue while all application windows are closed.
- Keep each device's last successful notification timestamp across charge fluctuations and charging so Repeat every limits notification frequency.
- Reclaim hidden UI components without losing the selected settings tab or popup pin state; periodic UI refreshes must only visit visible windows.
- Reuse decoded SVG images through a bounded cache so repeated refreshes do not retain an unbounded set of images.
- When panel history is enabled, write Dev test notifications to it even if the system notification service rejects them.
- Apply Recent notifications as a storage limit so dismissing an entry cannot reveal older entries; zero disables history while desktop notifications continue.
- Treat the instance counter of a directly attached USB HID device as transient and keep selections separate by source, USB port and interface when a hardware address or serial is unavailable.

## External Compatibility Constraints

- Use `SHINPI_DEPENDENCY_TOKEN` to create pin PRs and retarget security PRs so GitHub starts their checks without manual approval; the token needs Contents and Pull requests write and Dependabot alerts read.
- Enable GitHub auto-merge and merged-branch deletion, require the strict `check` status on `deps`, and allow the repository automation identity to synchronize `main` to `deps`. Use `SHINPI_DEPENDENCY_ACTOR` for a credential owned by a different account.

- `flatpak-builder --run` rejects `--user`; the sandbox launch check passes only `--arch`, because that mode has a separate option table from the build command.
- Preserve KWin's `Order` when present and remove legacy `rules`/`count` there: Plasma 6.8 migrates a non-empty legacy list by deleting every unlisted rule group, even those listed in `Order`.
- Preserve other KWin rule sections and their order; keep a non-overwritten backup before changing `kwinrulesrc`, and abort on read or backup errors.

## Compatibility Workarounds

- Recreate hidden window components before showing them again: Slint 1.18 resets native window attributes on Wayland hide, losing the class and initial title; remove this workaround only after verifying that the backend preserves both across hide/show.
- Give device and notice panels distinct native classes and recognize them before captions arrive; Wayland title propagation can occur after the first KWin placement.
- Wait for KWin rule reload acknowledgement and a subsequent round trip before exposing the tray item; reconfigure is asynchronous and an early click can precede the taskbar rules.
- Activate the device panel in KWin when it opens so Wayland can deliver focus loss; treat the device and notification panels as one unit for dismissal.
