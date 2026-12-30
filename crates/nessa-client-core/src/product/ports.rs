//! Injected socket/independent stop/wake effects for the product owner.
use crate::local_product::HostedAddress;
use crate::retained::{dial_with_relay, relay_leg, RelayRoute};
use crate::tunnel::{self, OriginLookup};
use nessa_auth_pairing::application::pairing::ClientPendingStore;
use nessa_protocol::relay::{RelayAddress, DIRECT_HEAD_START};
use nessa_protocol::tunnel::{TunnelAddress, TunnelSecret};
use std::io::{Error, ErrorKind, Read, Result as IoResult, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

/// Path selected by the physical dial and the alternative it can check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProductPath {
    /// No alternative is known.
    Single,
    /// A local socket won against a configured remote alternative.
    DirectWithFallback,
    /// A remote leg won and the original direct address is known.
    Remote(SocketAddr),
}

/// The sole worker's physical byte stream.
pub trait ProductStream: Read + Write + Send {
    /// Selected path, used only for liveness and return to direct.
    fn path(&self) -> ProductPath {
        ProductPath::Single
    }
    /// Bound the next read wait.
    fn read_timeout(&self, timeout: Duration) -> IoResult<()>;
    /// Bound the next write wait.
    fn write_timeout(&self, timeout: Duration) -> IoResult<()>;
    /// Close the owned socket after physical settlement.
    fn shutdown(&self) -> IoResult<()>;
}
/// A separate handle that interrupts a blocked worker without its I/O lock.
pub trait ProductInterrupt: Send + Sync {
    /// Request physical shutdown; repeated calls are allowed.
    fn interrupt(&self);
}
/// The independently stoppable socket returned before TLS starts.
pub struct ConnectedProduct {
    /// Worker-owned bytes.
    pub stream: Box<dyn ProductStream>,
    /// Caller-retained independent stop handle.
    pub interrupt: Arc<dyn ProductInterrupt>,
}
/// Injected bounded physical connect.
pub trait ProductConnector: Send + Sync {
    /// Connect the original numeric address within the handshake budget, or
    /// only the connector's relay when there is no address.
    fn connect(&self, address: Option<SocketAddr>, timeout: Duration)
        -> IoResult<ConnectedProduct>;
    /// Dial only the saved direct address for a bounded background TLS check.
    fn probe_direct(
        &self,
        _address: SocketAddr,
        _timeout: Duration,
    ) -> IoResult<Box<dyn ProductStream>> {
        Err(ErrorKind::Unsupported.into())
    }
    /// Open a hosted organization gateway's link within the handshake
    /// budget: its WebSocket, bridged to a loopback socket that carries the
    /// same frames a paired gateway's channel does.
    fn connect_hosted(
        &self,
        address: &HostedAddress,
        timeout: Duration,
    ) -> IoResult<ConnectedProduct> {
        let socket = crate::hosted_link::dial(address, timeout)?;
        let interrupt = Arc::new(Socket(socket.try_clone()?, ProductPath::Single));
        Ok(ConnectedProduct {
            stream: Box::new(Socket(socket, ProductPath::Single)),
            interrupt,
        })
    }
}
/// Versioned wake port. Waiting on a previously observed revision avoids a lost
/// notification between checking shared state and parking.
pub trait ProductWake: Send + Sync {
    /// Capture the current notification revision.
    fn revision(&self) -> u64;
    /// Wait only while this revision remains current, for at most `timeout`.
    fn wait(&self, revision: u64, timeout: Duration);
    /// Notify all request, event, opening and drain observers.
    fn wake(&self);
}
/// Condvar adapter for the injected wake port.
#[derive(Default)]
pub struct ThreadProductWake {
    revision: Mutex<u64>,
    changed: Condvar,
}
impl ProductWake for ThreadProductWake {
    fn revision(&self) -> u64 {
        *self
            .revision
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
    fn wait(&self, revision: u64, timeout: Duration) {
        let current = self
            .revision
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let _ = self
            .changed
            .wait_timeout_while(current, timeout, |value| *value == revision);
    }
    fn wake(&self) {
        let mut revision = self
            .revision
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *revision = revision.wrapping_add(1);
        self.changed.notify_all();
    }
}
/// Real TCP composition adapter; the stop handle owns a cloned descriptor.
#[derive(Default)]
pub struct LocalProductConnector {
    cloud_signed_in: bool,
    tunnel: Option<TunnelAddress>,
    /// The device's saved tunnel secret, read on each connect.
    secrets: Option<Arc<dyn ClientPendingStore>>,
    /// The relay to reach the paired gateway through when direct fails.
    relay: Arc<Mutex<Option<RelayAddress>>>,
}
impl LocalProductConnector {
    /// A connector that falls back on `tunnel`, the gateway's public address
    /// as it last named it, and `relay`, when the direct dial does not
    /// connect. `secrets` supplies the device's paired credential and tunnel
    /// secret. `relay` is shared so the phone can override the relay after open.
    pub fn reaching(
        tunnel: Option<TunnelAddress>,
        secrets: Option<Arc<dyn ClientPendingStore>>,
        relay: Arc<Mutex<Option<RelayAddress>>>,
    ) -> Self {
        Self {
            cloud_signed_in: false,
            tunnel,
            secrets,
            relay,
        }
    }

    /// The slot [`Self::reaching`] stored the relay in.
    pub fn relay(&self) -> Arc<Mutex<Option<RelayAddress>>> {
        self.relay.clone()
    }

    fn secret(&self) -> Option<TunnelSecret> {
        let bytes = self.secrets.as_ref()?.load_tunnel_secret().ok()??;
        Some(TunnelSecret::new(bytes))
    }

    /// Prefer the configured relay for a phone signed in to Nessa Cloud.
    pub fn with_cloud_sign_in(mut self, signed_in: bool) -> Self {
        self.cloud_signed_in = signed_in;
        self
    }

    fn relay_route(&self) -> Option<RelayRoute> {
        let address = self
            .relay
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()?;
        let loaded = self.secrets.as_ref()?.load_credential();
        match &loaded {
            Ok(found) => crate::diag(&format!("credential present={}", found.is_some())),
            Err(error) => crate::diag(&format!("credential error {error:?}")),
        }
        let credential = loaded.ok()??;
        let key = nessa_auth_pairing::adapters::pairing::relay_key(credential.gateway_pin())?;
        Some(RelayRoute { address, key })
    }
}

struct RemoteDial {
    route: RelayRoute,
    saved: Option<TunnelAddress>,
    secret: Option<TunnelSecret>,
    cloud_signed_in: bool,
}

impl RemoteDial {
    fn dial(self, timeout: Duration, active: Weak<()>) -> IoResult<TcpStream> {
        let deadline = nessa_timer::clock::os::now()
            .checked_add(timeout)
            .ok_or_else(|| Error::from(ErrorKind::InvalidInput))?;
        let stopped = || active.strong_count() == 0;
        let remaining = || {
            if stopped() {
                return Err(Error::from(ErrorKind::ConnectionAborted));
            }
            deadline
                .checked_duration_since(nessa_timer::clock::os::now())
                .filter(|left| !left.is_zero())
                .ok_or_else(|| Error::from(ErrorKind::TimedOut))
        };
        let Some(secret) = self.secret else {
            return relay_leg(&self.route, remaining()?);
        };
        let relay_error = if self.cloud_signed_in {
            let route = self.route.clone();
            match bounded(remaining()? / 2, &stopped, move |left| {
                relay_leg(&route, left)
            }) {
                Ok(socket) => return Ok(socket),
                Err(error) => Some(error),
            }
        } else {
            None
        };
        if let Some(saved) = &self.saved {
            if let Ok(socket) = tunnel::dial(saved, &secret, remaining()? / 2) {
                return Ok(socket);
            }
        }
        let route = self.route.clone();
        let origin = bounded(remaining()? / 2, &stopped, move |left| {
            tunnel::published_address(&route.address, &route.key, &secret, left)
        });
        match origin {
            Ok(OriginLookup::Signed(origin)) if self.saved.as_ref() != Some(&origin) => {
                let left = remaining()?;
                if relay_error.is_some() {
                    return tunnel::dial(&origin, &secret, left);
                }
                if let Ok(socket) = tunnel::dial(&origin, &secret, left / 2) {
                    return Ok(socket);
                }
            }
            Err(error) if error.kind() == ErrorKind::InvalidData => return Err(error),
            Ok(
                OriginLookup::Signed(_)
                | OriginLookup::NoTunnel
                | OriginLookup::Unlisted
                | OriginLookup::Offline,
            )
            | Err(_) => {}
        }
        match relay_error {
            Some(error) => Err(error),
            None => relay_leg(&self.route, remaining()?),
        }
    }
}

fn bounded<T: Send + 'static>(
    timeout: Duration,
    stopped: &dyn Fn() -> bool,
    operation: impl FnOnce(Duration) -> IoResult<T> + Send + 'static,
) -> IoResult<T> {
    dial_with_relay(
        None::<fn(Duration) -> IoResult<T>>,
        operation,
        timeout,
        Duration::ZERO,
        stopped,
    )
}

struct Socket(TcpStream, ProductPath);
impl Read for Socket {
    fn read(&mut self, bytes: &mut [u8]) -> IoResult<usize> {
        self.0.read(bytes)
    }
}
impl Write for Socket {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        self.0.write(bytes)
    }
    fn flush(&mut self) -> IoResult<()> {
        self.0.flush()
    }
}
impl ProductStream for Socket {
    fn path(&self) -> ProductPath {
        self.1
    }
    fn read_timeout(&self, timeout: Duration) -> IoResult<()> {
        self.0.set_read_timeout(Some(timeout))
    }
    fn write_timeout(&self, timeout: Duration) -> IoResult<()> {
        self.0.set_write_timeout(Some(timeout))
    }
    fn shutdown(&self) -> IoResult<()> {
        self.0.shutdown(Shutdown::Both)
    }
}
impl ProductInterrupt for Socket {
    fn interrupt(&self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}
impl ProductConnector for LocalProductConnector {
    fn probe_direct(
        &self,
        address: SocketAddr,
        timeout: Duration,
    ) -> IoResult<Box<dyn ProductStream>> {
        Ok(Box::new(Socket(
            TcpStream::connect_timeout(&address, timeout)?,
            ProductPath::Single,
        )))
    }

    fn connect(
        &self,
        address: Option<SocketAddr>,
        timeout: Duration,
    ) -> IoResult<ConnectedProduct> {
        crate::diag(&format!("connect direct={address:?} within {timeout:?}"));
        let secret = self.secret();
        let relay = self.relay_route();
        crate::diag(&format!(
            "relay route={} secret={}",
            relay.is_some(),
            secret.is_some()
        ));
        let has_fallback = relay.is_some() || (self.tunnel.is_some() && secret.is_some());
        let (socket, candidate) = match relay {
            Some(route) => {
                let remote = RemoteDial {
                    route,
                    saved: self.tunnel.clone(),
                    secret,
                    cloud_signed_in: self.cloud_signed_in,
                };
                let active = Arc::new(());
                let attempt = Arc::downgrade(&active);
                dial_with_relay(
                    address.map(|address| {
                        move |left| TcpStream::connect_timeout(&address, left).map(|s| (s, None))
                    }),
                    move |left| remote.dial(left, attempt).map(|s| (s, address)),
                    timeout,
                    DIRECT_HEAD_START,
                    &|| false,
                )?
            }
            None => match (address, self.tunnel.as_ref().zip(secret.as_ref())) {
                (Some(address), saved) => {
                    crate::retained::dial_native_route(address, saved, timeout)?
                }
                (None, Some((origin, secret))) => (tunnel::dial(origin, secret, timeout)?, None),
                (None, None) => return Err(Error::from(ErrorKind::AddrNotAvailable)),
            },
        };
        let path = match candidate {
            Some(address) => ProductPath::Remote(address),
            None if address.is_some() && has_fallback => ProductPath::DirectWithFallback,
            None => ProductPath::Single,
        };
        let interrupt = Arc::new(Socket(socket.try_clone()?, ProductPath::Single));
        Ok(ConnectedProduct {
            stream: Box::new(Socket(socket, path)),
            interrupt,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/product/remote_dial.rs"]
mod remote_dial;
