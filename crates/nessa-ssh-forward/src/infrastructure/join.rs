//! A loopback TCP listener held by its owner, joining every connection it
//! accepts to a unix socket (the local end of an ssh forward). The port stays
//! bound for as long as the owner holds it, whatever ssh does meanwhile, so no
//! other program can take it.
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
    open: Arc<Mutex<Vec<TcpStream>>>,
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

fn join(client: TcpStream, target: &std::path::Path) -> io::Result<()> {
    let upstream = UnixStream::connect(target)?;
    let (client_read, upstream_read) = (client.try_clone()?, upstream.try_clone()?);
    std::thread::spawn(move || copy(client_read, upstream));
    std::thread::spawn(move || copy(upstream_read, client));
    Ok(())
}

impl JoinedListener {
    /// Bind `127.0.0.1:<preferred>` when it is free, else any free port, and
    /// join each accepted connection to `target`.
    pub fn bind(preferred: Option<u16>, target: PathBuf) -> io::Result<Self> {
        let listener = preferred
            .and_then(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok())
            .map_or_else(|| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)), Ok)?;
        let address = listener.local_addr()?;
        let closing = Arc::new(AtomicBool::new(false));
        let open = Arc::new(Mutex::new(Vec::new()));
        let accept = {
            let (closing, open) = (closing.clone(), open.clone());
            std::thread::spawn(move || {
                for client in listener.incoming() {
                    if closing.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(client) = client else { continue };
                    if let (Ok(kept), Ok(mut open)) = (client.try_clone(), open.lock()) {
                        open.retain(|stream: &TcpStream| stream.peer_addr().is_ok());
                        open.push(kept);
                    }
                    if join(client.try_clone().unwrap_or(client), &target).is_err() {
                        continue;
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

    /// Unbind the port and end every connection joined through it.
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
            for stream in open.iter() {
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
