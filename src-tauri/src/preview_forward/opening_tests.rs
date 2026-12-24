//! Exercise host publication across bind fallback, upstream refusal and a
//! desktop reload while the network handshake is still outstanding.
use super::{start, transport::BoundPreview, Forwards, PreviewTransport};
use futures_util::future::BoxFuture;
use std::{io, sync::Mutex};
use tauri::Url;
use tokio::sync::oneshot;

struct Transport {
    attempts: Mutex<Vec<u16>>,
    handshake: Mutex<Option<oneshot::Receiver<Result<(), String>>>>,
}

struct Bound(oneshot::Receiver<Result<(), String>>);

impl PreviewTransport for Transport {
    fn bind(&self, port: u16) -> BoxFuture<'_, io::Result<Box<dyn BoundPreview>>> {
        Box::pin(async move {
            self.attempts.lock().unwrap().push(port);
            if port != 0 {
                return Err(io::ErrorKind::AddrInUse.into());
            }
            let response = self.handshake.lock().unwrap().take().unwrap();
            Ok(Box::new(Bound(response)) as Box<dyn BoundPreview>)
        })
    }
}

impl BoundPreview for Bound {
    fn port(&self) -> u16 {
        42100
    }
    fn connect(
        self: Box<Self>,
        _: Url,
        _: String,
    ) -> BoxFuture<'static, Result<BoxFuture<'static, ()>, String>> {
        Box::pin(async move {
            self.0.await.unwrap()?;
            let running: BoxFuture<'static, ()> = Box::pin(std::future::pending());
            Ok(running)
        })
    }
}

impl Transport {
    fn new() -> (Self, oneshot::Sender<Result<(), String>>) {
        let (tx, rx) = oneshot::channel();
        (
            Self {
                attempts: Mutex::default(),
                handshake: Mutex::new(Some(rx)),
            },
            tx,
        )
    }

    async fn open(&self, forwards: &Forwards) -> Result<u16, String> {
        start(
            forwards,
            self,
            "test".into(),
            Url::parse("wss://gateway.test/connection").unwrap(),
            "ticket".into(),
            3000,
            || {},
        )
        .await
    }
}

#[tokio::test]
async fn collision_uses_the_bound_ephemeral_port() {
    let forwards = Forwards::default();
    let (transport, ack) = Transport::new();
    ack.send(Ok(())).unwrap();
    assert_eq!(transport.open(&forwards).await.unwrap(), 42100);
    assert_eq!(*transport.attempts.lock().unwrap(), [3000, 0]);
    assert!(forwards.0.lock().unwrap().running.contains_key("test"));
}

#[tokio::test]
async fn connection_refusal_does_not_publish_a_listener() {
    let forwards = Forwards::default();
    let (transport, ack) = Transport::new();
    ack.send(Err("Gateway preview refused".into())).unwrap();
    assert_eq!(
        transport.open(&forwards).await.unwrap_err(),
        "Gateway preview refused"
    );
    assert!(forwards.0.lock().unwrap().running.is_empty());
}

#[tokio::test]
async fn reload_during_handshake_drops_the_old_listener() {
    let forwards = Forwards::default();
    let (transport, ack) = Transport::new();
    let mut opening = Box::pin(transport.open(&forwards));
    assert!(futures_util::poll!(&mut opening).is_pending());
    forwards.clear();
    ack.send(Ok(())).unwrap();
    assert_eq!(opening.await.unwrap_err(), "Desktop page reloaded");
    assert!(forwards.0.lock().unwrap().running.is_empty());
}
