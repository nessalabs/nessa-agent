use nessa_auth_pairing::{
    adapters::pairing::NativeTransport, application::pairing::DeviceConnectionProof,
};
use nessa_protocol::pairing::socket::DeadlineStream;
use std::{
    io::{Error, ErrorKind, Read, Result as IoResult, Write},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    task::{Context, Poll, Waker},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};

const READS_PER_POLL: usize = 8;
const SOCKET_READ_BYTES: usize = 16 * 1024;

#[derive(Default)]
pub struct TlsCloser {
    closed: AtomicBool,
    reader: Mutex<Option<Waker>>,
    writer: Mutex<Option<Waker>>,
}

impl TlsCloser {
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        for slot in [&self.reader, &self.writer] {
            if let Some(waiting) = slot.lock().unwrap_or_else(PoisonError::into_inner).take() {
                waiting.wake();
            }
        }
    }

    fn register_reader(&self, reader: &Waker) -> bool {
        Self::register(&self.reader, &self.closed, reader)
    }

    fn register_writer(&self, writer: &Waker) -> bool {
        Self::register(&self.writer, &self.closed, writer)
    }

    fn register(slot: &Mutex<Option<Waker>>, closed: &AtomicBool, waker: &Waker) -> bool {
        let mut held = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if closed.load(Ordering::SeqCst) {
            return true;
        }
        match held.as_ref() {
            Some(waiting) if waiting.will_wake(waker) => {}
            _ => *held = Some(waker.clone()),
        }
        false
    }

    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
}

pub struct TlsStream<S: AsyncRead + AsyncWrite + Unpin = TcpStream> {
    transport: NativeTransport<DeadlineStream>,
    socket: S,
    closer: Arc<TlsCloser>,
}

impl TlsStream {
    pub fn open(mut transport: NativeTransport<DeadlineStream>) -> IoResult<Self> {
        let socket = transport
            .stream_mut()
            .take_socket()
            .ok_or_else(|| Error::from(ErrorKind::NotConnected))?;
        socket.set_nonblocking(true)?;
        let socket = TcpStream::from_std(socket)?;
        Ok(Self::over(transport, socket))
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> TlsStream<S> {
    pub(super) fn over(transport: NativeTransport<DeadlineStream>, socket: S) -> Self {
        Self {
            transport,
            socket,
            closer: Arc::default(),
        }
    }

    pub fn device_proof(&self) -> &DeviceConnectionProof {
        self.transport.device_proof()
    }

    pub fn closer(&self) -> Arc<TlsCloser> {
        self.closer.clone()
    }

    pub(super) fn send(&mut self, bytes: &[u8]) -> IoResult<()> {
        if self.closer.is_closed() {
            return Err(Error::from(ErrorKind::ConnectionAborted));
        }
        self.transport.write_all(bytes)?;
        self.transport.flush()
    }

    pub(super) fn poll_send(&mut self, context: &mut Context<'_>) -> Poll<IoResult<()>> {
        loop {
            let io = self
                .transport
                .stream_mut()
                .buffered()
                .expect("an environment connection buffers");
            if io.unsent().is_empty() {
                return Poll::Ready(Ok(()));
            }
            match Pin::new(&mut self.socket).poll_write(context, io.unsent()) {
                Poll::Ready(Ok(0)) => return Poll::Ready(Err(Error::from(ErrorKind::WriteZero))),
                Poll::Ready(Ok(count)) => io.sent(count),
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for TlsStream<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<IoResult<()>> {
        let this = self.get_mut();
        if this.closer.register_reader(context.waker())
            || this.transport.stream_mut().wake_reader(context.waker())
        {
            return Poll::Ready(Err(Error::from(ErrorKind::ConnectionAborted)));
        }
        for _ in 0..READS_PER_POLL {
            loop {
                match this.transport.read(buffer.initialize_unfilled()) {
                    Ok(count) => {
                        buffer.advance(count);
                        return Poll::Ready(Ok(()));
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(error) => return Poll::Ready(Err(error)),
                }
            }
            let mut bytes = [0; SOCKET_READ_BYTES];
            let mut received = ReadBuf::new(&mut bytes);
            match Pin::new(&mut this.socket).poll_read(context, &mut received) {
                Poll::Ready(Ok(())) => {
                    let io = this
                        .transport
                        .stream_mut()
                        .buffered()
                        .expect("an environment connection buffers");
                    match received.filled() {
                        [] => io.end(),
                        filled => io.receive(filled),
                    }
                }
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Pending => return Poll::Pending,
            }
        }
        context.waker().wake_by_ref();
        Poll::Pending
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for TlsStream<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<IoResult<usize>> {
        let this = self.get_mut();
        if this.closer.register_writer(context.waker()) {
            return Poll::Ready(Err(Error::from(ErrorKind::ConnectionAborted)));
        }
        match this.poll_send(context) {
            Poll::Ready(Ok(())) => {}
            Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
            Poll::Pending => return Poll::Pending,
        }
        this.send(bytes)?;
        match this.poll_send(context) {
            Poll::Ready(Err(error)) => Poll::Ready(Err(error)),
            _ => Poll::Ready(Ok(bytes.len())),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<IoResult<()>> {
        let this = self.get_mut();
        if this.closer.register_writer(context.waker()) {
            return Poll::Ready(Err(Error::from(ErrorKind::ConnectionAborted)));
        }
        match this.poll_send(context) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.socket).poll_flush(context),
            other => other,
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<IoResult<()>> {
        let this = self.get_mut();
        match this.poll_send(context) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.socket).poll_shutdown(context),
            other => other,
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> Drop for TlsStream<S> {
    fn drop(&mut self) {
        let mut context = Context::from_waker(futures_util::task::noop_waker_ref());
        let _ = self.poll_send(&mut context);
    }
}
