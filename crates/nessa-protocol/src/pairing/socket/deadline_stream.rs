use super::wake::{WakeEndpoint, WAKE_TICK};
use crate::clock::Clock;
use std::{
    io::{Error, ErrorKind, Read, Result as IoResult, Write},
    net::TcpStream,
    sync::{Arc, Mutex},
    task::Waker,
    time::Duration,
};

pub const TLS_DEADLINE: Duration = Duration::from_secs(10);
pub const ENROLLMENT_DEADLINE: Duration = Duration::from_secs(30);
const LIVE_RECORD_IO_WINDOW: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeadlineError {
    Io(ErrorKind),
    Phase,
}

pub struct NativeDeadline {
    clock: Arc<dyn Clock>,
    policy: DeadlinePolicy,
}
enum DeadlinePolicy {
    PhaseWindows(Mutex<u64>),
    Absolute(u64),
}
impl NativeDeadline {
    fn remaining(&self) -> IoResult<Duration> {
        let expires_ms = match &self.policy {
            DeadlinePolicy::PhaseWindows(value) => *value
                .lock()
                .map_err(|_| Error::other("native deadline owner unavailable"))?,
            DeadlinePolicy::Absolute(value) => *value,
        };
        expires_ms
            .checked_sub(self.clock.elapsed_ms())
            .filter(|milliseconds| *milliseconds > 0)
            .map(Duration::from_millis)
            .ok_or_else(|| Error::from(ErrorKind::TimedOut))
    }
}
pub struct LiveRecordDeadline {
    deadline: Arc<NativeDeadline>,
    wake: Arc<WakeEndpoint>,
}

impl LiveRecordDeadline {
    pub fn renew(&self) -> Result<(), DeadlineError> {
        if self.wake.woken() {
            return Err(DeadlineError::Io(ErrorKind::ConnectionAborted));
        }
        let DeadlinePolicy::PhaseWindows(expires) = &self.deadline.policy else {
            return Err(DeadlineError::Phase);
        };
        let mut expires = expires
            .lock()
            .map_err(|_| DeadlineError::Io(ErrorKind::Other))?;
        let now = self.deadline.clock.elapsed_ms();
        if now >= *expires {
            return Err(DeadlineError::Io(ErrorKind::TimedOut));
        }
        *expires = now
            .checked_add(LIVE_RECORD_IO_WINDOW.as_millis() as u64)
            .ok_or(DeadlineError::Io(ErrorKind::InvalidData))?;
        Ok(())
    }
}

pub trait NativeSocket: Read + Write {
    fn set_nonblocking(&self, nonblocking: bool) -> IoResult<()>;
    fn set_read_timeout(&self, timeout: Option<Duration>) -> IoResult<()>;
    fn set_write_timeout(&self, timeout: Option<Duration>) -> IoResult<()>;
}
impl NativeSocket for TcpStream {
    fn set_nonblocking(&self, nonblocking: bool) -> IoResult<()> {
        TcpStream::set_nonblocking(self, nonblocking)
    }
    fn set_read_timeout(&self, timeout: Option<Duration>) -> IoResult<()> {
        TcpStream::set_read_timeout(self, timeout)
    }
    fn set_write_timeout(&self, timeout: Option<Duration>) -> IoResult<()> {
        TcpStream::set_write_timeout(self, timeout)
    }
}

pub struct DeadlineStream<S: NativeSocket = TcpStream> {
    io: NativeIo<S>,
    deadline: Arc<NativeDeadline>,
    wake: Arc<WakeEndpoint>,
    failed: Option<ErrorKind>,
}
enum NativeIo<S> {
    Socket(S),
    Buffered(BufferedIo),
}
#[derive(Default)]
pub struct BufferedIo {
    inbound: Vec<u8>,
    inbound_read: usize,
    ended: bool,
    outbound: Vec<u8>,
    outbound_written: usize,
}
impl BufferedIo {
    pub fn receive(&mut self, bytes: &[u8]) {
        if self.inbound_read == self.inbound.len() {
            self.inbound.clear();
            self.inbound_read = 0;
        }
        self.inbound.extend_from_slice(bytes);
    }
    pub fn end(&mut self) {
        self.ended = true;
    }
    pub fn unsent(&self) -> &[u8] {
        &self.outbound[self.outbound_written..]
    }
    pub fn sent(&mut self, count: usize) {
        self.outbound_written += count;
        if self.outbound_written == self.outbound.len() {
            self.outbound.clear();
            self.outbound_written = 0;
        }
    }
    fn read(&mut self, bytes: &mut [u8]) -> IoResult<usize> {
        let available = &self.inbound[self.inbound_read..];
        if available.is_empty() {
            return if self.ended {
                Ok(0)
            } else {
                Err(Error::from(ErrorKind::WouldBlock))
            };
        }
        let count = available.len().min(bytes.len());
        bytes[..count].copy_from_slice(&available[..count]);
        self.inbound_read += count;
        Ok(count)
    }
}
impl<S: NativeSocket> DeadlineStream<S> {
    pub fn new(
        stream: S,
        clock: Arc<dyn Clock>,
        wake: Arc<WakeEndpoint>,
    ) -> Result<(Self, Arc<NativeDeadline>), DeadlineError> {
        let expires_ms = clock
            .elapsed_ms()
            .checked_add(TLS_DEADLINE.as_millis() as u64)
            .ok_or(DeadlineError::Io(ErrorKind::InvalidData))?;
        Ok(Self::with_policy(
            stream,
            clock,
            wake,
            DeadlinePolicy::PhaseWindows(Mutex::new(expires_ms)),
        ))
    }

    pub fn new_absolute(
        stream: S,
        clock: Arc<dyn Clock>,
        wake: Arc<WakeEndpoint>,
        expires_ms: u64,
    ) -> Result<(Self, Arc<NativeDeadline>), DeadlineError> {
        let result = Self::with_policy(stream, clock, wake, DeadlinePolicy::Absolute(expires_ms));
        check_deadline(&result.1)?;
        Ok(result)
    }

    fn with_policy(
        stream: S,
        clock: Arc<dyn Clock>,
        wake: Arc<WakeEndpoint>,
        policy: DeadlinePolicy,
    ) -> (Self, Arc<NativeDeadline>) {
        let deadline = Arc::new(NativeDeadline { clock, policy });
        (
            Self {
                io: NativeIo::Socket(stream),
                deadline: deadline.clone(),
                wake,
                failed: None,
            },
            deadline,
        )
    }
    pub fn blocking(&self) -> Result<(), DeadlineError> {
        match &self.io {
            NativeIo::Socket(stream) => stream
                .set_nonblocking(false)
                .map_err(|error| DeadlineError::Io(error.kind())),
            NativeIo::Buffered(_) => Err(DeadlineError::Phase),
        }
    }
    pub fn begin_live_record_phase(&self) -> Result<LiveRecordDeadline, DeadlineError> {
        if !matches!(self.io, NativeIo::Socket(_)) {
            return Err(DeadlineError::Phase);
        }
        self.usable_for()
            .map_err(|error| DeadlineError::Io(error.kind()))?;
        let live = LiveRecordDeadline {
            deadline: self.deadline.clone(),
            wake: self.wake.clone(),
        };
        live.renew()?;
        Ok(live)
    }
    pub fn wake_reader(&self, reader: &Waker) -> bool {
        self.wake.wake_reader(reader)
    }
    pub fn take_socket(&mut self) -> Option<S> {
        match std::mem::replace(&mut self.io, NativeIo::Buffered(BufferedIo::default())) {
            NativeIo::Socket(stream) => Some(stream),
            buffered => {
                self.io = buffered;
                None
            }
        }
    }
    pub fn buffered(&mut self) -> Option<&mut BufferedIo> {
        match &mut self.io {
            NativeIo::Buffered(io) => Some(io),
            NativeIo::Socket(_) => None,
        }
    }
    fn usable_for(&self) -> IoResult<Duration> {
        if let Some(kind) = self.failed {
            return Err(Error::from(kind));
        }
        if self.wake.woken() {
            return Err(Error::from(ErrorKind::ConnectionAborted));
        }
        self.deadline.remaining()
    }
}
fn wait_elapsed(error: &Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}
impl<S: NativeSocket> Read for DeadlineStream<S> {
    fn read(&mut self, bytes: &mut [u8]) -> IoResult<usize> {
        loop {
            let wait = match &mut self.io {
                NativeIo::Buffered(io) => {
                    if self.wake.woken() {
                        return Err(Error::from(ErrorKind::ConnectionAborted));
                    }
                    return io.read(bytes);
                }
                NativeIo::Socket(_) => self.usable_for()?.min(WAKE_TICK),
            };
            let NativeIo::Socket(stream) = &mut self.io else {
                unreachable!("buffered reads returned above");
            };
            stream.set_read_timeout(Some(wait))?;
            match stream.read(bytes) {
                Err(error) if wait_elapsed(&error) => continue,
                result => return result,
            }
        }
    }
}
impl<S: NativeSocket> Write for DeadlineStream<S> {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        if let NativeIo::Buffered(io) = &mut self.io {
            if self.wake.woken() {
                return Err(Error::from(ErrorKind::ConnectionAborted));
            }
            io.outbound.extend_from_slice(bytes);
            return Ok(bytes.len());
        }
        let wait = self.usable_for()?;
        let NativeIo::Socket(stream) = &mut self.io else {
            unreachable!("buffered writes returned above");
        };
        stream.set_write_timeout(Some(wait))?;
        match stream.write(bytes) {
            Err(error) if wait_elapsed(&error) => {
                self.failed = Some(ErrorKind::TimedOut);
                Err(Error::from(ErrorKind::TimedOut))
            }
            result => result,
        }
    }
    fn flush(&mut self) -> IoResult<()> {
        if let NativeIo::Buffered(_) = &self.io {
            return Ok(());
        }
        self.usable_for()?;
        let NativeIo::Socket(stream) = &mut self.io else {
            unreachable!("buffered flushes returned above");
        };
        stream.flush()
    }
}
pub fn begin_enrollment_phase(deadline: &NativeDeadline) -> Result<(), DeadlineError> {
    check_deadline(deadline)?;
    let DeadlinePolicy::PhaseWindows(expires) = &deadline.policy else {
        return Ok(());
    };
    let expires_ms = deadline
        .clock
        .elapsed_ms()
        .checked_add(ENROLLMENT_DEADLINE.as_millis() as u64)
        .ok_or(DeadlineError::Io(ErrorKind::InvalidData))?;
    *expires
        .lock()
        .map_err(|_| DeadlineError::Io(ErrorKind::Other))? = expires_ms;
    Ok(())
}
pub fn check_deadline(deadline: &NativeDeadline) -> Result<(), DeadlineError> {
    deadline
        .remaining()
        .map(|_| ())
        .map_err(|error| DeadlineError::Io(error.kind()))
}

#[cfg(test)]
#[path = "../../../tests/pairing/socket/deadline_stream.rs"]
mod tests;
