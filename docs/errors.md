# Application error codes

| Code | Meaning / Cause |
| --- | --- |
| `SHINPI-ARGUMENT` | An unknown option or more than one command-line option was supplied. |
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
| `SHINPI-ACTIVATE` | The running instance did not acknowledge a request to show its panel or settings. |
| `SHINPI-CONFIG-READ` | The settings file could not be read. The application leaves it untouched. |
| `SHINPI-CONFIG-DECODE` | The settings are damaged or incompatible. Startup stops before writing any settings. |
| `SHINPI-DBUS-SESSION` | The session bus was unavailable for KDE Connect discovery. |
| `SHINPI-LISTEN` | The instance could not open the local channel for panel requests. |
| `SHINPI-POWER-DIR` | The Linux power supply directory could not be opened. |
| `SHINPI-POWER-ENTRY` | An entry in the Linux power supply directory could not be read. |
| `SHINPI-RFCOMM-SETUP` | The BlueZ profile service or local callback could not be prepared. |
| `SHINPI-RFCOMM-REGISTER` | BlueZ refused to register the Bluetooth battery profile. |
| `SHINPI-RFCOMM-CONNECT` | BlueZ could not connect to the paired earbud profile. |
| `SHINPI-RFCOMM-CLOSED` | The profile closed before handing over the Bluetooth connection. |
| `SHINPI-RFCOMM-TIMEOUT` | The earbud profile did not return data before the deadline. |
| `SHINPI-RFCOMM-DATA` | The earbud stream failed or contained no valid battery data. |
| `SHINPI-RFCOMM-REMOVE` | The local Bluetooth profile could not be removed after the query. |
| `SHINPI-UPOWER-PROPERTIES` | Reading the properties of a listed UPower device failed. |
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
| `SHINPI-RFCOMM` | Deprecated. A Bluetooth battery query failed before the failure codes were split by cause. |
