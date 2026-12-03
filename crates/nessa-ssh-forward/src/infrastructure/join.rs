use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub struct JoinedListener {
    address: SocketAddr,
    closing: Arc<AtomicBool>,
    open: Arc<Mutex<HashMap<u64, TcpStream>>>,
    accept: Option<JoinHandle<()>>,
}

fn copy(mut from: impl io::Read, mut to: impl io::Write + ShutdownWrite) {
    let _ = io::copy(&mut from, &mut to);
    to.shutdown_write();
}

trait ShutdownWrite {
    fn shutdown_write(&self);
}

impl ShutdownWrite for TcpStream {
    fn shutdown_write(&self) {
        let _ = self.shutdown(Shutdown::Write);
    }
}

impl ShutdownWrite for UnixStream {
    fn shutdown_write(&self) {
        let _ = self.shutdown(Shutdown::Write);
    }
}

fn join(
    client: TcpStream,
    target: &std::path::Path,
    ended: impl FnOnce() + Send + 'static,
) -> io::Result<()> {
    let upstream = UnixStream::connect(target)?;
    let (client_read, upstream_read) = (client.try_clone()?, upstream.try_clone()?);
    std::thread::spawn(move || {
        let outward = std::thread::spawn(move || copy(client_read, upstream));
        copy(upstream_read, client);
        let _ = outward.join();
        ended();
    });
    Ok(())
}

fn forget(open: &Mutex<HashMap<u64, TcpStream>>, id: u64) {
    if let Ok(mut open) = open.lock() {
        open.remove(&id);
    }
}

impl JoinedListener {
    pub fn bind(preferred: Option<u16>, target: PathBuf) -> io::Result<Self> {
        let listener = preferred
            .and_then(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok())
            .map_or_else(|| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)), Ok)?;
        let address = listener.local_addr()?;
        let closing = Arc::new(AtomicBool::new(false));
        let open = Arc::new(Mutex::new(HashMap::new()));
        let accept = {
            let (closing, open) = (closing.clone(), open.clone());
            std::thread::spawn(move || {
                for (id, client) in (0u64..).zip(listener.incoming()) {
                    if closing.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(client) = client else { continue };
                    let Ok(kept) = client.try_clone() else {
                        continue;
                    };
                    if let Ok(mut open) = open.lock() {
                        open.insert(id, kept);
                    }
                    let ended = {
                        let open = open.clone();
                        move || forget(&open, id)
                    };
                    if join(client, &target, ended).is_err() {
                        forget(&open, id);
                    }
                }
            })
        };
        Ok(Self {
            address,
            closing,
            open,
            accept: Some(accept),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn close(mut self) {
        self.close_now();
    }

    fn close_now(&mut self) {
        if self.closing.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = TcpStream::connect(self.address);
        if let Some(accept) = self.accept.take() {
            let _ = accept.join();
        }
        if let Ok(open) = self.open.lock() {
            for stream in open.values() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
    }
}

impl Drop for JoinedListener {
    fn drop(&mut self) {
        self.close_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;

    #[test]
    fn bytes_cross_both_ways_and_close_ends_the_connection() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("g.sock");
        let upstream = UnixListener::bind(&target).unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = upstream.accept().unwrap();
            let mut asked = [0u8; 4];
            stream.read_exact(&mut asked).unwrap();
            stream.write_all(b"pong").unwrap();
        });
        let listener = JoinedListener::bind(None, target).unwrap();
        assert!(listener.address().ip().is_loopback());
        let mut client = TcpStream::connect(listener.address()).unwrap();
        client.write_all(b"ping").unwrap();
        let mut answer = [0u8; 4];
        client.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"pong");
        let address = listener.address();
        listener.close();
        assert!(TcpStream::connect(address).is_err());
    }

    #[test]
    fn finished_connections_are_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("g.sock");
        let upstream = UnixListener::bind(&target).unwrap();
        std::thread::spawn(move || {
            for stream in upstream.incoming() {
                drop(stream);
            }
        });
        let listener = JoinedListener::bind(None, target).unwrap();
        for _ in 0..20 {
            let mut client = TcpStream::connect(listener.address()).unwrap();
            let mut rest = Vec::new();
            let _ = client.read_to_end(&mut rest);
        }
        drop(TcpStream::connect(listener.address()).unwrap());
        let open = listener.open.clone();
        let mut kept = usize::MAX;
        for _ in 0..500 {
            kept = open.lock().unwrap().len();
            if kept == 0 {
                break;
            }
            std::thread::yield_now();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(kept, 0);
    }

    #[test]
    fn a_free_preferred_port_is_kept_and_a_taken_one_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let first = JoinedListener::bind(None, dir.path().join("a")).unwrap();
        let port = first.address().port();
        let second = JoinedListener::bind(Some(port), dir.path().join("b")).unwrap();
        assert_ne!(second.address().port(), port);
        first.close();
        let third = JoinedListener::bind(Some(port), dir.path().join("c")).unwrap();
        assert_eq!(third.address().port(), port);
    }
}
