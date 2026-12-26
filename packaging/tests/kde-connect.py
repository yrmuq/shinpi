"""Check phone discovery through the installed package on a private session bus."""
import asyncio
import json
import sys

from dbus_next import PropertyAccess
from dbus_next.aio import MessageBus
from dbus_next.service import ServiceInterface, dbus_property, method


class Daemon(ServiceInterface):
    @method()
    def devices(self, reachable: 'b', paired: 'b') -> 'as':
        assert reachable and paired
        return ["absent", "laptop", "unknown", "invalid", "first", "second"]


class Device(ServiceInterface):
    @dbus_property(access=PropertyAccess.READ)
    def type(self) -> 's':
        return self.kind

    @dbus_property(access=PropertyAccess.READ, name="name")
    def device_name(self) -> 's':
        return "Test phone"


class Battery(ServiceInterface):
    @dbus_property(access=PropertyAccess.READ)
    def hasBattery(self) -> 'b':
        return self.present

    @dbus_property(access=PropertyAccess.READ)
    def charge(self) -> 'i':
        return self.percent

    @dbus_property(access=PropertyAccess.READ)
    def isCharging(self) -> 'b':
        return self.charging


async def main():
    bus = await MessageBus().connect()
    root = "/modules/kdeconnect"
    bus.export(root, Daemon("org.kde.kdeconnect.daemon"))
    for key, kind, percent, charging in [
        ("absent", "phone", 0, False),
        ("laptop", "laptop", 80, True),
        ("unknown", "phone", -1, True),
        ("invalid", "phone", 101, False),
        ("first", "phone", 0, True),
        ("second", "smartphone", 100, False),
    ]:
        path = f"{root}/devices/{key}"
        device = Device("org.kde.kdeconnect.device")
        device.kind = kind
        battery = Battery("org.kde.kdeconnect.device.battery")
        battery.present = key != "absent"
        battery.percent, battery.charging = percent, charging
        bus.export(path, device)
        bus.export(path + "/battery", battery)
    await bus.request_name("org.kde.kdeconnect")
    process = await asyncio.create_subprocess_exec(*sys.argv[1:], "--once", stdout=asyncio.subprocess.PIPE)
    output, _ = await process.communicate()
    assert process.returncode == 0
    data = json.loads(output)
    phones = [d for d in data["devices"] if d["source"] == "KDE Connect"]
    assert [(d["name"], d["kind"], d["reading"]["percent"], d["reading"]["charging"])
            for d in phones] == [("Test phone", "Phone", 0, True), ("Test phone", "Phone", 100, False)], data
    bus.disconnect()


asyncio.run(asyncio.wait_for(main(), 25))
