use crate::{
    device::{address, Device, Scan},
    protocols::{self, Error, Profile, Protocol, PROFILES},
};
use hidapi::{BusType, DeviceInfo, HidApi};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    time::{Duration, Instant},
};

fn profile(info: &DeviceInfo) -> Option<&'static Profile> {
    let bt = match info.bus_type() {
        BusType::Bluetooth => true,
        BusType::Usb => false,
        _ => return None,
    };
    let p = PROFILES.iter().find(|p| {
        p.matches(
            bt,
            info.vendor_id(),
            info.product_id(),
            info.usage_page(),
            info.usage(),
            info.product_string().unwrap_or_default(),
        )
    })?;
    p.interface
        .is_none_or(|n| i32::from(n) == info.interface_number())
        .then_some(p)
}

fn serial_key(vid: u16, pid: u16, interface: i32, serial: &str) -> Option<String> {
    let serial = serial.trim();
    if serial.is_empty()
        || serial.chars().any(char::is_control)
        || serial.chars().all(|c| c == '0')
        || matches!(
            serial.to_ascii_lowercase().as_str(),
            "unknown" | "none" | "default" | "n/a"
        )
    {
        return None;
    }
    Some(format!(
        "usb-serial:{vid:04x}:{pid:04x}:{interface}:{}:{serial}",
        serial.len()
    ))
}

fn keys(info: &DeviceInfo) -> (String, Option<String>) {
    let raw_path = info.path().to_string_lossy();
    let node = Path::new(raw_path.as_ref()).file_name().unwrap_or_default();
    let sysfs = Path::new("/sys/class/hidraw").join(node).join("device");
    let unique = fs::read_to_string(sysfs.join("uniq")).unwrap_or_default();
    if let Some(key) = address(&unique).or_else(|| info.serial_number().and_then(address)) {
        return (key, None);
    }
    let path = format!("sys:{}", sysfs.canonicalize().unwrap_or(sysfs).display());
    let serial = if matches!(info.bus_type(), BusType::Usb) {
        let key = |s: &str| {
            serial_key(
                info.vendor_id(),
                info.product_id(),
                info.interface_number(),
                s,
            )
        };
        info.serial_number().and_then(key).or_else(|| key(&unique))
    } else {
        None
    };
    (path, serial)
}

fn status(error: &Error) -> String {
    match error {
        Error::Disconnected => "[SHINPI-HID-OFFLINE] Device disconnected".into(),
        Error::Sleeping => "[SHINPI-HID-SLEEP] Device is asleep".into(),
        Error::Timeout => {
            "[SHINPI-HID-TIMEOUT] No response: device is asleep or unavailable".into()
        }
        Error::Invalid => "[SHINPI-HID-INVALID] Invalid battery report".into(),
        Error::Identity => "[SHINPI-HID-COMPX-IDENTITY] Unsupported CompX model".into(),
        Error::Unsupported => "[SHINPI-HID-UNSUPPORTED] Unsupported battery protocol".into(),
        Error::Io(e) => format!("[SHINPI-HID-READ] Could not read the HID battery level: {e}"),
    }
}

fn open_error(error: hidapi::HidError) -> String {
    let detail = error.to_string();
    if detail.to_ascii_lowercase().contains("permission denied") || detail.contains("os error 13") {
        "[SHINPI-HID-ACCESS] HID access required: install the udev rules and reconnect the receiver"
            .into()
    } else {
        format!("[SHINPI-HID-OPEN] Could not open the HID device: {detail}")
    }
}

#[derive(Default)]
pub struct Scanner {
    waiting: HashMap<String, Pause>,
}
#[derive(Clone)]
struct Pause {
    until: Instant,
    delay: u64,
    status: String,
}
impl Pause {
    fn next(error: &Error, previous: Option<&Self>) -> Option<Self> {
        if !matches!(
            error,
            Error::Sleeping | Error::Disconnected | Error::Timeout
        ) {
            return None;
        }
        let delay = previous.map_or(120, |p| (p.delay * 2).clamp(120, 300));
        Some(Self {
            until: Instant::now() + Duration::from_secs(delay),
            delay,
            status: status(error),
        })
    }
}

impl Scanner {
    pub fn scan(&mut self, scan: &mut Scan, manual: bool) {
        let api = match HidApi::new() {
            Ok(api) => api,
            Err(error) => {
                scan.warnings.push(format!("[SHINPI-HID] HID: {error}"));
                return;
            }
        };
        let mut paths = HashSet::new();
        let mut previous = std::mem::take(&mut self.waiting);
        let mut serials = HashMap::new();
        let mut candidates = Vec::new();
        for info in api.device_list() {
            let Some(p) = profile(info) else { continue };
            if !paths.insert(info.path().to_bytes()) {
                continue;
            }
            let (path, serial) = keys(info);
            if let Some(key) = &serial {
                *serials.entry(key.clone()).or_insert(0) += 1;
            }
            candidates.push((info, p, path, serial));
        }
        for (info, p, path, serial) in candidates {
            let product = info.product_string().unwrap_or_default();
            let serial = serial.filter(|key| serials.get(key) == Some(&1));
            let key = serial.as_ref().unwrap_or(&path);
            let multi = p.protocol == Protocol::HidppMulti;
            let mut handle = None;
            for slot in 1..=if multi { 6 } else { 1 } {
                let mut row = Device::new(
                    key.clone(),
                    p.name_for(product, None).into(),
                    p.kind,
                    p.source(),
                );
                if serial.is_some() {
                    row.native_id = Some(format!("{}:{path}", p.source()));
                }
                if multi {
                    if let Some(native) = &mut row.native_id {
                        native.push_str(&format!("/slot{slot}"));
                    }
                    row.id.push_str(&format!("/slot{slot}"));
                    row.name.push_str(&format!(" #{slot}"));
                }
                let pause = previous.remove(&row.id);
                if let Some(wait) = pause
                    .as_ref()
                    .filter(|w| !manual && Instant::now() < w.until)
                {
                    row.status = wait.status.clone();
                    self.waiting.insert(row.id.clone(), wait.clone());
                    if !multi {
                        scan.insert(row)
                    }
                    continue;
                }
                let d = match handle
                    .get_or_insert_with(|| info.open_device(&api).map_err(open_error))
                {
                    Ok(d) => d,
                    Err(message) => {
                        row.status = message.clone();
                        scan.insert(row);
                        break;
                    }
                };
                match protocols::query(d, p, product, slot, &mut row.name, &mut row.kind) {
                    Ok(reading) => {
                        row.reading = reading;
                        // Frequent polling keeps GLW keyboards awake.
                        if p.protocol == Protocol::Glw {
                            self.waiting.insert(
                                row.id.clone(),
                                Pause {
                                    until: Instant::now() + Duration::from_secs(600),
                                    delay: 0,
                                    status: String::new(),
                                },
                            );
                        }
                    }
                    Err(error) => {
                        row.status = status(&error);
                        if let Some(wait) = Pause::next(&error, pause.as_ref()) {
                            self.waiting.insert(row.id.clone(), wait);
                        }
                        // Unpaired Logitech slots are not devices.
                        if multi && !matches!(error, Error::Io(_)) {
                            continue;
                        }
                    }
                }
                scan.insert(row);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn usb_serial_promotes_existing_selection_without_losing_names() {
        use crate::{config::Config, device::Kind};
        let make = |serial: &str, interface| serial_key(1, 2, interface, serial);
        assert!(make("0000000", 2).is_none());
        let id = make("ABC12345", 2).unwrap();
        assert_ne!(make("ABC12345", 3).unwrap(), id);
        let old = Device::new(
            "sys:port1".into(),
            "Original".into(),
            Kind::Mouse,
            "USB HID",
        );
        let mut cfg = Config::default();
        cfg.add(&old);
        cfg.devices[0].name = "Custom".into();
        let mut mouse = Device::new(id, "Mouse".into(), Kind::Mouse, "USB HID");
        mouse.native_id = Some(old.id.clone());
        let mut scan = Scan::default();
        scan.insert(mouse.clone());
        assert!(cfg.observe(&scan));
        assert_eq!(cfg.devices[0].id, mouse.id);
        let mut scan = Scan::default();
        mouse.native_id = Some("USB HID:sys:port2".into());
        mouse.reading.percent = Some(88);
        scan.insert(mouse);
        let mut other = Device::new(
            make("PQR12345", 2).unwrap(),
            "Mouse".into(),
            Kind::Mouse,
            "USB HID",
        );
        other.native_id = Some(old.id);
        other.reading.percent = Some(22);
        scan.insert(other);
        assert!(cfg.observe(&scan));
        assert_eq!(cfg.devices[0].name, "Custom");
        assert_eq!(cfg.devices[0].reading.percent, Some(88));
    }

    #[test]
    fn only_unavailable_devices_back_off() {
        let mut delay = None;
        for secs in [120, 240, 300, 300] {
            delay = Pause::next(&Error::Timeout, delay.as_ref());
            assert_eq!(delay.as_ref().unwrap().delay, secs);
        }
        assert!(Pause::next(&Error::Invalid, delay.as_ref()).is_none());
        assert!(Pause::next(&Error::Io("read failed".into()), None).is_none());
        assert_ne!(status(&Error::Sleeping), status(&Error::Disconnected));
        assert_ne!(status(&Error::Timeout), status(&Error::Sleeping));
    }
}
