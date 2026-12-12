use super::*;
fn compx_request(command: u8, payload: &[u8]) -> [u8; 17] {
    let mut frame = [0u8; 17];
    frame[0] = 8;
    frame[1] = command;
    frame[5] = payload.len() as u8;
    frame[6..6 + payload.len()].copy_from_slice(payload);
    frame[16] = 0x55u8.wrapping_sub(frame[..16].iter().copied().fold(0u8, u8::wrapping_add));
    frame
}

fn compx_data(frame: &[u8], command: u8) -> Option<&[u8]> {
    if frame.len() != 17
        || frame[..3] != [8, command, 0]
        || frame[5] > 10
        || frame.iter().copied().fold(0u8, u8::wrapping_add) != 0x55
    {
        return None;
    }
    Some(&frame[6..6 + usize::from(frame[5])])
}

fn ask(d: &HidDevice, cmd: u8, data: &[u8]) -> Result<[u8; 17]> {
    let request = compx_request(cmd, data);
    send(d, &request)?;
    receive(d, 600, |frame| {
        if frame == request || frame.len() != 17 || frame[..2] != [8, cmd] {
            return None;
        }
        Some(if compx_data(frame, cmd).is_none() {
            Err(Error::Invalid)
        } else {
            Ok(frame.try_into().unwrap())
        })
    })?
}

fn battery(frame: &[u8]) -> Result<Reading> {
    let Some(&[pct, flag, ..]) = compx_data(frame, 4) else {
        return Err(Error::Invalid);
    };
    if flag > 1 {
        return Err(Error::Invalid);
    }
    percent(pct, flag == 1)
}

pub(super) fn query(d: &HidDevice, p: &Profile, name: &mut String) -> Result<Reading> {
    // F527 works with just link + battery, even when the identity command goes unanswered.
    if p.protocol == Protocol::Zaopin && p.pid != 0xf527 {
        use std::io::Read;
        let mut challenge = [0; 8];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut challenge[..4]))
            .map_err(|e| Error::Io(e.to_string()))?;
        let reply = ask(d, 1, &challenge)?;
        let Some(&[_, _, _, _, brand, model, _, ..]) = compx_data(&reply, 1) else {
            return Err(Error::Invalid);
        };
        let model = p.name_for("", Some([brand, model]));
        if model == p.fallback && p.name != p.fallback {
            return Err(Error::Identity);
        }
        *name = model.into();
        std::thread::sleep(Duration::from_millis(10));
    }
    let linked = match ask(d, 3, &[]) {
        Ok(status) => match compx_data(&status, 3) {
            Some([0, ..]) => return Err(Error::Disconnected),
            Some([_, ..]) => true,
            _ => return Err(Error::Invalid),
        },
        // Some wired devices only implement the battery query.
        Err(Error::Timeout) if p.protocol == Protocol::Compx => false,
        Err(e) => return Err(e),
    };
    std::thread::sleep(Duration::from_millis(10));
    let reading = battery(&ask(d, 4, &[]).map_err(|e| {
        if linked && e == Error::Timeout {
            Error::Sleeping
        } else {
            e
        }
    })?)?;
    if p.protocol == Protocol::Pulsar {
        if let Ok(frame) = ask(d, 0x10, &[]) {
            if let Some(&[brand, model, ..]) = compx_data(&frame, 0x10) {
                *name = p.name_for("", Some([brand, model])).into();
            }
        }
    }
    Ok(reading)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receiver_and_identity_must_agree() {
        let name = |pid, id| {
            PROFILES
                .iter()
                .find(|p| p.pid == pid)
                .unwrap()
                .name_for("", Some(id))
        };
        for model in [2, 11] {
            assert_eq!(name(0xf524, [7, model]), "ZAOPIN Z2");
            assert_eq!(name(0xf527, [7, model]), "CompX mouse");
        }
        assert_eq!(name(0xf524, [7, 5]), "ZAOPIN Z2 Max");
        assert_eq!(name(0xf517, [8, 2]), "ZAOPIN Z2 Max");
        assert_eq!(name(0xf524, [8, 2]), "CompX mouse");
        assert_eq!(name(0x5406, [87, 26]), "Pulsar X2N CrazyLight Mini");
        assert_eq!(name(0x5406, [1, 26]), "Pulsar XS-1 mouse");
    }
    #[test]
    fn captured_zaopin_mini_frame_and_corruption() {
        let reply = [
            8, 4, 0, 0, 0, 2, 0x5f, 0, 0x0f, 0xf0, 0, 0, 0, 0, 0, 0, 0xe9,
        ];
        assert_eq!(battery(&reply), percent(95, false));
        for i in 0..reply.len() {
            let mut corrupted = reply;
            corrupted[i] ^= 1;
            assert!(battery(&corrupted).is_err());
        }
        assert!(battery(&reply[..8]).is_err());
        assert!(battery(&compx_request(3, &[1, 0])).is_err());
        assert!(battery(&compx_request(4, &[101, 0])).is_err());
    }
}
