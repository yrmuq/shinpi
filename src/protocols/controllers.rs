use super::*;

fn xbox(p: &[u8]) -> Option<Reading> {
    let &[4, value] = p else { return None };
    if !matches!(value >> 2, 1 | 2) {
        return None;
    }
    let level = ["Критический", "Низкий", "Средний", "Высокий"][usize::from(value & 3)];
    Some(Reading {
        level: Some(level.into()),
        approximate: true,
        ..Reading::default()
    })
}

fn decode(protocol: Protocol, bt: bool, pid: u16, r: &[u8]) -> Option<Result<Reading>> {
    match protocol {
        Protocol::Xbox => xbox(r).map(Ok),
        Protocol::EightBitDo => {
            if bt && r.len() == 2 {
                return xbox(r).map(Ok);
            }
            if !matches!(r.first(), Some(1 | 4)) || (pid == 0x6012 && r.len() < 34) {
                return None;
            }
            Some(packed(*r.get(14)?))
        }
        Protocol::DualSense | Protocol::Ds4 => {
            // Never enable enhanced Bluetooth reports; changing input modes disrupts games.
            let index = match (protocol, bt, *r.first()?) {
                (Protocol::Ds4, false, 1) => 30,
                (Protocol::Ds4, true, 0x11) => 32,
                (Protocol::DualSense, false, 1) => 53,
                (Protocol::DualSense, true, 0x31) => 54,
                _ => return None,
            };
            let b = *r.get(index)?;
            let n = b & 15;
            let (pct, charging) = if protocol == Protocol::Ds4 {
                let cable = b & 16 != 0;
                if !bt && !cable && pid != 0x0ba0 {
                    return None;
                }
                if pid == 0x0ba0 && b == 0 {
                    return Some(Err(Error::Disconnected));
                }
                if cable && n == 11 {
                    return Some(Ok(full()));
                }
                (n * 10 + if cable { 0 } else { 5 }, cable)
            } else {
                match b >> 4 {
                    2 => return Some(Ok(full())),
                    state @ 0..=1 => (n * 10 + 5, state == 1),
                    _ => return Some(Err(Error::Invalid)),
                }
            };
            if n > 10 {
                return Some(Err(Error::Invalid));
            }
            Some(percent(pct.min(100), charging).map(|mut r| {
                r.approximate = true;
                r
            }))
        }
        _ => None,
    }
}

fn vendor_report(cmd: u8, data: &[u8]) -> Option<u8> {
    if data.starts_with(&[2, 4]) && data.get(4..6) == Some(&[cmd, 1]) {
        data.get(18).copied()
    } else {
        None
    }
}

fn ultimate(d: &HidDevice) -> Result<Reading> {
    let ask = |cmd| {
        let mut bytes = [0; 64];
        bytes[..4].copy_from_slice(&[0x81, 4, cmd, 1]);
        if cmd == 0x21 {
            bytes[6] = 6
        }
        send(d, &bytes)?;
        receive(d, 300, |r| vendor_report(cmd, r))
    };
    if ask(0x20)? == 0 {
        return Err(Error::Disconnected);
    }
    let value = ask(0x21)?;
    if value & 127 == 0 {
        return Err(Error::Invalid);
    }
    packed(value)
}

pub(super) fn query(d: &HidDevice, p: &Profile) -> Result<Reading> {
    if p.protocol == Protocol::EightBitDo {
        if p.pid == 0x310b {
            return ultimate(d);
        }
        if matches!(
            p.pid,
            0x6003 | 0x6006 | 0x6009 | 0x6001 | 0x6101 | 0x6000 | 0x6100
        ) {
            let mut feature = [0; 64];
            feature[0] = 6;
            let _ = d.get_feature_report(&mut feature);
        }
    }
    receive(d, 800, |r| decode(p.protocol, p.bt, p.pid, r))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controller_modes_and_battery_states() {
        let mut data = [0; 64];
        data[..6].copy_from_slice(&[2, 4, 4, 0, 33, 1]);
        data[18] = 70;
        assert_eq!(vendor_report(33, &data), Some(70));
        assert_eq!(vendor_report(32, &data), None);
        data.fill(0);
        data[0] = 1;
        data[14] = 0x80 | 72;
        assert_eq!(
            decode(Protocol::EightBitDo, true, 0x6003, &data),
            Some(percent(72, true))
        );
        assert!(decode(Protocol::EightBitDo, true, 0x6012, &data[..15]).is_none());
        assert_eq!(
            decode(Protocol::EightBitDo, true, 0x6003, &[4, 6])
                .unwrap()
                .unwrap()
                .percentage(),
            Some(50)
        );
        assert!(xbox(&[4, 0xff]).is_none());
        assert!(decode(Protocol::DualSense, true, 0x0ce6, &data).is_none());
        data[0] = 0x31;
        data[54] = 0x20;
        assert_eq!(
            decode(Protocol::DualSense, true, 0x0ce6, &data),
            Some(Ok(full()))
        );
        data[54] = 0xa1;
        assert_eq!(
            decode(Protocol::DualSense, true, 0x0ce6, &data),
            Some(Err(Error::Invalid))
        );
        data[0] = 0x11;
        data[32] = 5;
        let battery = decode(Protocol::Ds4, true, 0x05c4, &data).unwrap().unwrap();
        assert_eq!(battery.percent, Some(55));
        assert!(battery.approximate);
    }
}
