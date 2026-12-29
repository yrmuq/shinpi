"""Run under a private session bus and display with the installed package."""
import asyncio
import os
import signal as signals
import sys
import tempfile
from pathlib import Path

from dbus_next import Variant
from dbus_next.aio import MessageBus
from dbus_next.service import ServiceInterface, method, signal
from PIL import ImageGrab

APPEARANCE = "org.freedesktop.appearance"
WINDOW = "org.kde.kdeglobals.Colors:Window"


class Settings(ServiceInterface):
    scheme = 2
    window = None

    @method()
    def ReadAll(self, namespaces: 'as') -> 'a{sa{sv}}':
        values = {APPEARANCE: {"color-scheme": Variant("u", self.scheme)}}
        if self.window:
            values[WINDOW] = {"BackgroundNormal": Variant("s", self.window)}
        return values

    @signal()
    def SettingChanged(self, window=False) -> 'ssv':
        if window:
            return [WINDOW, "BackgroundNormal", Variant("s", self.window)]
        return [APPEARANCE, "color-scheme", Variant("u", self.scheme)]


class Watcher(ServiceInterface):
    @method()
    def RegisterStatusNotifierItem(self, name: 's'):
        self.item.set_result(name)


async def main():
    bus = await MessageBus().connect()
    settings = Settings("org.freedesktop.portal.Settings")
    watcher = Watcher("org.kde.StatusNotifierWatcher")
    watcher.item = asyncio.get_running_loop().create_future()
    bus.export("/org/freedesktop/portal/desktop", settings)
    bus.export("/StatusNotifierWatcher", watcher)
    await bus.request_name("org.freedesktop.portal.Desktop")
    await bus.request_name("org.kde.StatusNotifierWatcher")
    # Keep the sandbox view of kdeglobals stale throughout both switches.
    globals_file = Path(os.environ["XDG_CONFIG_HOME"]) / "kdeglobals"
    globals_file.write_text("[Colors:Window]\nBackgroundNormal=239,240,241\n")
    process = await asyncio.create_subprocess_exec(*sys.argv[1:], start_new_session=True)
    try:
        name = await asyncio.wait_for(watcher.item, 15)
        path = "/StatusNotifierItem"
        obj = bus.get_proxy_object(name, path, await bus.introspect(name, path))
        item = obj.get_interface("org.kde.StatusNotifierItem")

        async def verify(dark, visible, shade=None, window_first=False):
            scheme = 1 if dark else 2
            color = ",".join([str(shade)] * 3) if shade else None
            if window_first:
                settings.window = color
                settings.SettingChanged(True)
                await asyncio.sleep(.2)
            if settings.scheme != scheme:
                settings.scheme = scheme
                if not color:
                    settings.window = None
                settings.SettingChanged()
            if color and color != settings.window:
                settings.window = color
                settings.SettingChanged(True)
            ink = bytes.fromhex("fffcfcfc" if dark else "ff232629")
            for _ in range(50):
                await asyncio.sleep(.1)
                pixels = (await item.get_icon_pixmap())[0][2]
                if ink not in pixels:
                    continue
                if visible:
                    image = ImageGrab.grab(xdisplay=os.environ["DISPLAY"])
                    background = (shade or (32 if dark else 240),) * 3
                    if not any(rgb == background and n >= 1000 for n, rgb in image.getcolors(100000)):
                        continue
                print(f"Verified dark={dark}, panel open={visible}")
                return
            raise AssertionError(f"Stale appearance: dark={dark}, panel open={visible}")

        await verify(False, False)
        await verify(True, False)
        await item.call_activate(900, 600)
        await verify(True, True)
        await verify(True, True, 48)
        await verify(False, True)
        await verify(False, True, 246)
        await verify(True, True, 42, window_first=True)
        await asyncio.sleep(2.2)
        await verify(True, True, 42)
    finally:
        if process.returncode is None:
            os.killpg(process.pid, signals.SIGTERM)
        await process.wait()
        bus.disconnect()


with tempfile.TemporaryDirectory() as config:
    os.environ["XDG_CONFIG_HOME"] = config
    asyncio.run(asyncio.wait_for(main(), 45))
