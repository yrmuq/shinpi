# Application error codes

| Code | Meaning / Cause |
| --- | --- |
| `SHINPI-ARGUMENT` | An unsupported command-line argument was supplied. |
| `SHINPI-BACKEND` | The display backend could not initialize. |
| `SHINPI-BLUEZ` | The BlueZ battery source query failed. |
| `SHINPI-CONFIG-SAVE` | Application settings could not be saved. |
| `SHINPI-DBUS-SYSTEM` | The system D-Bus connection was unavailable. |
| `SHINPI-EVENT-LOOP` | The application event loop returned an error. |
| `SHINPI-HID` | The HID API could not initialize. |
| `SHINPI-HID-ACCESS` | Device permissions prevented opening a HID receiver. |
| `SHINPI-HID-COMPX-IDENTITY` | The CompX receiver returned an unsupported identity. |
| `SHINPI-HID-OPEN` | A HID receiver could not be opened for a reason other than denied permissions. |
| `SHINPI-HID-READ` | The battery query failed after opening a HID receiver. |
| `SHINPI-HID-SCAN` | The background HID scanning task failed. |
| `SHINPI-INSTANCE` | The application could not acquire its instance lock. |
| `SHINPI-KWIN-ADDRESS` | The session bus did not assign a connection address. |
| `SHINPI-KWIN-CACHE` | The cache directory for the KWin placement script could not be created. |
| `SHINPI-KWIN-CALLBACK` | The KWin rule reload callback could not be registered. |
| `SHINPI-KWIN-LOOKUP` | The session bus could not be queried for KWin. |
| `SHINPI-KWIN-READY` | The final round trip confirming KWin rule application failed. |
| `SHINPI-KWIN-RECONFIGURE` | KWin refused or failed the rule reload request. |
| `SHINPI-KWIN-RELOAD` | KWin did not acknowledge the rule reload within five seconds. |
| `SHINPI-KWIN-RULES` | The KWin taskbar rules could not be read, backed up, or written. |
| `SHINPI-KWIN-SCRIPT-LOAD` | KWin could not load the placement script. |
| `SHINPI-KWIN-SCRIPT-REPLY` | KWin returned an invalid placement script ID. |
| `SHINPI-KWIN-SCRIPT-RUN` | KWin could not start the placement script. |
| `SHINPI-KWIN-SCRIPT-WRITE` | The placement script could not be written to the cache. |
| `SHINPI-KWIN-SESSION` | The session bus connection could not be opened for KWin placement. |
| `SHINPI-LINK` | The desktop portal could not open a link. |
| `SHINPI-NOTICES-INIT` | The notification panel could not be created. |
| `SHINPI-NOTIFY` | The desktop notification service failed to send a notification. |
| `SHINPI-POPUP-INIT` | The device panel could not be created. |
| `SHINPI-POPUP-SHOW` | The device panel could not be shown. |
| `SHINPI-READINGS-OUTPUT` | The device readings could not be encoded as JSON. |
| `SHINPI-RUNTIME` | The background runtime could not start. |
| `SHINPI-SETTINGS-INIT` | The settings window could not be created. |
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
