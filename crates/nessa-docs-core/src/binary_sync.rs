use std::fmt;

pub const FRAME_VERSION: u8 = 1;
pub const MAX_DOC_ID_BYTES: usize = 128;
pub const MAX_FRAME_PAYLOAD: usize = 16 * 1024 * 1024;
const HEADER_FIXED_BYTES: usize = 1 + 1 + 2 + 4;
const SYNC_STEP_2_META_BYTES: usize = 4 + 1 + 8;
const UPDATE_META_BYTES: usize = 8;
const AWARENESS_META_BYTES: usize = 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncPayload(Box<[u8]>);

impl SyncPayload {
    pub fn new(bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        Self::with_max(bytes, MAX_FRAME_PAYLOAD)
    }

    fn with_max(bytes: impl Into<Box<[u8]>>, max_bytes: usize) -> Result<Self, FrameError> {
        let bytes = bytes.into();
        if bytes.len() > max_bytes {
            return Err(FrameError::PayloadTooLarge);
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SyncEndReason {
    AccessEnded = 1,
    Removed = 2,
    Behind = 3,
    Reload = 4,
}

impl SyncEndReason {
    fn from_byte(byte: u8) -> Result<Self, FrameError> {
        match byte {
            1 => Ok(Self::AccessEnded),
            2 => Ok(Self::Removed),
            3 => Ok(Self::Behind),
            4 => Ok(Self::Reload),
            _ => Err(FrameError::MalformedEnded),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SyncErrorCode {
    NotFound = 1,
    NotADocument = 2,
    ReadOnly = 3,
    InvalidChange = 4,
    MissingChanges = 5,
    TooLarge = 6,
    Full = 7,
    Ended = 8,
    NotJoined = 9,
    Unavailable = 10,
    Forbidden = 11,
}

impl SyncErrorCode {
    fn from_byte(byte: u8) -> Result<Self, FrameError> {
        match byte {
            1 => Ok(Self::NotFound),
            2 => Ok(Self::NotADocument),
            3 => Ok(Self::ReadOnly),
            4 => Ok(Self::InvalidChange),
            5 => Ok(Self::MissingChanges),
            6 => Ok(Self::TooLarge),
            7 => Ok(Self::Full),
            8 => Ok(Self::Ended),
            9 => Ok(Self::NotJoined),
            10 => Ok(Self::Unavailable),
            11 => Ok(Self::Forbidden),
            _ => Err(FrameError::MalformedError),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SyncMessage {
    SyncStep1(SyncPayload),
    SyncStep2 {
        writer: u32,
        can_write: bool,
        head: u64,
        state: SyncPayload,
    },
    Update {
        seq: u64,
        data: SyncPayload,
    },
    Awareness {
        writer: u32,
        data: SyncPayload,
    },
    Ack {
        seq: u64,
    },
    PresenceLeft {
        writer: u32,
    },
    Leave,
    Ended {
        reason: SyncEndReason,
    },
    Error {
        code: SyncErrorCode,
    },
}

impl SyncMessage {
    pub fn sync_step_1(bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        Ok(Self::SyncStep1(SyncPayload::new(bytes)?))
    }

    pub fn sync_step_2(
        writer: u32,
        can_write: bool,
        head: u64,
        state: impl Into<Box<[u8]>>,
    ) -> Result<Self, FrameError> {
        let state = SyncPayload::with_max(state, MAX_FRAME_PAYLOAD - SYNC_STEP_2_META_BYTES)?;
        Ok(Self::SyncStep2 {
            writer,
            can_write,
            head,
            state,
        })
    }

    pub fn update(seq: u64, bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        let data = SyncPayload::with_max(bytes, MAX_FRAME_PAYLOAD - UPDATE_META_BYTES)?;
        Ok(Self::Update { seq, data })
    }

    pub fn awareness(writer: u32, bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        let data = SyncPayload::with_max(bytes, MAX_FRAME_PAYLOAD - AWARENESS_META_BYTES)?;
        Ok(Self::Awareness { writer, data })
    }

    pub const fn ack(seq: u64) -> Self {
        Self::Ack { seq }
    }

    pub const fn presence_left(writer: u32) -> Self {
        Self::PresenceLeft { writer }
    }

    pub const fn leave() -> Self {
        Self::Leave
    }

    pub const fn ended(reason: SyncEndReason) -> Self {
        Self::Ended { reason }
    }

    pub const fn error(code: SyncErrorCode) -> Self {
        Self::Error { code }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncFrame {
    doc_id: Box<str>,
    message: SyncMessage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameError {
    Truncated,
    UnsupportedVersion(u8),
    UnknownKind(u8),
    InvalidDocId,
    PayloadTooLarge,
    MalformedSyncStep2,
    MalformedUpdate,
    MalformedAwareness,
    MalformedAck,
    MalformedPresenceLeft,
    MalformedLeave,
    MalformedEnded,
    MalformedError,
    TrailingBytes,
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "binary sync frame is truncated"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported sync frame version {version}")
            }
            Self::UnknownKind(kind) => write!(f, "unknown sync frame kind {kind}"),
            Self::InvalidDocId => write!(f, "invalid document id in sync frame"),
            Self::PayloadTooLarge => write!(f, "sync frame payload exceeds limit"),
            Self::MalformedSyncStep2 => {
                write!(f, "sync_step_2 frame has invalid metadata header")
            }
            Self::MalformedUpdate => {
                write!(f, "update frame must carry an 8-byte sequence header")
            }
            Self::MalformedAwareness => {
                write!(f, "awareness frame must carry a 4-byte writer header")
            }
            Self::MalformedAck => write!(f, "ack frame must carry an 8-byte sequence number"),
            Self::MalformedPresenceLeft => {
                write!(f, "presence_left frame must carry a 4-byte writer id")
            }
            Self::MalformedLeave => write!(f, "leave frame must carry an empty payload"),
            Self::MalformedEnded => write!(f, "ended frame must carry a valid 1-byte reason"),
            Self::MalformedError => write!(f, "error frame must carry a valid 1-byte code"),
            Self::TrailingBytes => write!(f, "unexpected trailing bytes after sync frame"),
        }
    }
}

impl std::error::Error for FrameError {}

impl SyncFrame {
    pub fn new(doc_id: impl Into<Box<str>>, message: SyncMessage) -> Result<Self, FrameError> {
        let doc_id = doc_id.into();
        if doc_id.is_empty() || doc_id.len() > MAX_DOC_ID_BYTES {
            return Err(FrameError::InvalidDocId);
        }
        Ok(Self { doc_id, message })
    }

    pub fn doc_id(&self) -> &str {
        &self.doc_id
    }

    pub fn message(&self) -> &SyncMessage {
        &self.message
    }

    pub fn encode(&self) -> Vec<u8> {
        let doc_bytes = self.doc_id.as_bytes();
        let (kind, payload_len): (u8, usize) = match &self.message {
            SyncMessage::SyncStep1(bytes) => (1, bytes.as_bytes().len()),
            SyncMessage::SyncStep2 { state, .. } => {
                (2, SYNC_STEP_2_META_BYTES + state.as_bytes().len())
            }
            SyncMessage::Update { data, .. } => (3, UPDATE_META_BYTES + data.as_bytes().len()),
            SyncMessage::Awareness { data, .. } => {
                (4, AWARENESS_META_BYTES + data.as_bytes().len())
            }
            SyncMessage::Ack { .. } => (5, 8),
            SyncMessage::PresenceLeft { .. } => (6, 4),
            SyncMessage::Leave => (7, 0),
            SyncMessage::Ended { .. } => (8, 1),
            SyncMessage::Error { .. } => (9, 1),
        };
        let mut out = Vec::with_capacity(HEADER_FIXED_BYTES + doc_bytes.len() + payload_len);
        out.push(FRAME_VERSION);
        out.push(kind);
        out.extend_from_slice(&(doc_bytes.len() as u16).to_be_bytes());
        out.extend_from_slice(doc_bytes);
        out.extend_from_slice(&(payload_len as u32).to_be_bytes());
        match &self.message {
            SyncMessage::SyncStep1(bytes) => out.extend_from_slice(bytes.as_bytes()),
            SyncMessage::SyncStep2 {
                writer,
                can_write,
                head,
                state,
            } => {
                out.extend_from_slice(&writer.to_be_bytes());
                out.push(u8::from(*can_write));
                out.extend_from_slice(&head.to_be_bytes());
                out.extend_from_slice(state.as_bytes());
            }
            SyncMessage::Update { seq, data } => {
                out.extend_from_slice(&seq.to_be_bytes());
                out.extend_from_slice(data.as_bytes());
            }
            SyncMessage::Awareness { writer, data } => {
                out.extend_from_slice(&writer.to_be_bytes());
                out.extend_from_slice(data.as_bytes());
            }
            SyncMessage::Ack { seq } => out.extend_from_slice(&seq.to_be_bytes()),
            SyncMessage::PresenceLeft { writer } => out.extend_from_slice(&writer.to_be_bytes()),
            SyncMessage::Leave => {}
            SyncMessage::Ended { reason } => out.push(*reason as u8),
            SyncMessage::Error { code } => out.push(*code as u8),
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
        if bytes.len() < 4 {
            return Err(FrameError::Truncated);
        }
        if bytes[0] != FRAME_VERSION {
            return Err(FrameError::UnsupportedVersion(bytes[0]));
        }
        let kind = bytes[1];
        let doc_len = u16::from_be_bytes([bytes[2], bytes[3]]) as usize;
        if doc_len == 0 || doc_len > MAX_DOC_ID_BYTES {
            return Err(FrameError::InvalidDocId);
        }
        let payload_len_at = 4 + doc_len;
        let payload_at = payload_len_at + 4;
        if bytes.len() < payload_at {
            return Err(FrameError::Truncated);
        }
        let doc_id =
            std::str::from_utf8(&bytes[4..payload_len_at]).map_err(|_| FrameError::InvalidDocId)?;
        let payload_len = u32::from_be_bytes([
            bytes[payload_len_at],
            bytes[payload_len_at + 1],
            bytes[payload_len_at + 2],
            bytes[payload_len_at + 3],
        ]) as usize;
        if payload_len > MAX_FRAME_PAYLOAD {
            return Err(FrameError::PayloadTooLarge);
        }
        let Some(end) = payload_at.checked_add(payload_len) else {
            return Err(FrameError::PayloadTooLarge);
        };
        if bytes.len() < end {
            return Err(FrameError::Truncated);
        }
        if bytes.len() > end {
            return Err(FrameError::TrailingBytes);
        }
        let payload = &bytes[payload_at..end];
        let message = match kind {
            1 => SyncMessage::sync_step_1(payload)?,
            2 => {
                if payload.len() < SYNC_STEP_2_META_BYTES {
                    return Err(FrameError::MalformedSyncStep2);
                }
                let writer = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                let can_write = match payload[4] {
                    0 => false,
                    1 => true,
                    _ => return Err(FrameError::MalformedSyncStep2),
                };
                let head = u64::from_be_bytes(
                    payload[5..13]
                        .try_into()
                        .map_err(|_| FrameError::MalformedSyncStep2)?,
                );
                SyncMessage::sync_step_2(writer, can_write, head, &payload[13..])?
            }
            3 => {
                if payload.len() < UPDATE_META_BYTES {
                    return Err(FrameError::MalformedUpdate);
                }
                let seq = u64::from_be_bytes(
                    payload[0..8]
                        .try_into()
                        .map_err(|_| FrameError::MalformedUpdate)?,
                );
                SyncMessage::update(seq, &payload[8..])?
            }
            4 => {
                if payload.len() < AWARENESS_META_BYTES {
                    return Err(FrameError::MalformedAwareness);
                }
                let writer = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                SyncMessage::awareness(writer, &payload[4..])?
            }
            5 => {
                let raw: [u8; 8] = payload.try_into().map_err(|_| FrameError::MalformedAck)?;
                SyncMessage::ack(u64::from_be_bytes(raw))
            }
            6 => {
                let raw: [u8; 4] = payload
                    .try_into()
                    .map_err(|_| FrameError::MalformedPresenceLeft)?;
                SyncMessage::presence_left(u32::from_be_bytes(raw))
            }
            7 => {
                if !payload.is_empty() {
                    return Err(FrameError::MalformedLeave);
                }
                SyncMessage::leave()
            }
            8 => {
                if payload.len() != 1 {
                    return Err(FrameError::MalformedEnded);
                }
                SyncMessage::ended(SyncEndReason::from_byte(payload[0])?)
            }
            9 => {
                if payload.len() != 1 {
                    return Err(FrameError::MalformedError);
                }
                SyncMessage::error(SyncErrorCode::from_byte(payload[0])?)
            }
            other => return Err(FrameError::UnknownKind(other)),
        };
        Self::new(doc_id, message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_every_sync_message_variant() {
        let frames = [
            SyncFrame::new(
                "doc-abc-123",
                SyncMessage::sync_step_1(vec![0, 1, 2]).unwrap(),
            )
            .unwrap(),
            SyncFrame::new(
                "doc-abc-123",
                SyncMessage::sync_step_2(42, true, 99, vec![9; 1024]).unwrap(),
            )
            .unwrap(),
            SyncFrame::new(
                "doc-abc-123",
                SyncMessage::sync_step_2(7, false, 0, vec![]).unwrap(),
            )
            .unwrap(),
            SyncFrame::new(
                "doc-xyz",
                SyncMessage::update(123, vec![42, 43, 44]).unwrap(),
            )
            .unwrap(),
            SyncFrame::new(
                "doc-xyz",
                SyncMessage::awareness(17, b"{\"cursor\":12}".as_slice()).unwrap(),
            )
            .unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::ack(987_654_321)).unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::presence_left(42)).unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::leave()).unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::ended(SyncEndReason::AccessEnded)).unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::ended(SyncEndReason::Removed)).unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::error(SyncErrorCode::ReadOnly)).unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::error(SyncErrorCode::Forbidden)).unwrap(),
        ];
        for frame in frames {
            let wire = frame.encode();
            let decoded = SyncFrame::decode(&wire).unwrap();
            assert_eq!(decoded, frame);
            assert_eq!(decoded.doc_id(), frame.doc_id());
            assert_eq!(decoded.message(), frame.message());
        }
    }

    #[test]
    fn rejects_invalid_construction_and_corrupt_frames() {
        assert_eq!(
            SyncFrame::new("", SyncMessage::ack(1)),
            Err(FrameError::InvalidDocId)
        );
        assert_eq!(
            SyncFrame::new("x".repeat(MAX_DOC_ID_BYTES + 1), SyncMessage::ack(1)),
            Err(FrameError::InvalidDocId)
        );
        assert_eq!(
            SyncPayload::new(vec![0u8; MAX_FRAME_PAYLOAD + 1]),
            Err(FrameError::PayloadTooLarge)
        );
        assert_eq!(SyncFrame::decode(&[]), Err(FrameError::Truncated));
        assert_eq!(
            SyncFrame::decode(&[2, 1, 0, 1, b'a', 0, 0, 0, 0]),
            Err(FrameError::UnsupportedVersion(2))
        );
        assert_eq!(
            SyncFrame::decode(&[1, 99, 0, 1, b'a', 0, 0, 0, 0]),
            Err(FrameError::UnknownKind(99))
        );
        assert_eq!(
            SyncFrame::decode(&[1, 2, 0, 1, b'a', 0, 0, 0, 4, 0, 0, 0, 1]),
            Err(FrameError::MalformedSyncStep2)
        );
        assert_eq!(
            SyncFrame::decode(&[
                1, 2, 0, 1, b'a', 0, 0, 0, 13, 0, 0, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0
            ]),
            Err(FrameError::MalformedSyncStep2)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 3, 0, 1, b'a', 0, 0, 0, 4, 1, 2, 3, 4]),
            Err(FrameError::MalformedUpdate)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 4, 0, 1, b'a', 0, 0, 0, 2, 1, 2]),
            Err(FrameError::MalformedAwareness)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 5, 0, 1, b'a', 0, 0, 0, 4, 1, 2, 3, 4]),
            Err(FrameError::MalformedAck)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 6, 0, 1, b'a', 0, 0, 0, 2, 1, 2]),
            Err(FrameError::MalformedPresenceLeft)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 7, 0, 1, b'a', 0, 0, 0, 1, 0]),
            Err(FrameError::MalformedLeave)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 8, 0, 1, b'a', 0, 0, 0, 1, 99]),
            Err(FrameError::MalformedEnded)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 9, 0, 1, b'a', 0, 0, 0, 1, 99]),
            Err(FrameError::MalformedError)
        );
        let mut wire = SyncFrame::new("doc", SyncMessage::update(1, vec![1, 2]).unwrap())
            .unwrap()
            .encode();
        wire.push(0xff);
        assert_eq!(SyncFrame::decode(&wire), Err(FrameError::TrailingBytes));
    }
}
