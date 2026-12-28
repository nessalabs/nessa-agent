use super::frames::{encode_frame, FrameReader, FrameTooLarge};
use super::wire::{NativeWireError, MAX_ENROLLMENT_ENVELOPE_BYTES};
use nessa_auth_pairing::adapters::pairing::NativeTransport;
use std::io::{ErrorKind, Read, Write};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFrameError {
    Wire(NativeWireError),
    Io(ErrorKind),
}

pub struct EnrollmentChannel<S: Read + Write> {
    transport: NativeTransport<S>,
    reader: FrameReader,
    output: Option<Vec<u8>>,
    output_written: usize,
}
impl<S: Read + Write> EnrollmentChannel<S> {
    pub fn new(transport: NativeTransport<S>) -> Self {
        Self {
            transport,
            reader: FrameReader::new(MAX_ENROLLMENT_ENVELOPE_BYTES),
            output: None,
            output_written: 0,
        }
    }
    pub fn into_transport(self) -> NativeTransport<S> {
        self.transport
    }
    pub fn transport(&self) -> &NativeTransport<S> {
        &self.transport
    }
    pub fn receive_envelope(&mut self) -> Result<Vec<u8>, NativeFrameError> {
        loop {
            let buffer = self.reader.unfilled().map_err(too_large)?;
            let count = match self.transport.read(buffer) {
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                other => other.map_err(|error| NativeFrameError::Io(error.kind()))?,
            };
            if count == 0 {
                return Err(NativeFrameError::Io(ErrorKind::UnexpectedEof));
            }
            if let Some(body) = self.reader.filled(count).map_err(too_large)? {
                return Ok(body);
            }
        }
    }
    pub fn send_envelope(&mut self, bytes: &[u8]) -> Result<(), NativeFrameError> {
        if let Some(output) = &self.output {
            if &output[4..] != bytes {
                return Err(NativeFrameError::Wire(NativeWireError::Invalid));
            }
        } else {
            self.output =
                Some(encode_frame(MAX_ENROLLMENT_ENVELOPE_BYTES, bytes).map_err(too_large)?);
        }
        let output = self.output.as_ref().expect("owned frame output");
        while self.output_written < output.len() {
            let count = match self.transport.write(&output[self.output_written..]) {
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                other => other.map_err(|error| NativeFrameError::Io(error.kind()))?,
            };
            if count == 0 {
                return Err(NativeFrameError::Io(ErrorKind::WriteZero));
            }
            self.output_written += count;
        }
        loop {
            match self.transport.flush() {
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                other => other.map_err(|error| NativeFrameError::Io(error.kind()))?,
            }
            break;
        }
        self.output = None;
        self.output_written = 0;
        Ok(())
    }
}

fn too_large(_: FrameTooLarge) -> NativeFrameError {
    NativeFrameError::Wire(NativeWireError::TooLarge)
}
