use crate::device::{address, Device, GeneratedName, Kind, Reading, Scan};
use std::{collections::HashMap, fs, path::Path};
use zbus::{OwnedObjectPath, OwnedVariant};

type Props = HashMap<String, OwnedVariant>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Props>>;

fn string(p: &Props, name: &str) -> String {
    p.get(name)
        .and_then(|v| <&str>::try_from(v).ok())
        .unwrap_or_default()
        .into()
}
fn number(p: &Props, name: &str) -> u32 {
    p.get(name).and_then(|v| u32::try_from(v).ok()).unwrap_or(0)
}
fn flag(p: &Props, name: &str) -> Option<bool> {
    p.get(name).and_then(|v| bool::try_from(v).ok())
}
fn read(path: &Path, name: &str) -> String {
    fs::read_to_string(path.join(name))
        .unwrap_or_default()
        .trim()
        .into()
}

pub fn power_key(path: &Path) -> String {
    let unique = read(&path.join("device"), "uniq");
    if let Some(key) = address(&unique) {
        return key;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if let Some(key) = name
        .strip_prefix("hid-")
        .and_then(|s| s.strip_suffix("-battery"))
        .and_then(address)
    {
        return key;
    }
    let device = path
        .join("device")
        .canonicalize()
        .or_else(|_| path.canonicalize());
    format!(
        "sys:{}",
        device.unwrap_or_else(|_| path.to_owned()).display()
    )
}

fn sysfs(scan: &mut Scan, folder: &Path) {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) => {
            scan.warnings.push(format!(
                "[SHINPI-POWER-DIR] Cannot list power supplies: {e}"
            ));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                scan.warnings.push(format!(
                    "[SHINPI-POWER-ENTRY] Cannot read a power supply entry: {e}"
                ));
                continue;
            }
        };
        let path = entry.path();
        if read(&path, "scope") != "Device" || read(&path, "present") == "0" {
            continue;
        }
        let model = read(&path, "model_name");
        let unnamed = model.is_empty();
        let name = if unnamed {
            "Wireless device".into()
        } else {
            model
        };
        let mut device = Device::new(
            power_key(&path),
            name.clone(),
            Kind::from_name(&name),
            "Linux power_supply",
        );
        device.generated = unnamed.then_some(GeneratedName::Wireless);
        device.reading.charging = read(&path, "status") == "Charging";
        device.reading.level = match read(&path, "capacity_level").as_str() {
            "Critical" => Some("Критический"),
            "Low" => Some("Низкий"),
            "Normal" => Some("Средний"),
            "High" => Some("Высокий"),
            "Full" => Some("Полный"),
            _ => None,
        }
        .map(str::to_owned);
        device.reading.percent = read(&path, "capacity")
            .parse::<u8>()
            .ok()
            .filter(|p| *p <= 100);
        device.reading.approximate =
            device.reading.percent.is_none() && device.reading.level.is_some();
        scan.insert(device);
    }
}

async fn bluez(connection: &zbus::Connection, scan: &mut Scan) -> zbus::Result<()> {
    let proxy = zbus::Proxy::new(
        connection,
        "org.bluez",
        "/",
        "org.freedesktop.DBus.ObjectManager",
    )
    .await?;
    let objects: Objects = proxy.call("GetManagedObjects", &()).await?;
    for (path, interfaces) in &objects {
        let Some(info) = interfaces.get("org.bluez.Device1") else {
            continue;
        };
        if flag(info, "Connected") != Some(true) {
            continue;
        }
        let Some(key) = address(&string(info, "Address")) else {
            continue;
        };
        let alias = string(info, "Alias");
        let name = if alias.is_empty() {
            string(info, "Name")
        } else {
            alias
        };
        let unnamed = name.is_empty() || address(&name).is_some();
        let name = if unnamed {
            "Bluetooth device".into()
        } else {
            name
        };
        let kind = match string(info, "Icon").as_str() {
            "input-mouse" => Kind::Mouse,
            "input-keyboard" => Kind::Keyboard,
            "audio-headset" | "audio-headphones" => Kind::Headset,
            "input-gaming" => Kind::Gamepad,
            _ => Kind::from_name(&name),
        };
        if flag(info, "Paired") == Some(true) {
            let services = info
                .get("UUIDs")
                .and_then(|v| v.try_clone().ok())
                .and_then(|v| Vec::<String>::try_from(v).ok())
                .unwrap_or_default();
            if let Some(result) = crate::protocols::earbuds::poll(connection, path, &services).await
            {
                match result {
                    Ok(parts) => {
                        for (part, reading) in ["L", "R", "Case"].into_iter().zip(parts) {
                            if let Some(reading) = reading {
                                let mut ear = Device::new(
                                    format!("{key}:{part}"),
                                    format!("{name} · {part}"),
                                    Kind::Headset,
                                    "Bluetooth RFCOMM",
                                );
                                ear.generated = Some(GeneratedName::Earbud {
                                    name: (!unnamed).then(|| name.clone()),
                                    part: part.into(),
                                });
                                ear.reading = reading;
                                scan.insert(ear);
                            }
                        }
                    }
                    Err(e) => scan.warnings.push(e),
                }
            }
        }
        let mut device = Device::new(key, name, kind, "BlueZ");
        device.generated = unnamed.then_some(GeneratedName::Bluetooth);
        device.reading.percent = interfaces
            .get("org.bluez.Battery1")
            .and_then(|p| p.get("Percentage"))
            .and_then(|v| u8::try_from(v).ok())
            .filter(|p| *p <= 100);
        scan.insert(device);
    }
    Ok(())
}

fn upower_device(path: &str, props: &Props) -> Option<Device> {
    if flag(props, "IsPresent") == Some(false) || flag(props, "PowerSupply") != Some(false) {
        return None;
    }
    let kind = match number(props, "Type") {
        5 => Kind::Mouse,
        6 => Kind::Keyboard,
        17 | 19 => Kind::Headset,
        12 => Kind::Gamepad,
        13..=16 | 18 | 20..=22 | 28 => Kind::Other,
        _ => return None,
    };
    let model = string(props, "Model");
    let unnamed = model.trim().is_empty();
    let name = if unnamed {
        "Wireless device".into()
    } else {
        model
    };
    let serial = string(props, "Serial");
    let native = string(props, "NativePath");
    let native_name = Path::new(&native).file_name().unwrap_or_default();
    let battery_path = Path::new("/sys/class/power_supply").join(native_name);
    let native_key =
        (!native_name.is_empty() && battery_path.exists()).then(|| power_key(&battery_path));
    // UPower's object path may contain a renumbered hidpp_battery_N node.
    let key = address(&serial).unwrap_or_else(|| {
        if !serial.is_empty() {
            format!("serial:{serial}:{name}")
        } else {
            native_key.clone().unwrap_or_else(|| path.to_owned())
        }
    });
    let mut device = Device::new(key, name, kind, "UPower");
    device.generated = unnamed.then_some(GeneratedName::Wireless);
    if !serial.is_empty() {
        device.native_id = native_key.map(|key| format!("UPower:{key}"));
    }
    device.updated_at = props
        .get("UpdateTime")
        .and_then(|value| u64::try_from(value).ok())
        .unwrap_or_default();
    device.reading = Reading {
        percent: if number(props, "BatteryLevel") == 1 {
            props
                .get("Percentage")
                .and_then(|v| f64::try_from(v).ok())
                .filter(|v| v.is_finite() && (0.0..=100.0).contains(v))
                .map(|v| v.round() as u8)
        } else {
            None
        },
        level: match number(props, "BatteryLevel") {
            3 => Some("Низкий"),
            4 => Some("Критический"),
            6 => Some("Средний"),
            7 => Some("Высокий"),
            8 => Some("Полный"),
            _ => None,
        }
        .map(str::to_owned),
        charging: number(props, "State") == 1,
        approximate: matches!(number(props, "BatteryLevel"), 3..=8),
    };
    Some(device)
}

async fn upower(connection: &zbus::Connection, scan: &mut Scan) -> zbus::Result<()> {
    let root = zbus::Proxy::new(
        connection,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
    )
    .await?;
    let paths: Vec<OwnedObjectPath> = root.call("EnumerateDevices", &()).await?;
    for path in paths {
        let properties = zbus::Proxy::new(
            connection,
            "org.freedesktop.UPower",
            path.as_str(),
            "org.freedesktop.DBus.Properties",
        )
        .await?;
        // Hot unplug can remove an object after enumeration.
        match properties
            .call::<_, _, Props>("GetAll", &("org.freedesktop.UPower.Device",))
            .await
        {
            Ok(props) => {
                if let Some(device) = upower_device(path.as_str(), &props) {
                    scan.insert(device);
                }
            }
            Err(zbus::Error::MethodError(ref name, ..))
                if name.as_str() == "org.freedesktop.DBus.Error.UnknownObject" => {}
            Err(e) => scan.warnings.push(format!(
                "[SHINPI-UPOWER-PROPERTIES] Cannot read UPower properties: {e}"
            )),
        }
    }
    Ok(())
}

const KDE_CONNECT: &str = "org.kde.kdeconnect";

async fn phone(connection: &zbus::Connection, id: &str) -> Option<Device> {
    let path = format!("/modules/kdeconnect/devices/{id}");
    let info = zbus::proxy::Builder::<zbus::Proxy>::new(connection)
        .destination(KDE_CONNECT)
        .path(path.as_str())
        .interface("org.kde.kdeconnect.device")
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .ok()?;
    let kind: String = info.get_property("type").await.ok()?;
    if !matches!(kind.as_str(), "phone" | "smartphone") {
        return None;
    }
    let name: String = info.get_property("name").await.ok()?;
    let battery = zbus::Proxy::new(
        connection,
        KDE_CONNECT,
        format!("{path}/battery"),
        "org.freedesktop.DBus.Properties",
    )
    .await
    .ok()?;
    let props: Props = battery
        .call("GetAll", &("org.kde.kdeconnect.device.battery",))
        .await
        .ok()?;
    let charge = i32::try_from(props.get("charge")?).ok()?;
    if !(0..=100).contains(&charge) || flag(&props, "hasBattery") == Some(false) {
        return None;
    }
    let mut device = Device::new(id.into(), name, Kind::Phone, "KDE Connect");
    device.reading.percent = Some(charge as u8);
    device.reading.charging = flag(&props, "isCharging")?;
    Some(device)
}

async fn kde_connect(connection: &zbus::Connection, scan: &mut Scan) -> zbus::Result<()> {
    // Don't launch KDE Connect on desktops where it isn't running.
    let bus = zbus::fdo::DBusProxy::new(connection).await?;
    if !bus.name_has_owner(KDE_CONNECT.try_into()?).await? {
        return Ok(());
    }
    let daemon = zbus::Proxy::new(
        connection,
        KDE_CONNECT,
        "/modules/kdeconnect",
        "org.kde.kdeconnect.daemon",
    )
    .await?;
    // Only reachable, paired devices. The battery plugin can disappear between calls.
    let ids: Vec<String> = daemon.call("devices", &(true, true)).await?;
    for id in ids {
        if let Some(device) = phone(connection, &id).await {
            scan.insert(device);
        }
    }
    Ok(())
}

pub async fn scan() -> Scan {
    let mut scan = Scan::default();
    sysfs(&mut scan, Path::new("/sys/class/power_supply"));
    match zbus::connection::Builder::system()
        .method_timeout(std::time::Duration::from_secs(2))
        .build()
        .await
    {
        Ok(connection) => {
            if let Err(e) = upower(&connection, &mut scan).await {
                scan.warnings.push(format!("[SHINPI-UPOWER] UPower: {e}"));
            }
            if let Err(e) = bluez(&connection, &mut scan).await {
                scan.warnings.push(format!("[SHINPI-BLUEZ] BlueZ: {e}"));
            }
        }
        Err(e) => scan.warnings.push(format!(
            "[SHINPI-DBUS-SYSTEM] System D-Bus unavailable: {e}"
        )),
    }
    let timeout = std::time::Duration::from_secs(2);
    let query = async {
        match zbus::connection::Builder::session()
            .method_timeout(timeout)
            .build()
            .await
        {
            Ok(connection) => kde_connect(&connection, &mut scan).await?,
            Err(e) => scan.warnings.push(format!(
                "[SHINPI-DBUS-SESSION] Session D-Bus unavailable: {e}"
            )),
        }
        Ok::<_, zbus::Error>(())
    };
    match tokio::time::timeout(timeout, query).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => scan
            .warnings
            .push(format!("[SHINPI-KDECONNECT] KDE Connect: {e}")),
        Err(_) => scan
            .warnings
            .push("[SHINPI-KDECONNECT-TIMEOUT] KDE Connect timed out.".into()),
    }
    scan
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::ObjectPath;
    struct Profiles;
    #[zbus::interface(name = "org.bluez.ProfileManager1")]
    impl Profiles {
        fn register_profile(&self, path: ObjectPath<'_>, uuid: &str, options: Props) {
            assert_eq!(path.as_str(), "/io/github/yrmuq/shinpi/Battery");
            assert_eq!(uuid, GALAXY);
            assert_eq!(string(&options, "Role"), "client");
            assert_eq!(flag(&options, "AutoConnect"), Some(false));
        }
        fn unregister_profile(&self, _path: ObjectPath<'_>) {}
    }
    const GALAXY: &str = "2e73a4ad-332d-41fc-90e2-16bef06523f2";
    const BUDS: &str = "/org/bluez/hci0/dev_00_01_02_03_04_05";
    struct Buds;
    #[zbus::interface(name = "org.bluez.Device1")]
    impl Buds {
        #[zbus(property)]
        fn connected(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn paired(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn address(&self) -> &str {
            "00:01:02:03:04:05"
        }
        #[zbus(property)]
        fn name(&self) -> &str {
            "Galaxy Buds+"
        }
        #[zbus(property, name = "UUIDs")]
        fn uuids(&self) -> Vec<&str> {
            vec![GALAXY]
        }
        async fn connect_profile(
            &self,
            #[zbus(header)] header: zbus::message::Header<'_>,
            #[zbus(connection)] conn: &zbus::Connection,
            uuid: &str,
        ) -> zbus::fdo::Result<()> {
            use std::{
                io::Write,
                os::{fd::OwnedFd, unix::net::UnixStream},
            };
            assert_eq!(uuid, GALAXY);
            let (fd, mut peer) = UnixStream::pair().unwrap();
            let fd = zbus::OwnedFd::from(OwnedFd::from(fd));
            peer.write_all(&[
                253, 27, 16, 97, 13, 0, 87, 84, 1, 0, 17, 101, 0, 0, 0, 3, 0, 34, 1, 4, 1, 4, 1, 0,
                0, 0, 3, 0, 30, 85, 221,
            ])
            .unwrap();
            conn.call_method(
                header.sender().cloned(),
                "/io/github/yrmuq/shinpi/Battery",
                Some("org.bluez.Profile1"),
                "NewConnection",
                &(ObjectPath::try_from(BUDS).unwrap(), fd, Props::new()),
            )
            .await?;
            Ok(())
        }
    }

    struct BluetoothDevice;
    #[zbus::interface(name = "org.bluez.Device1")]
    impl BluetoothDevice {
        #[zbus(property)]
        fn connected(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn address(&self) -> &str {
            "aa:bb:cc:dd:ee:ff"
        }
        #[zbus(property)]
        fn alias(&self) -> &str {
            "Test mouse"
        }
        #[zbus(property)]
        fn icon(&self) -> &str {
            "input-mouse"
        }
    }
    struct BluetoothBattery;
    #[zbus::interface(name = "org.bluez.Battery1")]
    impl BluetoothBattery {
        #[zbus(property)]
        fn percentage(&self) -> u8 {
            0
        }
    }
    struct PowerService;
    #[zbus::interface(name = "org.freedesktop.UPower")]
    impl PowerService {
        fn enumerate_devices(&self) -> Vec<OwnedObjectPath> {
            vec![OwnedObjectPath::try_from("/org/freedesktop/UPower/devices/mouse").unwrap()]
        }
    }
    struct PowerDevice;
    #[zbus::interface(name = "org.freedesktop.UPower.Device")]
    impl PowerDevice {
        #[zbus(property)]
        fn is_present(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn power_supply(&self) -> bool {
            false
        }
        #[zbus(property, name = "Type")]
        fn device_type(&self) -> u32 {
            5
        }
        #[zbus(property)]
        fn battery_level(&self) -> u32 {
            3
        }
        #[zbus(property)]
        fn serial(&self) -> &str {
            "AA:BB:CC:DD:EE:FF"
        }
        #[zbus(property)]
        fn model(&self) -> &str {
            "Test mouse"
        }
    }

    #[test]
    fn dbus_sources_remain_separate_and_keep_real_zero() {
        use std::io::{BufRead, BufReader};
        struct Bus(std::process::Child);
        impl Drop for Bus {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let mut bus = Bus(std::process::Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("dbus-daemon"));
        let mut address = String::new();
        BufReader::new(bus.0.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let server = zbus::connection::Builder::address(address.trim())
                .name("org.bluez")
                .name("org.freedesktop.UPower")
                .serve_at("/", zbus::fdo::ObjectManager)
                .serve_at("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF", BluetoothDevice)
                .serve_at("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF", BluetoothBattery)
                .serve_at("/org/freedesktop/UPower", PowerService)
                .serve_at("/org/freedesktop/UPower/devices/mouse", PowerDevice)
                .build()
                .await
                .unwrap();
            let client = zbus::connection::Builder::address(address.trim())
                .build()
                .await
                .unwrap();
            let mut scan = Scan::default();
            upower(&client, &mut scan).await.unwrap();
            bluez(&client, &mut scan).await.unwrap();
            assert_eq!(scan.devices.len(), 2);
            assert_ne!(scan.devices[0].id, scan.devices[1].id);
            assert!(scan.devices[0].id.contains("aa:bb:cc:dd:ee:ff"));
            assert_eq!(scan.devices[0].reading.text(), "25%");
            assert_eq!(scan.devices[1].reading.text(), "0%");
            assert_eq!(scan.devices[1].kind, Kind::Mouse);
            server
                .object_server()
                .at("/org/bluez", Profiles)
                .await
                .unwrap();
            server.object_server().at(BUDS, Buds).await.unwrap();
            bluez(&client, &mut scan).await.unwrap();
            assert!(scan.warnings.is_empty(), "{:?}", scan.warnings);
            for (part, level) in [("L", 87), ("R", 84)] {
                let id = format!("Bluetooth RFCOMM:bt:00:01:02:03:04:05:{part}");
                assert_eq!(scan.find(&id).unwrap().reading.percent, Some(level));
            }
            assert!(scan
                .find("Bluetooth RFCOMM:bt:00:01:02:03:04:05:Case")
                .is_none());
        });
    }
    #[test]
    fn source_failures_and_generated_names_do_not_replace_user_names() {
        let mut scan = Scan::default();
        sysfs(&mut scan, Path::new("/dev/null"));
        assert!(scan.warnings[0].starts_with("[SHINPI-POWER-DIR]"));
        let ru = crate::i18n::Catalog::load("Russian");
        for (ty, kind) in [
            (12u32, Kind::Gamepad),
            (17, Kind::Headset),
            (18, Kind::Other),
            (19, Kind::Headset),
            (28, Kind::Other),
        ] {
            let props = Props::from([
                ("Type".into(), ty.into()),
                ("PowerSupply".into(), false.into()),
            ]);
            let found = upower_device("/one", &props).unwrap();
            assert_eq!(found.kind, kind);
            assert_eq!(found.display_name(&ru), "Беспроводное устройство");
        }
        let mut cfg = crate::config::Config::default();
        let mut d = Device::new(
            "x".into(),
            "Wireless device".into(),
            Kind::Headset,
            "Bluetooth RFCOMM",
        );
        assert_eq!(d.display_name(&ru), "Wireless device");
        d.generated = Some(GeneratedName::Earbud {
            name: Some("My Buds".into()),
            part: "Case".into(),
        });
        cfg.add(&d);
        let saved: crate::config::Config =
            serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
        assert_eq!(saved.devices[0].display_name(&ru), "My Buds · Футляр");
    }

    #[test]
    fn upower_preserves_coarse_unknown_and_zero_without_inventing_percentages() {
        let mut p = Props::from([
            ("Type".into(), OwnedVariant::from(5u32)),
            ("PowerSupply".into(), OwnedVariant::from(false)),
            ("BatteryLevel".into(), OwnedVariant::from(3u32)),
            ("Percentage".into(), OwnedVariant::from(10.0f64)),
        ]);
        let d = upower_device("/mouse", &p).unwrap();
        assert_ne!(d.id, upower_device("/another_mouse", &p).unwrap().id);
        assert_eq!(d.reading.percent, None);
        assert_eq!(d.reading.text(), "25%");
        p.insert("BatteryLevel".into(), OwnedVariant::from(0u32));
        assert!(!upower_device("/mouse", &p).unwrap().has_reading());
        p.insert("BatteryLevel".into(), OwnedVariant::from(1u32));
        p.insert("Percentage".into(), OwnedVariant::from(0.0f64));
        assert_eq!(
            upower_device("/mouse", &p).unwrap().reading.percent,
            Some(0)
        );
        p.insert("Percentage".into(), OwnedVariant::from(f64::NAN));
        assert_eq!(upower_device("/mouse", &p).unwrap().reading.percent, None);
        p.insert("PowerSupply".into(), OwnedVariant::from(true));
        assert!(upower_device("/mouse", &p).is_none());
    }
}
