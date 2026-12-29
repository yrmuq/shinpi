use super::Reading;
use socket2::Socket;
use std::{
    collections::HashMap,
    io::{Read, Write},
    os::fd::OwnedFd,
    time::Duration,
};
use tokio::{
    io::{unix::AsyncFd, Interest},
    sync::mpsc,
    time::timeout,
};
use zbus::{
    message::Header, Connection, ObjectPath, OwnedObjectPath, OwnedVariant, Proxy, Variant,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Family {
    Galaxy,
    Nothing,
}
const SERVICES: &[(&str, Family)] = include!(concat!(env!("OUT_DIR"), "/services.rs"));
const PATH: &str = "/io/github/yrmuq/shinpi/Battery";
type Levels = [Option<Reading>; 3];

fn crc(bytes: &[u8], family: Family) -> u16 {
    let mut value = if family == Family::Galaxy { 0 } else { 0xffff };
    for &byte in bytes {
        match family {
            Family::Galaxy => {
                value ^= u16::from(byte) << 8;
                for _ in 0..8 {
                    value = (value << 1) ^ if value & 0x8000 != 0 { 0x1021 } else { 0 }
                }
            }
            Family::Nothing => {
                value ^= u16::from(byte);
                for _ in 0..8 {
                    value = (value >> 1) ^ if value & 1 != 0 { 0xa001 } else { 0 }
                }
            }
        }
    }
    value
}

fn decode(family: Family, data: &[u8]) -> Option<Levels> {
    let mut result = Levels::default();
    match family {
        Family::Galaxy => {
            let header = u16::from_le_bytes([*data.get(1)?, *data.get(2)?]);
            let (size, end) = match data[0] {
                0xfd if header & 0x2000 == 0 => (usize::from(header & 1023), 0xdd),
                0xfe => (data[2] as usize, 0xee),
                _ => return None,
            };
            if size < 3 || *data.get(3 + size)? != end {
                return None;
            }
            let body = &data[3..size + 1];
            if crc(body, family).to_le_bytes() != data[size + 1..size + 3] {
                return None;
            }
            let left = match body[0] {
                0x60 => 2,
                0x61 => 3,
                _ => return None,
            };
            if body.len() <= left + 1 {
                return None;
            }
            for (part, index) in [left, left + 1, left + 5].into_iter().enumerate() {
                if part == 2 && data[0] == 0xfe {
                    continue;
                }
                if let Some(&v @ 1..=100) = body.get(index) {
                    result[part] = super::percent(v, false).ok()
                }
            }
        }
        Family::Nothing => {
            if !data.starts_with(&[0x55, 0x60, 1])
                || !matches!(data.get(3..5)?, [7, 0xc0] | [1, 0xe0])
            {
                return None;
            }
            let len = 8 + usize::from(*data.get(5)?);
            if data.get(len..len + 2)? != crc(&data[..len], family).to_le_bytes() {
                return None;
            }
            let (&count, pairs) = data[8..len].split_first()?;
            if pairs.len() != 2 * usize::from(count) {
                return None;
            }
            for pair in pairs.as_chunks::<2>().0 {
                if let 2..=4 = pair[0] {
                    result[usize::from(pair[0] - 2)] = super::packed(pair[1]).ok()
                }
            }
        }
    }
    result.iter().any(Option::is_some).then_some(result)
}

async fn exchange(family: Family, fd: OwnedFd) -> std::io::Result<Levels> {
    let socket = Socket::from(fd);
    socket.set_nonblocking(true)?;
    // SAFETY: Socket owns the descriptor and keeps it unchanged until AsyncFd drops it.
    let socket = unsafe { AsyncFd::register(socket) }?;
    if family == Family::Nothing {
        let mut query = [0x55, 0x60, 1, 7, 0xc0, 0, 0, 1, 0, 0];
        let check = crc(&query[..8], family);
        query[8..].copy_from_slice(&check.to_le_bytes());
        let mut remaining = &query[..];
        while !remaining.is_empty() {
            let n = socket
                .async_io(Interest::WRITABLE, |mut s| s.write(remaining))
                .await?;
            if n == 0 {
                return Err(std::io::ErrorKind::WriteZero.into());
            }
            remaining = &remaining[n..];
        }
    }
    let mut bytes = [0; 4096];
    let mut used = 0;
    while used < bytes.len() {
        let n = socket
            .async_io(Interest::READABLE, |mut s| s.read(&mut bytes[used..]))
            .await?;
        if n == 0 {
            break;
        }
        used += n;
        for start in 0..used {
            if let Some(levels) = decode(family, &bytes[start..used]) {
                return Ok(levels);
            }
        }
    }
    Err(std::io::ErrorKind::InvalidData.into())
}

struct Profile {
    owner: String,
    device: OwnedObjectPath,
    sender: mpsc::Sender<OwnedFd>,
}

#[zbus::interface(name = "org.bluez.Profile1")]
impl Profile {
    fn new_connection(
        &self,
        #[zbus(header)] header: Header<'_>,
        device: OwnedObjectPath,
        fd: zbus::OwnedFd,
        _props: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<()> {
        if header.sender().map(|s| s.as_str()) != Some(self.owner.as_str()) || device != self.device
        {
            return Err(zbus::fdo::Error::AccessDenied(
                "Unexpected Bluetooth connection".into(),
            ));
        }
        self.sender
            .try_send(fd.into())
            .map_err(|_| zbus::fdo::Error::Failed("Profile busy".into()))
    }
    fn request_disconnection(&self, _device: OwnedObjectPath) {}
    fn release(&self) {}
}

enum Failure {
    Setup(zbus::Error),
    Register(zbus::Error),
    Connect(zbus::Error),
    Closed,
    Telemetry(std::io::Error),
    Timeout,
    Remove(zbus::Error),
}

impl From<zbus::Error> for Failure {
    fn from(e: zbus::Error) -> Self {
        Self::Setup(e)
    }
}

impl Failure {
    fn message(self) -> String {
        match self {
            Self::Setup(e) => {
                format!("[SHINPI-RFCOMM-SETUP] Cannot prepare Bluetooth profile: {e}")
            }
            Self::Register(e) => {
                format!("[SHINPI-RFCOMM-REGISTER] Cannot register Bluetooth profile: {e}")
            }
            Self::Connect(e) => {
                format!("[SHINPI-RFCOMM-CONNECT] Cannot connect Bluetooth profile: {e}")
            }
            Self::Closed => "[SHINPI-RFCOMM-CLOSED] Profile closed".into(),
            Self::Telemetry(e) => {
                format!("[SHINPI-RFCOMM-DATA] Cannot read Bluetooth battery data: {e}")
            }
            Self::Timeout => "[SHINPI-RFCOMM-TIMEOUT] Bluetooth battery timeout".into(),
            Self::Remove(e) => {
                format!("[SHINPI-RFCOMM-REMOVE] Cannot remove Bluetooth profile: {e}")
            }
        }
    }
}

async fn read(
    connection: &Connection,
    device: &OwnedObjectPath,
    uuid: &str,
    family: Family,
) -> Result<Levels, Failure> {
    let manager = Proxy::new(
        connection,
        "org.bluez",
        "/org/bluez",
        "org.bluez.ProfileManager1",
    )
    .await?;
    let remote = Proxy::new(
        connection,
        "org.bluez",
        device.as_str(),
        "org.bluez.Device1",
    )
    .await?;
    let bus = Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await?;
    let owner: String = bus.call("GetNameOwner", &("org.bluez",)).await?;
    let options = HashMap::from([
        ("Role", Variant::from("client")),
        ("AutoConnect", Variant::from(false)),
    ]);
    let path = ObjectPath::try_from(PATH)?;
    let (sender, mut receiver) = mpsc::channel(1);
    let server = connection.object_server();
    server
        .at(
            PATH,
            Profile {
                owner,
                device: device.clone(),
                sender,
            },
        )
        .await?;
    let result = async {
        manager
            .call::<_, _, ()>("RegisterProfile", &(&path, uuid, options))
            .await
            .map_err(Failure::Register)?;
        let read = async {
            remote
                .call::<_, _, ()>("ConnectProfile", &(uuid,))
                .await
                .map_err(Failure::Connect)?;
            let fd = receiver.recv().await.ok_or(Failure::Closed)?;
            exchange(family, fd).await.map_err(Failure::Telemetry)
        };
        let result = timeout(Duration::from_secs(3), read).await;
        let _ = manager
            .call::<_, _, ()>("UnregisterProfile", &(&path,))
            .await;
        result.map_err(|_| Failure::Timeout)?
    }
    .await;
    server
        .remove::<Profile, _>(PATH)
        .await
        .map_err(Failure::Remove)?;
    result
}

pub async fn poll(
    connection: &Connection,
    device: &OwnedObjectPath,
    services: &[String],
) -> Option<Result<Levels, String>> {
    let &(uuid, family) = SERVICES
        .iter()
        .find(|(uuid, _)| services.iter().any(|id| id.eq_ignore_ascii_case(uuid)))?;
    Some(
        read(connection, device, uuid, family)
            .await
            .map_err(Failure::message),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_failures_have_distinct_documented_codes() {
        let err = || zbus::Error::Failure("test".into());
        let mut codes = std::collections::HashSet::new();
        for failure in [
            Failure::Setup(err()),
            Failure::Register(err()),
            Failure::Connect(err()),
            Failure::Closed,
            Failure::Telemetry(std::io::ErrorKind::InvalidData.into()),
            Failure::Timeout,
            Failure::Remove(err()),
        ] {
            let message = failure.message();
            let code = message.split_once(']').unwrap().0.trim_start_matches('[');
            assert!(codes.insert(code.to_owned()));
            assert!(include_str!("../../docs/errors.md").contains(&format!("`{code}`")));
        }
    }
    #[test]
    fn buds_plus_capture_and_crc() {
        let mut data = [
            253, 27, 16, 97, 13, 0, 87, 84, 1, 0, 17, 101, 0, 0, 0, 3, 0, 34, 1, 4, 1, 4, 1, 0, 0,
            0, 3, 0, 30, 85, 221,
        ];
        let levels = decode(Family::Galaxy, &data).unwrap();
        assert_eq!(
            levels.map(|v| v.and_then(|r| r.percent)),
            [Some(87), Some(84), None]
        );
        data[6] = 15;
        assert!(decode(Family::Galaxy, &data).is_none());
    }
    #[test]
    fn nothing_channel_reads_fragmented_packets() {
        use std::os::unix::net::UnixStream;
        let (a, mut b) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            let mut query = [0; 10];
            b.read_exact(&mut query).unwrap();
            assert_eq!(&query[..5], &[85, 96, 1, 7, 192]);
            let mut data = vec![85, 96, 1, 7, 192, 7, 0, 1, 3, 2, 85, 3, 208, 4, 60];
            data.extend(crc(&data, Family::Nothing).to_le_bytes());
            b.write_all(&data[..9]).unwrap();
            b.write_all(&data[9..]).unwrap();
        });
        let result = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(exchange(Family::Nothing, a.into()))
            .unwrap();
        assert!(result[1].as_ref().unwrap().charging);
        assert_eq!(
            result.map(|v| v.and_then(|r| r.percent)),
            [Some(85), Some(80), Some(60)]
        );
        server.join().unwrap();
    }
}
