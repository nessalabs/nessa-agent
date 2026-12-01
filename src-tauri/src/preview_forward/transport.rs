//! A bound port owns the listener and can be connected to one gateway. Tests
//! can substitute both steps without opening a socket on the developer's machine.
use super::{channel, serve};
use futures_util::future::BoxFuture;
use std::{io, net::Ipv4Addr};
use tauri::Url;
use tokio::net::TcpListener;

pub(crate) trait PreviewTransport: Send + Sync {
    fn bind(&self, port: u16) -> BoxFuture<'_, io::Result<Box<dyn BoundPreview>>>;
}

pub(crate) trait BoundPreview: Send {
    fn port(&self) -> u16;
    fn connect(
        self: Box<Self>,
        endpoint: Url,
        ticket: String,
    ) -> BoxFuture<'static, Result<BoxFuture<'static, ()>, String>>;
}

pub(crate) struct GatewayPreviewTransport;

impl PreviewTransport for GatewayPreviewTransport {
    fn bind(&self, port: u16) -> BoxFuture<'_, io::Result<Box<dyn BoundPreview>>> {
        Box::pin(async move {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
            let port = listener.local_addr()?.port();
            Ok(Box::new(LoopbackPreview { listener, port }) as Box<dyn BoundPreview>)
        })
    }
}

struct LoopbackPreview {
    listener: TcpListener,
    port: u16,
}

impl BoundPreview for LoopbackPreview {
    fn port(&self) -> u16 {
        self.port
    }

    fn connect(
        self: Box<Self>,
        endpoint: Url,
        ticket: String,
    ) -> BoxFuture<'static, Result<BoxFuture<'static, ()>, String>> {
        Box::pin(async move {
            let control = channel(&endpoint, &ticket, "control").await?;
            let running: BoxFuture<'static, ()> =
                Box::pin(serve(self.listener, control, endpoint, ticket, self.port));
            Ok(running)
        })
    }
}
