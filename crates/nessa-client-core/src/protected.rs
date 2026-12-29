//! The shared protected frame owner. Retained operations keep terminal deadlines;
//! product polling preserves partial TLS/frame progress across idle ticks.
mod deadline_stream;
use crate::read_only_sync::application::GatewayError;
#[cfg(test)]
pub(crate) use deadline_stream::STOP_SLICE;
pub(crate) use deadline_stream::{io_cause, DeadlineStream};
use nessa_auth_pairing::adapters::pairing::NativeTransport;
use nessa_protocol::pairing::{encode_frame, FrameReader, MAX_PROTECTED_REQUEST_BYTES};
use std::io::{Error, ErrorKind, Read, Write};

pub(crate) const DIRECT_TLS_MS: u64 = 500;

/// Product frames over one of the two links a product session runs on.
pub(crate) struct Channel {
    pub(crate) transport: Link,
    pub(crate) frames: FrameReader,
}

/// What carries a channel's frames. Both ends in the same [`DeadlineStream`],
/// so a session's deadlines, stop and drain do not depend on the link.
pub(crate) enum Link {
    /// The native TLS to a paired gateway, its key pinned at pairing.
    Native(Box<NativeTransport<DeadlineStream>>),
    /// The loopback end of a hosted gateway's link (`hosted_link`), whose
    /// WebSocket runs over TLS checked against the platform's trust store.
    Hosted(DeadlineStream),
}
impl Link {
    pub(crate) fn stream_mut(&mut self) -> &mut DeadlineStream {
        match self {
            Self::Native(transport) => transport.stream_mut(),
            Self::Hosted(stream) => stream,
        }
    }
}
impl Read for Link {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Native(transport) => transport.read(bytes),
            Self::Hosted(stream) => stream.read(bytes),
        }
    }
}
impl Write for Link {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Native(transport) => transport.write(bytes),
            Self::Hosted(stream) => stream.write(bytes),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Native(transport) => transport.flush(),
            Self::Hosted(stream) => stream.flush(),
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FramePoll {
    Idle,
    Partial,
    Complete(String),
}

impl Channel {
    pub(crate) fn send(&mut self, text: &str) -> Result<(), GatewayError> {
        let frame = encode_frame(MAX_PROTECTED_REQUEST_BYTES, text.as_bytes())
            .map_err(|_| GatewayError::RequestTooLarge)?;
        let result = self
            .transport
            .write_all(&frame)
            .and_then(|()| self.transport.flush());
        result.map_err(|error| self.io_failure(&error))
    }
    pub(crate) fn receive(&mut self) -> Result<String, GatewayError> {
        loop {
            let buffer = self
                .frames
                .unfilled()
                .map_err(|_| GatewayError::ResponseTooLarge)?;
            let count = match self.transport.read(buffer) {
                Ok(0) => return Err(GatewayError::Closed(None)),
                Ok(count) => count,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(self.io_failure(&error)),
            };
            if let Some(body) = self
                .frames
                .filled(count)
                .map_err(|_| GatewayError::ResponseTooLarge)?
            {
                self.transport.stream_mut().complete_frame();
                return String::from_utf8(body).map_err(|_| GatewayError::Protocol);
            }
        }
    }
    /// One complete message, partial progress or an idle tick. FrameReader and rustls retain their
    /// partial progress; DeadlineStream owns the total partial-frame budget.
    pub(crate) fn poll(&mut self) -> Result<FramePoll, GatewayError> {
        self.transport.stream_mut().remaining()?;
        loop {
            let buffer = self
                .frames
                .unfilled()
                .map_err(|_| GatewayError::ResponseTooLarge)?;
            let count = match self.transport.read(buffer) {
                Ok(0) => return Err(GatewayError::Closed(None)),
                Ok(count) => count,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    self.transport.stream_mut().remaining()?;
                    return Ok(FramePoll::Idle);
                }
                Err(error) => return Err(self.io_failure(&error)),
            };
            self.transport.stream_mut().note_partial()?;
            self.transport.stream_mut().remaining()?;
            if let Some(body) = self
                .frames
                .filled(count)
                .map_err(|_| GatewayError::ResponseTooLarge)?
            {
                self.transport.stream_mut().complete_frame();
                return String::from_utf8(body)
                    .map(FramePoll::Complete)
                    .map_err(|_| GatewayError::Protocol);
            }
            return Ok(FramePoll::Partial);
        }
    }
    /// The cause the stream recorded comes first (a deadline, cancellation,
    /// or physical error it saw); otherwise the error TLS returned, such as
    /// an end without TLS close, by the same classification.
    fn io_failure(&mut self, error: &Error) -> GatewayError {
        self.transport
            .stream_mut()
            .take_failure()
            .unwrap_or_else(|| io_cause(error))
    }
}

#[cfg(test)]
#[path = "../tests/protected/mod.rs"]
mod tests;
