use nessa_timer::clock::os as clock;
use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub const CONNECTION_WAIT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Down,
    Up { local: PathBuf, generation: u64 },
    Closed,
}

struct Open {
    stream: TcpStream,
    generation: u64,
}

struct Shared {
    target: Mutex<Target>,
    changed: Condvar,
    open: Mutex<HashMap<u64, Open>>,
}

impl Shared {
    fn wait_up(&self, within: Duration) -> Option<(PathBuf, u64)> {
        let deadline = clock::now() + within;
        let mut target = self.target.lock().ok()?;
        loop {
            match &*target {
                Target::Up { local, generation } => return Some((local.clone(), *generation)),
                Target::Closed => return None,
                Target::Down => {}
            }
            let now = clock::now();
            if now >= deadline {
                return None;
            }
            target = self.changed.wait_timeout(target, deadline - now).ok()?.0;
        }
    }

    fn forget(&self, id: u64) {
        if let Ok(mut open) = self.open.lock() {
            open.remove(&id);
        }
    }

    fn close_where(&self, ends: impl Fn(u64) -> bool) {
        if let Ok(mut open) = self.open.lock() {
            open.retain(|_, each| {
                if ends(each.generation) {
                    let _ = each.stream.shutdown(Shutdown::Both);
                    false
                } else {
                    true
                }
            });
        }
    }
}

fn copy(mut from: impl io::Read, mut to: impl io::Write, shut: impl FnOnce()) {
    let _ = io::copy(&mut from, &mut to);
    shut();
}

fn join(shared: &Arc<Shared>, id: u64, client: TcpStream, within: Duration) {
    let Some((local, generation)) = shared.wait_up(within) else {
        let _ = client.shutdown(Shutdown::Both);
        return;
    };
    let Ok(upstream) = UnixStream::connect(&local) else {
        let _ = client.shutdown(Shutdown::Both);
        return;
    };
    let (Ok(kept), Ok(client_read), Ok(upstream_read)) =
        (client.try_clone(), client.try_clone(), upstream.try_clone())
    else {
        return;
    };
    {
        let Ok(mut open) = shared.open.lock() else {
            return;
        };
        let current = shared
            .target
            .lock()
            .map(|target| target.clone())
            .unwrap_or(Target::Closed);
        let still = matches!(current, Target::Up { generation: g, .. } if g == generation);
        if !still {
            let _ = client.shutdown(Shutdown::Both);
            return;
        }
        open.insert(
            id,
            Open {
                stream: kept,
                generation,
            },
        );
    }
    let outward = {
        let upstream = upstream.try_clone();
        std::thread::spawn(move || {
            if let Ok(upstream) = upstream {
                let writer = upstream.try_clone();
                copy(client_read, upstream, move || {
                    if let Ok(writer) = writer {
                        let _ = writer.shutdown(Shutdown::Write);
                    }
                });
            }
        })
    };
    let back = client.try_clone();
    copy(upstream_read, client, move || {
        if let Ok(back) = back {
            let _ = back.shutdown(Shutdown::Write);
        }
    });
    let _ = outward.join();
    shared.forget(id);
}

pub struct HeldListener {
    address: SocketAddr,
    shared: Arc<Shared>,
    accept: Option<JoinHandle<()>>,
}

impl HeldListener {
    pub fn bind(preferred: Option<u16>) -> io::Result<Self> {
        Self::bind_waiting(preferred, CONNECTION_WAIT)
    }

    fn bind_waiting(preferred: Option<u16>, within: Duration) -> io::Result<Self> {
        let listener = preferred
            .filter(|port| *port != 0)
            .and_then(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok())
            .map_or_else(|| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)), Ok)?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            target: Mutex::new(Target::Down),
            changed: Condvar::new(),
            open: Mutex::new(HashMap::new()),
        });
        let accept = {
            let shared = shared.clone();
            std::thread::spawn(move || {
                for (id, client) in (0u64..).zip(listener.incoming()) {
                    if matches!(shared.target.lock().as_deref(), Ok(Target::Closed) | Err(_)) {
                        break;
                    }
                    let Ok(client) = client else { continue };
                    let shared = shared.clone();
                    std::thread::spawn(move || join(&shared, id, client, within));
                }
            })
        };
        Ok(Self {
            address,
            shared,
            accept: Some(accept),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn up(&self, local: PathBuf, generation: u64) {
        if let Ok(mut target) = self.shared.target.lock() {
            if *target == Target::Closed {
                return;
            }
            *target = Target::Up { local, generation };
        }
        self.shared.changed.notify_all();
        self.shared.close_where(|g| g != generation);
    }

    pub fn down(&self) {
        if let Ok(mut target) = self.shared.target.lock() {
            if *target == Target::Closed {
                return;
            }
            *target = Target::Down;
        }
        self.shared.changed.notify_all();
        self.shared.close_where(|_| true);
    }

    pub fn close(mut self) {
        self.close_now();
    }

    fn close_now(&mut self) {
        if let Ok(mut target) = self.shared.target.lock() {
            if *target == Target::Closed {
                return;
            }
            *target = Target::Closed;
        }
        self.shared.changed.notify_all();
        let _ = TcpStream::connect(self.address);
        if let Some(accept) = self.accept.take() {
            let _ = accept.join();
        }
        self.shared.close_where(|_| true);
    }

    #[cfg(test)]
    fn open_count(&self) -> usize {
        self.shared.open.lock().map(|open| open.len()).unwrap_or(0)
    }
}

impl Drop for HeldListener {
    fn drop(&mut self) {
        self.close_now();
    }
}

pub struct JoinedListener {
    held: HeldListener,
}

impl JoinedListener {
    pub fn bind(preferred: Option<u16>, target: PathBuf) -> io::Result<Self> {
        let held = HeldListener::bind(preferred)?;
        held.up(target, 0);
        Ok(Self { held })
    }

    pub fn address(&self) -> SocketAddr {
        self.held.address()
    }

    pub fn close(self) {
        self.held.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;

    fn echo_once(target: &std::path::Path) {
        let upstream = UnixListener::bind(target).unwrap();
        std::thread::spawn(move || {
            for stream in upstream.incoming() {
                let Ok(mut stream) = stream else { return };
                std::thread::spawn(move || {
                    let mut asked = [0u8; 4];
                    if stream.read_exact(&mut asked).is_ok() {
                        let _ = stream.write_all(b"pong");
                    }
                    let mut rest = Vec::new();
                    let _ = stream.read_to_end(&mut rest);
                });
            }
        });
    }

    fn ping(address: SocketAddr) -> io::Result<[u8; 4]> {
        let mut client = TcpStream::connect(address)?;
        client.set_read_timeout(Some(Duration::from_secs(5)))?;
        client.write_all(b"ping")?;
        let mut answer = [0u8; 4];
        client.read_exact(&mut answer)?;
        Ok(answer)
    }

    #[test]
    fn bytes_cross_both_ways_and_close_ends_the_connection() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("g.sock");
        echo_once(&target);
        let listener = JoinedListener::bind(None, target).unwrap();
        assert!(listener.address().ip().is_loopback());
        assert_eq!(&ping(listener.address()).unwrap(), b"pong");
        let address = listener.address();
        listener.close();
        assert!(TcpStream::connect(address).is_err());
    }

    #[test]
    fn a_connection_waits_for_the_master_and_the_port_stays_held_while_down() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("g.sock");
        echo_once(&target);
        let held = HeldListener::bind(None).unwrap();
        let address = held.address();
        let waiting = std::thread::spawn(move || ping(address));
        clock::sleep(Duration::from_millis(200));
        held.up(target.clone(), 1);
        assert_eq!(&waiting.join().unwrap().unwrap(), b"pong");
        held.down();
        assert!(
            TcpListener::bind(address).is_err(),
            "the port must stay held while no master is up"
        );
        held.up(target, 2);
        assert_eq!(&ping(address).unwrap(), b"pong");
    }

    #[test]
    fn a_connection_with_no_master_closes_after_its_wait() {
        let held = HeldListener::bind_waiting(None, Duration::from_millis(150)).unwrap();
        let mut client = TcpStream::connect(held.address()).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut rest = Vec::new();
        assert_eq!(client.read_to_end(&mut rest).unwrap(), 0);
    }

    #[test]
    fn a_new_generation_closes_the_old_ones_connections() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("g.sock");
        echo_once(&target);
        let held = HeldListener::bind(None).unwrap();
        held.up(target.clone(), 1);
        let mut client = TcpStream::connect(held.address()).unwrap();
        client.write_all(b"ping").unwrap();
        let mut answer = [0u8; 4];
        client.read_exact(&mut answer).unwrap();
        held.up(target, 2);
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut rest = Vec::new();
        assert_eq!(client.read_to_end(&mut rest).unwrap_or(0), 0);
        for _ in 0..200 {
            if held.open_count() == 0 {
                break;
            }
            clock::sleep(Duration::from_millis(5));
        }
        assert_eq!(held.open_count(), 0);
    }

    #[test]
    fn a_free_preferred_port_is_kept_and_a_taken_one_is_not() {
        let first = HeldListener::bind(None).unwrap();
        let port = first.address().port();
        let second = HeldListener::bind(Some(port)).unwrap();
        assert_ne!(second.address().port(), port);
        first.close();
        let third = HeldListener::bind(Some(port)).unwrap();
        assert_eq!(third.address().port(), port);
    }
}
