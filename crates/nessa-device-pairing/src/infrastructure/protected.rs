use super::tls_stream::TlsStream;
use futures_util::{Sink, Stream};
use nessa_auth_pairing::{
    adapters::pairing::NativeTransport, application::pairing::DeviceConnectionProof,
};
use nessa_auth_ports::application::ports::AccessError;
use nessa_protocol::pairing::socket::DeadlineStream;
use nessa_protocol::pairing::{
    encode_frame, FrameReader, MAX_PROTECTED_REQUEST_BYTES, MAX_PROTECTED_RESPONSE_BYTES,
};
use std::{
    future::Future,
    io::{Error, ErrorKind, Result as IoResult},
    pin::Pin,
    task::{Context, Poll},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};

pub trait ProtectedSessions: Send + Sync {
    fn admits(&self, proof: &DeviceConnectionProof) -> Result<bool, AccessError>;
    fn admits_guest(&self) -> Result<bool, AccessError> {
        Ok(false)
    }
    fn serve(&self, connection: ProtectedConnection) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

pub struct ProtectedConnection<S: AsyncRead + AsyncWrite + Unpin = TcpStream> {
    stream: TlsStream<S>,
    frames: FrameReader,
    outgoing: usize,
}
impl ProtectedConnection {
    pub(super) fn open(transport: NativeTransport<DeadlineStream>) -> IoResult<Self> {
        TlsStream::open(transport).map(Self::framing)
    }
    pub fn dialed(transport: NativeTransport<DeadlineStream>) -> IoResult<Self> {
        TlsStream::open(transport).map(|stream| Self {
            stream,
            frames: FrameReader::new(MAX_PROTECTED_RESPONSE_BYTES),
            outgoing: MAX_PROTECTED_REQUEST_BYTES,
        })
    }
}
impl<S: AsyncRead + AsyncWrite + Unpin> ProtectedConnection<S> {
    fn framing(stream: TlsStream<S>) -> Self {
        Self {
            stream,
            frames: FrameReader::new(MAX_PROTECTED_REQUEST_BYTES),
            outgoing: MAX_PROTECTED_RESPONSE_BYTES,
        }
    }
    #[cfg(test)]
    pub(super) fn over(transport: NativeTransport<DeadlineStream>, socket: S) -> Self {
        Self::framing(TlsStream::over(transport, socket))
    }
    pub fn device_proof(&self) -> &DeviceConnectionProof {
        self.stream.device_proof()
    }
    fn poll_frame(&mut self, context: &mut Context<'_>) -> Poll<Option<IoResult<Vec<u8>>>> {
        loop {
            let buffer = match self.frames.unfilled() {
                Ok(buffer) => buffer,
                Err(_) => return Poll::Ready(Some(Err(too_large()))),
            };
            let mut buffer = ReadBuf::new(buffer);
            match Pin::new(&mut self.stream).poll_read(context, &mut buffer) {
                Poll::Ready(Ok(())) => match buffer.filled().len() {
                    0 => return Poll::Ready(None),
                    count => match self.frames.filled(count) {
                        Ok(Some(body)) => return Poll::Ready(Some(Ok(body))),
                        Ok(None) => {}
                        Err(_) => return Poll::Ready(Some(Err(too_large()))),
                    },
                },
                Poll::Ready(Err(error)) => return Poll::Ready(Some(Err(error))),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}
impl<S: AsyncRead + AsyncWrite + Unpin> Stream for ProtectedConnection<S> {
    type Item = IoResult<Vec<u8>>;
    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.get_mut().poll_frame(context)
    }
}
impl<S: AsyncRead + AsyncWrite + Unpin> Sink<Vec<u8>> for ProtectedConnection<S> {
    type Error = Error;
    fn poll_ready(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<IoResult<()>> {
        self.get_mut().stream.poll_send(context)
    }
    fn start_send(self: Pin<&mut Self>, body: Vec<u8>) -> IoResult<()> {
        let connection = self.get_mut();
        let frame = encode_frame(connection.outgoing, &body).map_err(|_| too_large())?;
        connection.stream.send(&frame)
    }
    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<IoResult<()>> {
        Pin::new(&mut self.get_mut().stream).poll_flush(context)
    }
    fn poll_close(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<IoResult<()>> {
        Pin::new(&mut self.get_mut().stream).poll_shutdown(context)
    }
}

fn too_large() -> Error {
    Error::new(ErrorKind::InvalidData, "native frame exceeds its bound")
}

#[cfg(test)]
#[path = "../../tests/protected_waker.rs"]
mod tests;
