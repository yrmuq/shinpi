# Application error codes

| Code | Meaning / Cause |
| --- | --- |
| `SHINPI-ARGUMENT` | An unsupported command-line argument was supplied. |
| `SHINPI-AUTOSTART` | Could not create, update or remove the KDE autostart entry. |
| `SHINPI-BLUEZ` | The BlueZ battery source query failed. |
| `SHINPI-CONFIG-SAVE` | Application settings could not be saved. |
| `SHINPI-DBUS-SYSTEM` | The system D-Bus connection was unavailable. |
| `SHINPI-EVENT-LOOP` | The application event loop returned an error. |
| `SHINPI-HID` | The HID API could not initialize. |
| `SHINPI-HID-ACCESS` | Device permissions prevented opening a HID receiver. |
| `SHINPI-HID-COMPX-IDENTITY` | The CompX receiver returned an unsupported identity. |
| `SHINPI-HID-INVALID` | A battery response failed a length, checksum, state or range check. |
| `SHINPI-HID-OFFLINE` | The receiver explicitly reported a disconnected peripheral. |
| `SHINPI-HID-OPEN` | A HID receiver could not be opened for a reason other than denied permissions. |
| `SHINPI-HID-READ` | The battery query failed after opening a HID receiver. |
| `SHINPI-HID-SCAN` | The background HID scanning task failed. |
| `SHINPI-HID-SLEEP` | The device reported sleep or failed to return a battery reading on a live link. |
| `SHINPI-HID-TIMEOUT` | No matching battery report arrived within the query deadline. |
| `SHINPI-HID-UNSUPPORTED` | A device did not expose a supported battery feature. |
| `SHINPI-INSTANCE` | The application could not acquire its instance lock. |
| `SHINPI-KDECONNECT` | Could not query the running KDE Connect service for paired, reachable devices. |
| `SHINPI-KDECONNECT-TIMEOUT` | KDE Connect discovery exceeded the two-second time limit. |
| `SHINPI-LINK` | The desktop portal could not open a link. |
| `SHINPI-NOTIFY` | The desktop notification service failed to send a notification. |
| `SHINPI-READINGS-OUTPUT` | The device readings could not be encoded as JSON. |
| `SHINPI-RFCOMM` | BlueZ could not open a supported earbud profile or return valid battery telemetry. |
| `SHINPI-RUNTIME` | The background runtime could not start. |
| `SHINPI-TRAY` | The StatusNotifier tray service could not start. |
| `SHINPI-UPDATE-BODY` | The GitHub response body could not be read. |
| `SHINPI-UPDATE-CHANNEL` | The GitHub response described a draft or prerelease. |
| `SHINPI-UPDATE-DECODE` | The GitHub response did not contain readable release metadata. |
| `SHINPI-UPDATE-HTTP` | GitHub returned an unsuccessful HTTP status. |
| `SHINPI-UPDATE-INSTALLED-VERSION` | The installed application version could not be parsed. |
| `SHINPI-UPDATE-RELEASE-VERSION` | The published release version could not be parsed. |
| `SHINPI-UPDATE-REQUEST` | A connection or transport error prevented the GitHub request. |
| `SHINPI-UPDATE-WORKER` | The background update check task terminated unexpectedly. |
| `SHINPI-UPOWER` | The UPower battery source query failed. |
| `SHINPI-KWIN` | Deprecated. KWin placement failed before failure codes were split by cause. |
| `SHINPI-UPDATE` | Deprecated. An update check failed before the failure codes were split by cause. |
| `SHINPI-BACKEND` | Deprecated. The display backend could not initialize. |
| `SHINPI-KWIN-ADDRESS` | Deprecated. The session bus did not assign a connection address. |
| `SHINPI-KWIN-CACHE` | Deprecated. The cache directory for the KWin placement script could not be created. |
| `SHINPI-KWIN-CALLBACK` | Deprecated. The KWin rule reload callback could not be registered. |
| `SHINPI-KWIN-LOOKUP` | Deprecated. The session bus could not be queried for KWin. |
| `SHINPI-KWIN-READY` | Deprecated. The final round trip confirming KWin rule application failed. |
| `SHINPI-KWIN-RECONFIGURE` | Deprecated. KWin refused or failed the rule reload request. |
| `SHINPI-KWIN-RELOAD` | Deprecated. KWin did not acknowledge the rule reload within five seconds. |
| `SHINPI-KWIN-RULES` | Deprecated. The KWin taskbar rules could not be read, backed up, or written. |
| `SHINPI-KWIN-SCRIPT-LOAD` | Deprecated. KWin could not load the placement script. |
| `SHINPI-KWIN-SCRIPT-REPLY` | Deprecated. KWin returned an invalid placement script ID. |
| `SHINPI-KWIN-SCRIPT-RUN` | Deprecated. KWin could not start the placement script. |
| `SHINPI-KWIN-SCRIPT-WRITE` | Deprecated. The placement script could not be written to the cache. |
| `SHINPI-KWIN-SESSION` | Deprecated. The session bus connection could not be opened for KWin placement. |
| `SHINPI-NOTICES-INIT` | Deprecated. The notification panel could not be created. |
| `SHINPI-POPUP-INIT` | Deprecated. The device panel could not be created. |
| `SHINPI-POPUP-SHOW` | Deprecated. The device panel could not be shown. |
| `SHINPI-SETTINGS-INIT` | Deprecated. The settings window could not be created. |
