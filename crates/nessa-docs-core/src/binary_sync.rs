use std::fmt;

pub const FRAME_VERSION: u8 = 1;
pub const MAX_DOC_ID_BYTES: usize = 128;
pub const MAX_FRAME_PAYLOAD: usize = 16 * 1024 * 1024;
const HEADER_FIXED_BYTES: usize = 1 + 1 + 2 + 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncPayload(Box<[u8]>);

impl SyncPayload {
    pub fn new(bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        let bytes = bytes.into();
        if bytes.len() > MAX_FRAME_PAYLOAD {
            return Err(FrameError::PayloadTooLarge);
        }
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SyncMessage {
    SyncStep1(SyncPayload),
    SyncStep2(SyncPayload),
    Update(SyncPayload),
    Awareness(SyncPayload),
    Ack { seq: u64 },
    PresenceLeft { writer: u32 },
}

impl SyncMessage {
    pub fn sync_step_1(bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        Ok(Self::SyncStep1(SyncPayload::new(bytes)?))
    }

    pub fn sync_step_2(bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        Ok(Self::SyncStep2(SyncPayload::new(bytes)?))
    }

    pub fn update(bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        Ok(Self::Update(SyncPayload::new(bytes)?))
    }

    pub fn awareness(bytes: impl Into<Box<[u8]>>) -> Result<Self, FrameError> {
        Ok(Self::Awareness(SyncPayload::new(bytes)?))
    }

    pub const fn ack(seq: u64) -> Self {
        Self::Ack { seq }
    }

    pub const fn presence_left(writer: u32) -> Self {
        Self::PresenceLeft { writer }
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
    MalformedAck,
    MalformedPresenceLeft,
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
            Self::MalformedAck => write!(f, "ack frame must carry an 8-byte sequence number"),
            Self::MalformedPresenceLeft => {
                write!(f, "presence_left frame must carry a 4-byte writer id")
            }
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
        let ack_buf: [u8; 8];
        let writer_buf: [u8; 4];
        let (kind, payload): (u8, &[u8]) = match &self.message {
            SyncMessage::SyncStep1(bytes) => (1, bytes.as_bytes()),
            SyncMessage::SyncStep2(bytes) => (2, bytes.as_bytes()),
            SyncMessage::Update(bytes) => (3, bytes.as_bytes()),
            SyncMessage::Awareness(bytes) => (4, bytes.as_bytes()),
            SyncMessage::Ack { seq } => {
                ack_buf = seq.to_be_bytes();
                (5, &ack_buf)
            }
            SyncMessage::PresenceLeft { writer } => {
                writer_buf = writer.to_be_bytes();
                (6, &writer_buf)
            }
        };
        let mut out = Vec::with_capacity(HEADER_FIXED_BYTES + doc_bytes.len() + payload.len());
        out.push(FRAME_VERSION);
        out.push(kind);
        out.extend_from_slice(&(doc_bytes.len() as u16).to_be_bytes());
        out.extend_from_slice(doc_bytes);
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(payload);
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
            2 => SyncMessage::sync_step_2(payload)?,
            3 => SyncMessage::update(payload)?,
            4 => SyncMessage::awareness(payload)?,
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
                SyncMessage::sync_step_2(vec![9; 1024]).unwrap(),
            )
            .unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::update(vec![42, 43, 44]).unwrap()).unwrap(),
            SyncFrame::new(
                "doc-xyz",
                SyncMessage::awareness(b"{\"cursor\":12}".as_slice()).unwrap(),
            )
            .unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::ack(987_654_321)).unwrap(),
            SyncFrame::new("doc-xyz", SyncMessage::presence_left(42)).unwrap(),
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
            SyncFrame::decode(&[1, 5, 0, 1, b'a', 0, 0, 0, 4, 1, 2, 3, 4]),
            Err(FrameError::MalformedAck)
        );
        assert_eq!(
            SyncFrame::decode(&[1, 6, 0, 1, b'a', 0, 0, 0, 2, 1, 2]),
            Err(FrameError::MalformedPresenceLeft)
        );
        let mut wire = SyncFrame::new("doc", SyncMessage::update(vec![1, 2]).unwrap())
            .unwrap()
            .encode();
        wire.push(0xff);
        assert_eq!(SyncFrame::decode(&wire), Err(FrameError::TrailingBytes));
    }
}
