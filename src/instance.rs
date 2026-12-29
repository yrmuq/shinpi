use crate::{config, i18n::Catalog, Message};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        linux::net::SocketAddrExt,
        unix::{
            fs::MetadataExt,
            net::{SocketAddr, UnixListener, UnixStream},
        },
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::mpsc::UnboundedSender,
    time::timeout,
};

pub fn acquire(mode: &str, catalog: &Catalog) -> Result<Option<(File, UnixListener)>, String> {
    let lock_error =
        |e| catalog.failure("SHINPI-INSTANCE", "Could not lock the application: {}", e);
    let dir = config::config_dir();
    std::fs::create_dir_all(&dir).map_err(lock_error)?;
    let file = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("shinpi.lock"))
        .map_err(lock_error)?;
    let info = file.metadata().map_err(lock_error)?;
    // The lock inode ties activation to this profile, even for long XDG paths.
    let address = SocketAddr::from_abstract_name(format!(
        "{}.{}.{}",
        crate::channel::ID,
        info.dev(),
        info.ino()
    ))
    .map_err(lock_error)?;
    // SAFETY: the file stays open for the entire instance lifetime.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::WouldBlock {
            return Err(lock_error(e));
        }
        if matches!(mode, "--window" | "--settings") {
            request(&address, mode == "--settings").map_err(|e| {
                catalog.failure(
                    "SHINPI-ACTIVATE",
                    "Could not reach the running application: {}",
                    e,
                )
            })?;
        }
        return Ok(None);
    }
    let listener = UnixListener::bind_addr(&address)
        .and_then(|listener| {
            listener.set_nonblocking(true)?;
            Ok(listener)
        })
        .map_err(|e| catalog.failure("SHINPI-LISTEN", "Could not receive panel requests: {}", e))?;
    Ok(Some((file, listener)))
}

fn request(address: &SocketAddr, settings: bool) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match UnixStream::connect_addr(address) {
            Ok(mut connection) => {
                connection.set_read_timeout(Some(Duration::from_secs(3)))?;
                connection.write_all(&[u8::from(settings)])?;
                let mut ack = [0];
                connection.read_exact(&mut ack)?;
                return if ack == [1] {
                    Ok(())
                } else {
                    Err(io::ErrorKind::InvalidData.into())
                };
            }
            Err(e)
                if e.kind() == io::ErrorKind::ConnectionRefused
                    && start.elapsed() < Duration::from_secs(1) =>
            {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(e),
        }
    }
}

pub async fn listen(listener: UnixListener, sender: UnboundedSender<Message>) {
    let Ok(listener) = tokio::net::UnixListener::from_std(listener) else {
        return;
    };
    // SAFETY: geteuid has no preconditions.
    let uid = unsafe { libc::geteuid() };
    while let Ok((mut stream, _)) = listener.accept().await {
        if stream.peer_cred().is_ok_and(|peer| peer.uid() == uid) {
            let message = match timeout(Duration::from_secs(1), stream.read_u8()).await {
                Ok(Ok(0)) => Message::ShowPanel,
                Ok(Ok(1)) => Message::Settings,
                _ => continue,
            };
            if sender.send(message).is_err() {
                break;
            }
            let _ = timeout(Duration::from_secs(1), stream.write_u8(1)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_window_requests_show_without_toggling() {
        let address =
            SocketAddr::from_abstract_name(format!("shinpi-test-{}", std::process::id())).unwrap();
        let listener = UnixListener::bind_addr(&address).unwrap();
        listener.set_nonblocking(true).unwrap();
        let (sender, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.spawn(listen(listener, sender));
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| request(&address, false).unwrap());
            }
        });
        for _ in 0..2 {
            assert!(matches!(rx.try_recv(), Ok(Message::ShowPanel)));
        }
        request(&address, true).unwrap();
        assert!(matches!(rx.try_recv(), Ok(Message::Settings)));

        // The listener may accept before the client gets scheduled to write.
        let mut delayed = UnixStream::connect_addr(&address).unwrap();
        delayed
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        std::thread::sleep(Duration::from_millis(25));
        delayed.write_all(&[0]).unwrap();
        let mut ack = [0];
        delayed.read_exact(&mut ack).unwrap();
        assert_eq!(ack, [1]);
        assert!(matches!(rx.try_recv(), Ok(Message::ShowPanel)));
    }
}
