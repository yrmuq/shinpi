# Device profiles

Each JSON file describes a model or a shared receiver family. Cargo embeds the profiles in Shinpi. The app does not download drivers or execute commands from these files.

## Adding a device

1. Find the Linux transport, VID, PID, HID usage page and usage in a hardware report. Confirm the battery protocol separately. Two products with a matching vendor ID can use incompatible protocols.
2. Use a file under `devices/<manufacturer>/<model>.json`. For an example see the [HyperX Pulsefire Haste 2](hyperx/pulsefire-haste-2-wireless.json) or [Samsung Galaxy Buds](samsung/galaxy.json).
3. Select an existing protocol only if the device uses the same request and response format. Implement a new reader under `src/protocols/` if the format differs. Keep requests limited to reading battery and identification data. Add test reports without serial numbers or Bluetooth addresses.
4. Start with `experimental`. Use `upstream` for hardware reports from another project and `verified` for hardware tested with Shinpi. Both require an HTTPS `evidence` link. Record the working transport, revision and any untested power states there.
5. Run `SHINPI_UPDATE_CATALOG=1 cargo build --locked` from the repository root and then `cargo test --locked`. Commit the profile together with the generated [catalog](../docs/devices.md) and [udev rules](../packaging/70-shinpi.rules). CI checks both against the compiled data.

## Matching

- Use `manufacturer`, `model`, `type`, `protocol`, `verification` and exactly one of `receivers` or `service`. The available device types are Mouse, Keyboard, Headset, Gamepad and Other.
- Each HID entry specifies `bus` (USB or Bluetooth) and four uppercase hexadecimal digits each for `vid`, `pid`, `usage_page` and `usage`. Optional `interface` is a decimal USB interface number. Optional `product` requires an exact product string, ignoring ASCII case.
- Profiles sharing a HID selector must agree on protocol, type, interface and a neutral `shared` name. Shinpi can refine that name with the reported product or the model's `identities`, a list of decimal customer and model ID pairs. Conflicting selectors, product names and identities fail the build.
- The system grants HID access at the device level. Shinpi then filters individual collections. Bluetooth RFCOMM uses a unique advertised service UUID in `service` and requires an already connected, paired device. It adds no HID rule.
- The [catalog](../docs/devices.md) describes the scope of each profile. System sources remain available independently. For a hardware check compare `shinpi --once` with the device's own reading on battery power and while charging. Check sleep and reconnection before marking a model verified.

## Protocol references

The reference snapshot is [BatteryHub at 1f964ae](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/tree/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers). Its driver comments document the device identifiers, packet layouts, original researchers and hardware exceptions.

| Readers | BatteryHub references |
| --- | --- |
| Mouse receivers | `kysona.cpp`, `pulsar_models.h`, `corsair.cpp`, `hyperx.cpp`, Linux [Kysona reader](https://github.com/torvalds/linux/blob/v6.15/drivers/hid/hid-kysona.c) and [HID device IDs](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-ids.h) |
| Logitech receivers | `logitech.cpp` and Linux [HID device IDs](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-ids.h) |
| Controllers and keyboards | `playstation.cpp`, `eightbitdo.cpp`, `mchose_keyboard.cpp` |
| Headsets | `mchose_v9pro.cpp`, `hub_5565_headsets.cpp`, `akg.cpp`, `audeze.cpp`, `razer_headset.cpp`, `jbl.cpp`, `steelseries.cpp` |
| Earbuds | `galaxy_buds_protocol.h`, `nothing_ear_protocol.h` and the [BlueZ Profile API](https://bluez.readthedocs.io/en/latest/profile-api/) |

The packet tests use measurements from the [ZAOPIN receiver](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/docs/zaopin_8k_receiver.md), [Maxwell headset](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/docs/audeze_maxwell.md) and [Galaxy Buds+](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/tests/galaxy_buds_protocol_test.cpp).
