mod compx;
mod controllers;
pub mod earbuds;
mod headsets;
mod hidpp;
mod keyboards;
mod mice;

use crate::device::{Kind, Reading};
use hidapi::HidDevice;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    Zaopin,
    Compx,
    Pulsar,
    Hidpp,
    HidppMulti,
    Xbox,
    EightBitDo,
    Ds4,
    DualSense,
    Blk,
    Glw,
    Retro,
    Haste,
    Race,
    Avnera,
    Arctis1,
    Arctis7,
    Quantum,
    Quantum3,
}

pub struct Profile {
    pub bt: bool,
    pub vid: u16,
    pub pid: u16,
    pub page: u16,
    pub usage: u16,
    pub interface: Option<u8>,
    pub protocol: Protocol,
    pub kind: Kind,
    pub name: &'static str,
    pub fallback: &'static str,
    pub ids: &'static [[u8; 2]],
    pub product: Option<&'static str>,
}

pub static PROFILES: &[Profile] = include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

impl Profile {
    pub fn source(&self) -> &'static str {
        use Protocol::*;
        if self.bt {
            return "Bluetooth HID";
        }
        match self.protocol {
            Zaopin | Compx | Pulsar => "USB HID · Compx",
            Hidpp | HidppMulti => "USB HID · HID++",
            Blk => "USB HID · V9",
            _ => "USB HID",
        }
    }

    pub fn matches(
        &self,
        bt: bool,
        vid: u16,
        pid: u16,
        page: u16,
        usage: u16,
        product: &str,
    ) -> bool {
        (self.bt, self.vid, self.pid, self.page, self.usage) == (bt, vid, pid, page, usage)
            && self
                .product
                .is_none_or(|s| s.eq_ignore_ascii_case(product.trim()))
    }

    pub fn name_for(&self, product: &str, identity: Option<[u8; 2]>) -> &'static str {
        PROFILES
            .iter()
            .find(|p| {
                p.matches(self.bt, self.vid, self.pid, self.page, self.usage, product)
                    && identity.map_or_else(
                        || p.product.is_some() || p.name.eq_ignore_ascii_case(product.trim()),
                        |id| p.ids.contains(&id),
                    )
            })
            .map_or(self.fallback, |p| p.name)
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Disconnected,
    Sleeping,
    Timeout,
    Invalid,
    Unsupported,
    Identity,
    Io(String),
}

impl From<hidapi::HidError> for Error {
    fn from(e: hidapi::HidError) -> Self {
        Self::Io(e.to_string())
    }
}

type Result<T> = std::result::Result<T, Error>;

fn percent(value: u8, charging: bool) -> Result<Reading> {
    if value > 100 {
        return Err(Error::Invalid);
    }
    Ok(Reading {
        percent: Some(value),
        charging,
        ..Reading::default()
    })
}

fn packed(value: u8) -> Result<Reading> {
    percent(value & 127, value & 128 != 0 && value & 127 < 100)
}

fn full() -> Reading {
    Reading {
        percent: Some(100),
        level: Some("Полный".into()),
        ..Reading::default()
    }
}

fn send(d: &HidDevice, data: &[u8]) -> Result<()> {
    if d.write(data)? != data.len() {
        return Err(Error::Io("Incomplete request write".into()));
    }
    Ok(())
}

fn receive<T>(d: &HidDevice, ms: u64, mut parse: impl FnMut(&[u8]) -> Option<T>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_millis(ms);
    let mut buffer = [0; 128];
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let n = d.read_timeout(&mut buffer, left.as_millis().max(1) as i32)?;
        if n == 0 {
            break;
        }
        if let Some(result) = parse(&buffer[..n]) {
            return Ok(result);
        }
    }
    Err(Error::Timeout)
}

pub fn query(
    d: &HidDevice,
    p: &Profile,
    product: &str,
    slot: u8,
    name: &mut String,
    kind: &mut Kind,
) -> Result<Reading> {
    use Protocol::*;
    match p.protocol {
        Zaopin | Compx | Pulsar => compx::query(d, p, name),
        Hidpp | HidppMulti => hidpp::query(d, slot, p.protocol == HidppMulti, name, kind),
        Ds4 | DualSense | EightBitDo | Xbox => controllers::query(d, p),
        Haste => mice::haste(d, p.pid),
        Retro | Glw => keyboards::query(d, p),
        Blk | Race | Quantum | Quantum3 | Avnera | Arctis1 | Arctis7 => {
            headsets::query(d, p, product)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_catalog_and_rules_are_current() {
        assert_eq!(
            include_str!("../../docs/devices.md"),
            include_str!(concat!(env!("OUT_DIR"), "/devices.md")),
            "Regenerate with SHINPI_UPDATE_CATALOG=1 cargo build"
        );
        assert_eq!(
            include_str!("../../packaging/70-shinpi.rules"),
            include_str!(concat!(env!("OUT_DIR"), "/70-shinpi.rules"))
        );
    }
    #[test]
    fn old_sources_and_receiver_slots_keep_their_ids() {
        use crate::device::same_id;
        for (pid, source) in [
            (0xc53f, "USB HID · HID++"),
            (0x385d, "USB HID · V9"),
            (0xf527, "USB HID · Compx"),
            (0x6006, "Bluetooth HID"),
            (0x02fd, "Bluetooth HID"),
        ] {
            let bt = source == "Bluetooth HID";
            let p = PROFILES
                .iter()
                .find(|p| p.pid == pid && p.bt == bt)
                .unwrap();
            assert_eq!(p.source(), source);
        }
        let base = "USB HID · HID++:sys:/sys/devices/pci/usb1/1-2/1-2:1.0/0003:046D:C548";
        assert!(same_id(
            &format!("{base}.000A/slot1"),
            &format!("{base}.000B/slot1")
        ));
        assert!(!same_id(
            &format!("{base}.000A/slot1"),
            &format!("{base}.000B/slot2")
        ));
    }
    #[test]
    fn shared_receivers_require_evidence() {
        let lookup = |vid, pid, page, usage, product: &str| {
            PROFILES
                .iter()
                .find(|p| p.matches(false, vid, pid, page, usage, product))
        };
        let p = lookup(0x291d, 0x385d, 0xff90, 1, "").unwrap();
        assert_eq!(p.name_for("Dongle", None), "MCHOSE wireless headset");
        assert_eq!(p.name_for("MCHOSE V9 PRO", None), "MCHOSE V9 PRO");
        assert!(lookup(0x291d, 0x385d, 1, 1, "").is_none());
        assert!(lookup(0x3837, 0x3033, 1, 0, "MCHOSE K87S 2.4G").is_none());
        assert!(lookup(0x2dc8, 0x202e, 0xffa0, 1, "controller").is_none());
        assert!(lookup(0x2dc8, 0x202e, 0xffa0, 1, "8BitDo Retro 87 Adapter X").is_some());
        assert!(lookup(0x045e, 0x0b13, 1, 5, "").is_none());
    }
}
