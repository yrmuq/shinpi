use super::*;

fn glw(frame: &[u8]) -> Option<Result<Reading>> {
    if !frame.starts_with(&[0xaa, 5]) {
        return None;
    }
    if frame.len() != 64
        || frame[4..7] != [56, 0, 0]
        || frame[4..].iter().copied().fold(0u8, u8::wrapping_add) != frame[3]
    {
        return Some(Err(Error::Invalid));
    }
    Some(packed(frame[40]))
}

fn retro(cmd: u8, frame: &[u8]) -> Option<Result<u8>> {
    match frame {
        [2, 4, 0xc0, ..] => Some(Err(Error::Disconnected)),
        [2, 4, 3, c, ..] if *c == cmd => frame.get(10).copied().map(Ok),
        _ => None,
    }
}

pub(super) fn query(d: &HidDevice, p: &Profile) -> Result<Reading> {
    if p.protocol == Protocol::Glw {
        let mut request = [0; 65];
        request[..6].copy_from_slice(&[0, 0x55, 5, 0, 56, 56]);
        send(d, &request)?;
        return receive(d, 500, glw)?;
    }
    let ask = |cmd| {
        let mut request = [0; 64];
        request[..3].copy_from_slice(&[0x81, 4, cmd]);
        send(d, &request)?;
        receive(d, 300, |f| retro(cmd, f))?
    };
    let cable = p.pid == 0x2028;
    if !cable && ask(0x0b)? != 1 {
        return Err(Error::Disconnected);
    }
    let pct = ask(0x0a)?;
    percent(pct, cable && pct < 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_valid_keyboard_responses_are_used() {
        let mut frame = [0; 64];
        frame[..5].copy_from_slice(&[0xaa, 5, 0, 141, 56]);
        frame[40] = 85;
        assert_eq!(glw(&frame), Some(percent(85, false)));
        frame[40] = 5;
        assert_eq!(glw(&frame), Some(Err(Error::Invalid)));
        assert_eq!(
            retro(10, &[2, 4, 3, 10, 6, 0, 0, 0, 0, 0, 80, 0x6b]),
            Some(Ok(80))
        );
        assert_eq!(retro(10, &[2, 4, 0xc0]), Some(Err(Error::Disconnected)));
        assert_eq!(retro(10, &[2, 4, 3, 9, 16]), None);
    }
}
