use super::*;

fn haste_level(r: &[u8]) -> Option<Result<Reading>> {
    match r {
        [0x51, 2, level, state, _, _, _, _, ..] if *level <= 100 => Some(match state {
            0 | 1 => percent(*level, *state == 1),
            2 => Ok(full()),
            _ => Err(Error::Invalid),
        }),
        [0x51, 2, ..] => Some(Err(Error::Invalid)),
        [0xff, ..] => Some(Err(Error::Sleeping)),
        _ => None,
    }
}

pub(super) fn haste(d: &HidDevice, pid: u16) -> Result<Reading> {
    let mut packet = [0; 64];
    if pid != 0x0d97 {
        packet[..2].copy_from_slice(&[0x52, 1]);
        send(d, &packet)?;
        match receive(d, 300, |r| {
            if let [0x53, 1, linked, ..] = r {
                Some(*linked)
            } else {
                None
            }
        }) {
            Ok(0) => return Err(Error::Disconnected),
            Ok(_) | Err(Error::Timeout) => (),
            Err(e) => return Err(e),
        }
    }
    packet[..2].copy_from_slice(&[0x50, 2]);
    for _ in 0..4 {
        send(d, &packet)?;
        match receive(d, 500, haste_level)? {
            Err(Error::Sleeping) => std::thread::sleep(Duration::from_millis(30)),
            result => return result,
        }
    }
    Err(Error::Sleeping)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_link_and_wake_reports() {
        assert_eq!(haste_level(&[0x53, 1, 1]), None);
        assert_eq!(haste_level(&[0xff, 0]), Some(Err(Error::Sleeping)));
        assert_eq!(
            haste_level(&[0x51, 2, 76, 1, 0, 0, 0, 0]),
            Some(percent(76, true))
        );
        assert_eq!(
            haste_level(&[0x51, 2, 100, 2, 0, 0, 0, 0]),
            Some(Ok(full()))
        );
    }
}
