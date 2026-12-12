use super::*;
use std::thread::sleep;

fn blk(r: &[u8], legacy: bool) -> Option<Result<Reading>> {
    match r {
        [0x55, 0x0a, ..] => Some(Err(Error::Disconnected)),
        [0x55, 0x65, _, 0x1a, ..] => Some(Err(Error::Sleeping)),
        [0x55, 0x65, v, 2, ..] => Some(percent(*v, false)),
        [0x55, 0x65, _, 4, ..] => Some(Ok(full())),
        // Wired first-generation receivers sometimes return a frozen charge percentage.
        [0x55, 0x65, _, 3, ..] if legacy => Some(Ok(Reading {
            charging: true,
            ..Reading::default()
        })),
        [0x55, 0x65, v, 3, ..] => Some(percent(*v, true)),
        [0x55, 0x65, v, 0, tail @ ..] if legacy && (*v != 1 || tail.iter().any(|b| *b != 0)) => {
            Some(Ok(Reading {
                charging: true,
                ..Reading::default()
            }))
        }
        _ => None,
    }
}

fn quantum3(r: &[u8]) -> Option<Result<Reading>> {
    if r.len() < 16 || r[..7] != [0x86, 0, 0xdd, 1, 0, 1, 0] || r[11..13] != [13, 0] {
        return None;
    }
    let length = u16::from_le_bytes([r[7], r[8]]) as usize;
    if r[10] & 0x80 != 0 || r[13..15] != [1, 0] || !(7..=r.len() - 9).contains(&length) {
        return Some(Err(Error::Invalid));
    }
    Some(packed(r[15]))
}

fn feature(d: &HidDevice, id: u8) -> Result<u8> {
    let mut r = [0; 64];
    r[0] = id;
    let n = d.get_feature_report(&mut r)?;
    if n < 2 || r[0] != id {
        return Err(Error::Invalid);
    }
    Ok(r[1])
}

fn avnera(r: &[u8]) -> Option<Result<Reading>> {
    if r.len() != 64 || r[..9] != [255, 15, 5, 254, 18, 4, 31, 8, 5] {
        return None;
    }
    if r[12..14] == [0, 0] {
        return Some(Err(Error::Disconnected));
    }
    Some(match r[11] {
        9 => Ok(Reading {
            charging: true,
            ..Reading::default()
        }),
        6 => Ok(full()),
        _ => percent(r[14], false),
    })
}

fn arctis(one: bool, r: &[u8]) -> Option<Result<Reading>> {
    match (one, r) {
        (true, [6, 0x12, 1, _, ..]) | (false, [6, 0x18, 0, ..]) => Some(Err(Error::Disconnected)),
        (true, [6, 0x12, _, v, ..]) | (false, [6, 0x18, v, ..]) => Some(percent(*v, false)),
        _ => None,
    }
}

#[derive(Default)]
struct RaceStream {
    pending: Vec<u8>,
    acknowledged: bool,
}
impl RaceStream {
    fn push(&mut self, report: &[u8]) -> Result<Option<u8>> {
        let &[7, len, 0x80 | 0, ref payload @ ..] = report else {
            return Err(Error::Invalid);
        };
        self.pending
            .extend_from_slice(payload.get(..len as usize).ok_or(Error::Invalid)?);
        while self.pending.len() >= 4 {
            let frame = &self.pending;
            let size = usize::from(u16::from_le_bytes([frame[2], frame[3]])) + 4;
            if frame[0] != 5 || !(6..=256).contains(&size) {
                return Err(Error::Invalid);
            }
            if frame.len() < size {
                break;
            }
            match &frame[..size] {
                [5, 0x5b, 3, 0, 0xd6, 12, 0] => self.acknowledged = true,
                [5, 0x5d, 5, 0, 0xd6, 12, 0, 0, pct] if self.acknowledged => return Ok(Some(*pct)),
                _ => (),
            }
            self.pending.drain(..size);
        }
        Ok(None)
    }
}

fn race(d: &HidDevice, pid: u16, product: &str) -> Result<Reading> {
    let cable = matches!(pid, 0x4b1a | 0x4b1e);
    if !cable && pid != 0x20d9 && product.trim().to_ascii_lowercase().ends_with("dongle") {
        return Err(Error::Disconnected);
    }
    let mut r = [0; 62];
    if pid == 0x20d9 {
        for _ in 0..8 {
            r[0] = 7;
            let n = d.get_input_report(&mut r)?;
            if n < 3 || r[0] != 7 {
                return Err(Error::Invalid);
            }
            if r[1] == 0 {
                break;
            }
        }
    }
    let mut request = [0; 62];
    request[..10].copy_from_slice(&[6, 7, 0x80, 5, 0x5a, 3, 0, 0xd6, 12, 0]);
    send(d, &request)?;
    let mut stream = RaceStream::default();
    for _ in 0..10 {
        sleep(Duration::from_millis(60));
        r[0] = 7;
        let n = d.get_input_report(&mut r)?;
        if let Some(pct) = stream.push(&r[..n])? {
            return percent(pct, cable && pct < 100);
        }
    }
    Err(Error::Timeout)
}

pub(super) fn query(d: &HidDevice, p: &Profile, product: &str) -> Result<Reading> {
    let mut request = [0; 64];
    use Protocol::*;
    match p.protocol {
        Blk => {
            request[..3].copy_from_slice(&[0x55, 0x65, 1]);
            send(d, &request)?;
            receive(d, 800, |r| blk(r, p.pid == 0x385d))?
        }
        Race => race(d, p.pid, product),
        Quantum => {
            if feature(d, 0x68)? != 1 {
                return Err(Error::Disconnected);
            }
            percent(feature(d, 0x49)?, false)
        }
        Quantum3 => {
            request[..11].copy_from_slice(&[0x88, 0, 0xdd, 1, 0, 1, 0, 2, 0, 13, 0]);
            d.send_feature_report(&request)?;
            receive(d, 800, quantum3)?
        }
        Avnera => {
            request[..9].copy_from_slice(&[255, 10, 0, 253, 4, 18, 241, 2, 5]);
            d.send_feature_report(&request)?;
            for _ in 0..5 {
                sleep(Duration::from_millis(100));
                let mut r = [0; 64];
                r[0] = 255;
                let n = d.get_feature_report(&mut r)?;
                if let Some(result) = avnera(&r[..n]) {
                    return result;
                }
            }
            Err(Error::Timeout)
        }
        Arctis1 | Arctis7 => {
            let one = p.protocol == Arctis1;
            send(d, &[6, if one { 0x12 } else { 0x18 }])?;
            receive(d, 800, |r| arctis(one, r))?
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blk_distinguishes_power_states_and_skips_echo() {
        assert_eq!(blk(&[85, 101, 1, 0, 0], true), None);
        assert_eq!(blk(&[85, 101, 101, 2], true), Some(Err(Error::Invalid)));
        assert_eq!(blk(&[85, 101, 90, 2], true), Some(percent(90, false)));
        assert_eq!(blk(&[85, 101, 50, 3], true).unwrap().unwrap().percent, None);
        assert_eq!(blk(&[85, 101, 50, 3], false), Some(percent(50, true)));
        assert_eq!(blk(&[85, 101, 100, 4], true), Some(Ok(full())));
        assert_eq!(blk(&[85, 101, 0, 26], true), Some(Err(Error::Sleeping)));
        assert_eq!(blk(&[85, 10], true), Some(Err(Error::Disconnected)));
    }
    #[test]
    fn captured_maxwell_xbox_ignores_stale_data() {
        let mut stream = RaceStream::default();
        let data = [
            7, 16, 128, 5, 91, 3, 0, 214, 12, 0, 5, 93, 5, 0, 214, 12, 0, 0, 68, 5, 93, 5, 0, 214,
            12, 0, 0, 69,
        ];
        assert_eq!(stream.push(&data), Ok(Some(68)));
        let mut stream = RaceStream::default();
        assert_eq!(
            stream.push(&[7, 0, 0, 5, 93, 5, 0, 214, 12, 0, 0, 69]),
            Ok(None)
        );
        assert_eq!(stream.push(&[7, 7, 128, 5, 91, 3, 0, 214, 12, 0]), Ok(None));
        assert_eq!(stream.push(&[7, 3, 128, 5, 93, 5]), Ok(None));
        assert_eq!(
            stream.push(&[7, 6, 128, 0, 214, 12, 0, 0, 50]),
            Ok(Some(50))
        );
        assert!(stream.push(&[7, 10, 0, 5]).is_err());
    }
    #[test]
    fn validate_headers_before_reading_battery() {
        assert_eq!(
            quantum3(&[134, 0, 221, 1, 0, 1, 0, 7, 0, 0, 0, 13, 0, 1, 0, 196]),
            Some(percent(68, true))
        );
        assert_eq!(
            quantum3(&[134, 0, 221, 1, 0, 1, 0, 7, 0, 0, 128, 13, 0, 1, 0, 196]),
            Some(Err(Error::Invalid))
        );
        let mut r = [0; 64];
        r[..9].copy_from_slice(&[255, 15, 5, 254, 18, 4, 31, 8, 5]);
        assert_eq!(avnera(&r), Some(Err(Error::Disconnected)));
        r[12] = 14;
        r[14] = 77;
        assert_eq!(avnera(&r), Some(percent(77, false)));
        assert_eq!(
            arctis(true, &[6, 18, 1, 74]),
            Some(Err(Error::Disconnected))
        );
        assert_eq!(arctis(false, &[6, 24, 80]), Some(percent(80, false)));
    }
}
