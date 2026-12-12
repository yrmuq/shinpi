# Supported Devices

These profiles cover direct HID and Bluetooth RFCOMM access. Linux power_supply, BlueZ and UPower can also report devices outside this list. Shared receivers may show a family name. Each connection covers only the indicated mode.

- **verified** means tested with Shinpi on hardware.
- **upstream** means the linked source documents hardware testing for at least one listed connection. Shinpi has not verified it locally.
- **experimental** means the model or protocol still needs hardware confirmation.

See the [profile guide](../devices/README.md) for matching rules and test instructions.

| Manufacturer | Model | Type | Connection and VID:PID | Protocol | Verification |
| --- | --- | --- | --- | --- | --- |
| 8BitDo | [Pro 2](../devices/8bitdo/pro-2.json) | Gamepad | Bluetooth 2DC8:6003, Bluetooth 2DC8:6006, USB 2DC8:6003, USB 2DC8:6006 | EightBitDo | experimental |
| 8BitDo | [Pro 3](../devices/8bitdo/pro-3.json) | Gamepad | Bluetooth 2DC8:6009, USB 2DC8:6009 | EightBitDo | experimental |
| 8BitDo | [Retro 87 Mechanical Keyboard](../devices/8bitdo/retro-87-mechanical-keyboard.json) | Keyboard | USB 2DC8:2028, USB 2DC8:202E | Retro | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/docs/8bitdo_retro87.md) |
| 8BitDo | [SF30 Pro](../devices/8bitdo/sf30-pro.json) | Gamepad | Bluetooth 2DC8:6000, Bluetooth 2DC8:6100, USB 2DC8:6000, USB 2DC8:6100 | EightBitDo | experimental |
| 8BitDo | [SN30 Pro](../devices/8bitdo/sn30-pro.json) | Gamepad | Bluetooth 2DC8:6001, Bluetooth 2DC8:6101, USB 2DC8:6001, USB 2DC8:6101 | EightBitDo | experimental |
| 8BitDo | [Ultimate 2 Wireless](../devices/8bitdo/ultimate-2-wireless.json) | Gamepad | Bluetooth 2DC8:6012, USB 2DC8:310B, USB 2DC8:6012 | EightBitDo | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/README.md) |
| 8BitDo | [Ultimate 2C Wireless](../devices/8bitdo/ultimate-2c-wireless.json) | Gamepad | Bluetooth 2DC8:301A, Bluetooth 2DC8:301B, Bluetooth 2DC8:310A, USB 2DC8:301A, USB 2DC8:301B, USB 2DC8:310A | EightBitDo | experimental |
| 8BitDo | [Ultimate 3-mode](../devices/8bitdo/ultimate-3-mode.json) | Gamepad | Bluetooth 2DC8:202E, Bluetooth 2DC8:202F, USB 2DC8:202E, USB 2DC8:202F | EightBitDo | experimental |
| 8BitDo | [Ultimate Wireless / Pro 2](../devices/8bitdo/ultimate-wireless-pro-2.json) | Gamepad | Bluetooth 2DC8:3106, USB 2DC8:3106 | EightBitDo | experimental |
| AKG | [N9 Hybrid](../devices/akg/n9-hybrid.json) | Headset | USB 0ECB:20D9 | Race | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/akg.cpp) |
| ATK | [N9 V2 PRO](../devices/atk/n9-v2-pro.json) | Headset | USB 373B:12D4 | Blk | experimental |
| ATK | [N9 V2 Ultimate](../devices/atk/n9-v2-ultimate.json) | Headset | USB 373B:1262 | Blk | experimental |
| ATK | [N9 V2 Ultra](../devices/atk/n9-v2-ultra.json) | Headset | USB 373B:12D6 | Blk | experimental |
| Audeze | [Maxwell 2 for Xbox](../devices/audeze/maxwell-2-for-xbox.json) | Headset | USB 3329:4B28 | Race | experimental |
| Audeze | [Maxwell 2](../devices/audeze/maxwell-2.json) | Headset | USB 3329:4B29 | Race | experimental |
| Audeze | [Maxwell for Xbox](../devices/audeze/maxwell-for-xbox.json) | Headset | USB 3329:4B18, USB 3329:4B1E | Race | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/docs/audeze_maxwell.md) |
| Audeze | [Maxwell](../devices/audeze/maxwell.json) | Headset | USB 3329:4B19, USB 3329:4B1A | Race | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/docs/audeze_maxwell.md) |
| Corsair | [Sabre V2 Pro Ultralight Wireless](../devices/corsair/sabre-v2-pro-ultralight-wireless.json) | Mouse | USB 1B1C:2B2A | Compx | experimental |
| HATOR | [Quasar 3 PRO](../devices/hator/quasar-3-pro.json) | Mouse | USB 379A:3328 | Compx | experimental |
| HATOR | [Quasar 3 Ultima](../devices/hator/quasar-3-ultima.json) | Mouse | USB 379A:3319 | Compx | experimental |
| HATOR | [Quasar 3 Ultra](../devices/hator/quasar-3-ultra.json) | Mouse | USB 379A:0CEC | Compx | experimental |
| Hitscan | [Hyperlight](../devices/hitscan/hyperlight.json) | Mouse | USB 3770:0200 | Compx | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/kysona.cpp) |
| HyperX | [Pulsefire Haste 2 Core Wireless](../devices/hyperx/pulsefire-haste-2-core-wireless.json) | Mouse | USB 03F0:0AB5 | Haste | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/hyperx.cpp) |
| HyperX | [Pulsefire Haste 2 Mini](../devices/hyperx/pulsefire-haste-2-mini.json) | Mouse | USB 03F0:0DA0 | Haste | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/hyperx.cpp) |
| HyperX | [Pulsefire Haste 2 Wireless](../devices/hyperx/pulsefire-haste-2-wireless.json) | Mouse | USB 03F0:0D97, USB 03F0:0F98 | Haste | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/hyperx.cpp) |
| JBL | [Quantum 350 Wireless](../devices/jbl/quantum-350-wireless.json) | Headset | USB 0ECB:206B | Quantum | experimental |
| JBL | [Quantum 360 Wireless](../devices/jbl/quantum-360-wireless.json) | Headset | USB 0ECB:2115 | Quantum | experimental |
| JBL | [Quantum 520 Wireless](../devices/jbl/quantum-520-wireless.json) | Headset | USB 0ECB:218D, USB 0ECB:218E | Quantum3 | experimental |
| JBL | [Quantum 520X Wireless](../devices/jbl/quantum-520x-wireless.json) | Headset | USB 0ECB:21A7, USB 0ECB:21A9 | Quantum3 | experimental |
| JBL | [Quantum 610 Wireless](../devices/jbl/quantum-610-wireless.json) | Headset | USB 0ECB:205C | Quantum | experimental |
| JBL | [Quantum 650 Wireless](../devices/jbl/quantum-650-wireless.json) | Headset | USB 0ECB:2125, USB 0ECB:2126 | Quantum3 | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/jbl.cpp) |
| JBL | [Quantum 650X Wireless](../devices/jbl/quantum-650x-wireless.json) | Headset | USB 0ECB:213B, USB 0ECB:213D | Quantum3 | experimental |
| JBL | [Quantum 800 Wireless](../devices/jbl/quantum-800-wireless.json) | Headset | USB 0ECB:203E | Quantum | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/jbl.cpp) |
| JBL | [Quantum 810 Wireless](../devices/jbl/quantum-810-wireless.json) | Headset | USB 0ECB:2069 | Quantum | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/jbl.cpp) |
| JBL | [Quantum 850 Wireless](../devices/jbl/quantum-850-wireless.json) | Headset | USB 0ECB:219A, USB 0ECB:219B | Quantum3 | experimental |
| JBL | [Quantum 910 Wireless](../devices/jbl/quantum-910-wireless.json) | Headset | USB 0ECB:2088 | Quantum | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/jbl.cpp) |
| JBL | [Quantum 950 Wireless](../devices/jbl/quantum-950-wireless.json) | Headset | USB 0ECB:2127, USB 0ECB:2128 | Quantum3 | experimental |
| JBL | [Quantum 950X Wireless](../devices/jbl/quantum-950x-wireless.json) | Headset | USB 0ECB:213E, USB 0ECB:2140 | Quantum3 | experimental |
| Kysona | [M600 V2](../devices/kysona/m600-v2.json) | Mouse | USB 3554:F5D5 | Compx | experimental |
| Kysona | [M600](../devices/kysona/m600.json) | Mouse | USB 3554:F57C, USB 3554:F57D | Compx | experimental |
| Logitech | [Bolt receiver](../devices/logitech/bolt-receiver.json) | Other | USB 046D:C548 | HidppMulti | experimental |
| Logitech | [G304](../devices/logitech/g304.json) | Mouse | USB 046D:C53F | Hidpp | experimental |
| Logitech | [G305](../devices/logitech/g305.json) | Mouse | USB 046D:C53F | Hidpp | experimental |
| Logitech | [Lightspeed receiver](../devices/logitech/lightspeed-receiver.json) | Other | USB 046D:C539, USB 046D:C541, USB 046D:C543, USB 046D:C545, USB 046D:C547, USB 046D:C54D | HidppMulti | experimental |
| Logitech | [Nano receiver](../devices/logitech/nano-receiver.json) | Other | USB 046D:C52F, USB 046D:C534 | HidppMulti | experimental |
| Logitech | [Unifying receiver](../devices/logitech/unifying-receiver.json) | Other | USB 046D:C52B, USB 046D:C532 | HidppMulti | experimental |
| MCHOSE | [G75 V2](../devices/mchose/g75-v2.json) | Keyboard | USB 3837:3033 | Glw | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/mchose_keyboard.cpp) |
| MCHOSE | [G87 V2](../devices/mchose/g87-v2.json) | Keyboard | USB 3837:3033 | Glw | experimental |
| MCHOSE | [G9 PRO](../devices/mchose/g9-pro.json) | Headset | USB 291D:385D | Blk | experimental |
| MCHOSE | [K99 V3](../devices/mchose/k99-v3.json) | Keyboard | USB 3837:3033 | Glw | experimental |
| MCHOSE | [S9 PRO](../devices/mchose/s9-pro.json) | Headset | USB 291D:385D | Blk | experimental |
| MCHOSE | [V9 PRO](../devices/mchose/v9-pro.json) | Headset | USB 291D:385D | Blk | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/mchose_v9pro.cpp) |
| MCHOSE | [V9 Turbo+](../devices/mchose/v9-turbo-plus.json) | Headset | USB 3837:600A | Blk | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/hub_5565_headsets.cpp) |
| MCHOSE | [V9](../devices/mchose/v9.json) | Headset | USB 291D:385D | Blk | experimental |
| MCHOSE | [X9](../devices/mchose/x9.json) | Headset | USB 291D:385D, USB 3837:6045 | Blk | experimental |
| Microsoft | [Xbox One Wireless Controller](../devices/microsoft/xbox-one-wireless-controller.json) | Gamepad | Bluetooth 045E:02E0, Bluetooth 045E:02FD | Xbox | experimental |
| Microsoft | [Xbox Series Wireless Controller](../devices/microsoft/xbox-series-wireless-controller.json) | Gamepad | Bluetooth 045E:0B13 | Xbox | experimental |
| Nothing | [Ear / CMF Buds](../devices/nothing/nothing.json) | Headset | Bluetooth RFCOMM | Nothing | experimental |
| Pulsar | [X2 CrazyLight Medium](../devices/pulsar/x2-crazylight-medium.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [X2 CrazyLight Mini](../devices/pulsar/x2-crazylight-mini.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [X2H CrazyLight Medium](../devices/pulsar/x2h-crazylight-medium.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [X2H CrazyLight Mini](../devices/pulsar/x2h-crazylight-mini.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [X2N CrazyLight Medium](../devices/pulsar/x2n-crazylight-medium.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [X2N CrazyLight Mini](../devices/pulsar/x2n-crazylight-mini.json) | Mouse | USB 3710:5406 | Pulsar | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/pulsar_models.h) |
| Pulsar | [X3 CrazyLight Medium](../devices/pulsar/x3-crazylight-medium.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [X3 CrazyLight Mini](../devices/pulsar/x3-crazylight-mini.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [Xlite CrazyLight Medium](../devices/pulsar/xlite-crazylight-medium.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Pulsar | [Xlite CrazyLight Mini](../devices/pulsar/xlite-crazylight-mini.json) | Mouse | USB 3710:5406 | Pulsar | experimental |
| Razer | [Barracuda X (2021)](../devices/razer/barracuda-x-2021.json) | Headset | USB 1532:0536 | Avnera | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/razer_headset.cpp) |
| Razer | [BlackShark V2 Pro (2020)](../devices/razer/blackshark-v2-pro-2020.json) | Headset | USB 1532:0528 | Avnera | experimental |
| Razer | [Nari](../devices/razer/nari.json) | Headset | USB 1532:051C | Avnera | experimental |
| Redragon | [M913 Impact Elite](../devices/redragon/m913-impact-elite.json) | Mouse | USB 3554:F55E, USB 3554:F5D5 | Compx | experimental |
| Redragon | [M916 Pro 1K](../devices/redragon/m916-pro-1k.json) | Mouse | USB 3554:F55D | Compx | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/kysona.cpp) |
| Samsung | [Galaxy Buds](../devices/samsung/galaxy.json) | Headset | Bluetooth RFCOMM | Galaxy | experimental |
| Sony | [DualSense Edge](../devices/sony/dualsense-edge.json) | Gamepad | Bluetooth 054C:0DF2, USB 054C:0DF2 | DualSense | experimental |
| Sony | [DualSense](../devices/sony/dualsense.json) | Gamepad | Bluetooth 054C:0CE6, USB 054C:0CE6 | DualSense | experimental |
| Sony | [DualShock 4](../devices/sony/dualshock-4.json) | Gamepad | Bluetooth 054C:05C4, Bluetooth 054C:09CC, USB 054C:05C4, USB 054C:09CC, USB 054C:0BA0 | Ds4 | experimental |
| SteelSeries | [Arctis 1 Wireless Xbox](../devices/steelseries/arctis-1-wireless-xbox.json) | Headset | USB 1038:12B6 | Arctis1 | experimental |
| SteelSeries | [Arctis 1 Wireless](../devices/steelseries/arctis-1-wireless.json) | Headset | USB 1038:12B3 | Arctis1 | experimental |
| SteelSeries | [Arctis 7](../devices/steelseries/arctis-7.json) | Headset | USB 1038:1260, USB 1038:12AD | Arctis7 | experimental |
| SteelSeries | [Arctis 7X](../devices/steelseries/arctis-7x.json) | Headset | USB 1038:12D7 | Arctis1 | experimental |
| SteelSeries | [Arctis Pro](../devices/steelseries/arctis-pro.json) | Headset | USB 1038:1252 | Arctis7 | experimental |
| Taidu | [TSG808](../devices/taidu/tsg808.json) | Mouse | USB 3554:F5D5 | Compx | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/README.md) |
| VXE | [Dragonfly 4K receiver](../devices/vxe/dragonfly-4k-receiver.json) | Mouse | USB 3554:F505, USB 3554:F506 | Compx | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/kysona.cpp) |
| VXE | [Dragonfly R1 Pro](../devices/vxe/dragonfly-r1-pro.json) | Mouse | USB 373B:1272 | Compx | experimental |
| VXE | [Dragonfly R1 receiver](../devices/vxe/dragonfly-r1-receiver.json) | Mouse | USB 3554:F58A, USB 3554:F58E | Compx | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/kysona.cpp) |
| VXE | [Dragonfly R1 SE+](../devices/vxe/dragonfly-r1-se-plus.json) | Mouse | USB 3554:F58F, USB 373B:1085 | Compx | experimental |
| VXE | [Dragonfly R1](../devices/vxe/dragonfly-r1.json) | Mouse | USB 3554:F58C | Compx | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/src/drivers/kysona.cpp) |
| ZAOPIN | [Z2 Max](../devices/zaopin/z2-max.json) | Mouse | USB 3554:F50D, USB 3554:F50F, USB 3554:F517, USB 3554:F524, USB 3554:F526, USB 3554:F527 | Zaopin | experimental |
| ZAOPIN | [Z2 Mini](../devices/zaopin/z2-mini.json) | Mouse | USB 3554:F527 | Zaopin | [upstream](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor/blob/1f964ae12d515db57d58ed150707927ab30bf7b9/docs/zaopin_8k_receiver.md) |
| ZAOPIN | [Z2](../devices/zaopin/z2.json) | Mouse | USB 3554:F524 | Zaopin | experimental |
