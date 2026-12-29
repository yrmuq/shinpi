use super::*;

struct Link<'a> {
    device: &'a HidDevice,
    slot: u8,
}

fn reply(slot: u8, feature: u8, cmd: u8, r: &[u8]) -> Option<Result<Vec<u8>>> {
    if r.len() < 7 || !matches!(r[0], 0x10 | 0x11) || r[1] != slot {
        return None;
    }
    if r[2..4] == [feature, cmd] {
        return Some(Ok(r[4..].to_vec()));
    }
    if matches!(r[2], 0x8f | 0xff) && r[3..5] == [feature, cmd] {
        return Some(Err(match (r[2], r[5]) {
            (0x8f, 8 | 9) => Error::Disconnected,
            _ => Error::Unsupported,
        }));
    }
    None
}

impl Link<'_> {
    fn call(&self, feature: u8, cmd: u8, args: [u8; 3]) -> Result<Vec<u8>> {
        let mut request = [0x10, self.slot, feature, cmd, 0, 0, 0];
        request[4..].copy_from_slice(&args);
        send(self.device, &request)?;
        receive(self.device, 500, |r| reply(self.slot, feature, cmd, r))?
    }
    fn feature(&self, id: u16) -> Result<u8> {
        let [a, b] = id.to_be_bytes();
        match self.call(0, 0x0d, [a, b, 0])?[0] {
            0 => Err(Error::Unsupported),
            index => Ok(index),
        }
    }
    fn identify(&self, name: &mut String, kind: &mut Kind) -> Result<()> {
        let feature = self.feature(5)?;
        *kind = match self.call(feature, 0x2d, [0; 3])?[0] {
            0 | 2 => Kind::Keyboard,
            3..=5 => Kind::Mouse,
            8 => Kind::Headset,
            11 | 12 => Kind::Gamepad,
            _ => Kind::Other,
        };
        let len = self.call(feature, 0x0d, [0; 3])?[0] as usize;
        if !(1..=64).contains(&len) {
            return Err(Error::Invalid);
        }
        let mut bytes = Vec::new();
        while bytes.len() < len {
            let part = self.call(feature, 0x1d, [bytes.len() as u8, 0, 0])?;
            bytes.extend_from_slice(&part);
        }
        let text = std::str::from_utf8(&bytes[..len]).map_err(|_| Error::Invalid)?;
        if !text.trim().is_empty() && !text.chars().any(char::is_control) {
            *name = text.into()
        }
        Ok(())
    }
    fn legacy(&self) -> Result<Reading> {
        match self.call(0x81, 0x0d, [0; 3]) {
            Ok(r) if (1..=100).contains(&r[0]) => {
                return percent(r[0], (0x21..=0x26).contains(&r[2]))
            }
            Ok(_) | Err(Error::Unsupported) => (),
            Err(e) => return Err(e),
        }
        let r = self.call(0x81, 7, [0; 3])?;
        let level = match r[0] {
            1..=2 => "Критический",
            3..=4 => "Низкий",
            5..=6 => "Высокий",
            7 => "Полный",
            _ => return Err(Error::Invalid),
        };
        Ok(Reading {
            level: Some(level.into()),
            charging: (0x21..=0x26).contains(&r[1]),
            approximate: true,
            ..Reading::default()
        })
    }
}

fn battery(id: u16, precise: bool, data: &[u8]) -> Result<Reading> {
    let &[soc, bits, state, ..] = data else {
        return Err(Error::Invalid);
    };
    if state == 3 {
        return Ok(full());
    }
    if state > 4 {
        return Err(Error::Invalid);
    }
    let charging = matches!(state, 1 | 2) || (state == 4 && id == 0x1000);
    if id == 0x1004 && !precise {
        let level = match bits {
            1 => "Критический",
            2 => "Низкий",
            4 => "Высокий",
            8 => "Полный",
            _ => return Err(Error::Invalid),
        };
        return Ok(Reading {
            level: Some(level.into()),
            charging,
            approximate: true,
            ..Reading::default()
        });
    }
    percent(soc, charging)
}

pub(super) fn query(
    d: &HidDevice,
    slot: u8,
    multi: bool,
    name: &mut String,
    kind: &mut Kind,
) -> Result<Reading> {
    let link = Link { device: d, slot };
    if multi {
        match link.call(0, 0x1d, [0, 0, 0x5a]) {
            Ok(p) if p[0] >= 2 && p[2] == 0x5a => (),
            Ok(_) => return Err(Error::Invalid),
            Err(Error::Unsupported) => return link.legacy(),
            Err(e) => return Err(e),
        }
    }
    for id in if multi {
        [0x1004, 0x1000]
    } else {
        [0x1000, 0x1004]
    } {
        let f = match link.feature(id) {
            Ok(f) => f,
            Err(Error::Unsupported) => continue,
            Err(e) => return Err(e),
        };
        let precise = if id == 0x1004 {
            match link.call(f, 0x0d, [0; 3]) {
                Ok(caps) => Some(caps[1] & 2 != 0),
                Err(Error::Unsupported) => None,
                Err(e) => return Err(e),
            }
        } else {
            Some(true)
        };
        let cmd = if id == 0x1004 { 0x1d } else { 0x0d };
        let status = link.call(f, cmd, [0; 3])?;
        let reading = battery(id, precise.unwrap_or(status[0] != 0), &status)?;
        if multi {
            let _ = link.identify(name, kind);
        }
        return Ok(reading);
    }
    Err(Error::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replies_are_bound_to_device_and_request() {
        let r = [0x10, 1, 5, 0x0d, 90, 0, 0];
        assert_eq!(reply(1, 5, 0x0d, &r), Some(Ok(vec![90, 0, 0])));
        assert!(reply(2, 5, 0x0d, &r).is_none());
        assert!(reply(1, 5, 0x0b, &r).is_none());
        assert_eq!(
            reply(1, 0, 0x1d, &[0x10, 1, 0x8f, 0, 0x1d, 8, 0]),
            Some(Err(Error::Disconnected))
        );
    }
    #[test]
    fn unified_and_legacy_features() {
        assert_eq!(battery(0x1004, true, &[0, 0, 0]), percent(0, false));
        assert_eq!(battery(0x1004, true, &[0, 1, 1]), percent(0, true));
        assert_eq!(battery(0x1004, false, &[0, 0, 0]), Err(Error::Invalid));
        assert_eq!(
            battery(0x1004, false, &[0, 2, 0]).unwrap().percentage(),
            Some(25)
        );
        assert_eq!(battery(0x1004, true, &[75, 0, 1]), percent(75, true));
        assert_eq!(battery(0x1000, true, &[0, 0, 3]), Ok(full()));
        assert_eq!(battery(0x1000, true, &[255, 0, 0]), Err(Error::Invalid));
    }
}
