//! Bounded physical records for one Nessa semantic fact.
//! This codec is pure: a caller still owns commit order, typed body validation,
//! store lifetime, and the decision to apply a complete fact.

use event_stream::{EventId, NewEvent, Payload, SchemaId, SchemaRef};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_engine::agent_execution::sessions::records::{FactKey, FactKind};
use sha2::{Digest, Sha256};

const VERSION: u8 = 1;
const START_SCHEMA: &str = "nessa.fact-start";
const PIECE_SCHEMA: &str = "nessa.fact-piece";
const SEAL_SCHEMA: &str = "nessa.fact-seal";
const MAX_FRAME_BYTES: usize = 64 * 1024;
pub(crate) const MAX_PIECE_BYTES: usize = 64 * 1024;
pub(crate) const PIECE_HEADER_BYTES: usize = 9;
pub(crate) const MAX_BODY_BYTES: usize = 160 * 1024 * 1024;
const START_TRAILER_BYTES: usize = 8 + 8 + 4 + 32 + 1;
const ABORT_SCHEMA: &str = "nessa.fact-abort";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactFrameError {
    Invalid,
    TooLarge,
    Conflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FramedFact {
    pub key: FactKey,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactDecode {
    Partial,
    Complete { fact: FramedFact, records: usize },
}

fn key_bytes(key: &FactKey) -> Vec<u8> {
    let id = key
        .execution_id()
        .map_or("", ExecutionId::as_str)
        .as_bytes();
    let mut bytes = Vec::with_capacity(11 + id.len());
    bytes.push(key.kind().code());
    bytes.extend_from_slice(&(id.len() as u16).to_be_bytes());
    bytes.extend_from_slice(id);
    bytes.extend_from_slice(&key.ordinal().to_be_bytes());
    bytes
}

fn event_id(key: &FactKey, attempt_start: u64, suffix: &str) -> EventId {
    let mut identity = key_bytes(key);
    identity.extend_from_slice(&attempt_start.to_be_bytes());
    let digest = Sha256::digest(identity);
    let mut value = String::from("nessa-fact-");
    for byte in digest {
        use std::fmt::Write;
        write!(value, "{byte:02x}").expect("formatting into a String cannot fail");
    }
    value.push('-');
    value.push_str(suffix);
    EventId::new(value).expect("fixed-size digest and suffix fit event ID")
}

fn schema(id: &str) -> SchemaRef {
    SchemaRef {
        id: SchemaId::new(id).expect("fixed schema ID is valid"),
        version: 1,
    }
}

/// The wire tag for a validated physical frame schema. The bounded source
/// shares this mapping with the writer's schema IDs.
pub fn frame_tag(event: &NewEvent) -> Result<u8, FactFrameError> {
    match (event.schema.id.as_str(), event.schema.version) {
        (START_SCHEMA, 1) => Ok(1),
        (PIECE_SCHEMA, 1) => Ok(2),
        (SEAL_SCHEMA, 1) => Ok(3),
        (ABORT_SCHEMA, 1) => Ok(4),
        _ => Err(FactFrameError::Conflict),
    }
}

/// Whether a record ends an attempt that was left partial.
pub fn is_abort(event: &NewEvent) -> bool {
    event.schema == schema(ABORT_SCHEMA)
}

pub(crate) fn schema_for_tag(tag: u8) -> Result<SchemaRef, FactFrameError> {
    match tag {
        1 => Ok(schema(START_SCHEMA)),
        2 => Ok(schema(PIECE_SCHEMA)),
        3 => Ok(schema(SEAL_SCHEMA)),
        4 => Ok(schema(ABORT_SCHEMA)),
        _ => Err(FactFrameError::Invalid),
    }
}

fn event(
    key: &FactKey,
    attempt_start: u64,
    suffix: &str,
    schema_id: &str,
    payload: &[u8],
) -> NewEvent {
    NewEvent {
        id: event_id(key, attempt_start, suffix),
        schema: schema(schema_id),
        payload: Payload::copy_from_slice(payload),
    }
}

pub fn frame_fact(fact: &FramedFact, attempt_start: u64) -> Result<Vec<NewEvent>, FactFrameError> {
    if fact.body.is_empty() || fact.body.len() > MAX_BODY_BYTES {
        return Err(FactFrameError::TooLarge);
    }
    let key = key_bytes(&fact.key);
    let digest = Sha256::digest(&fact.body);
    let inline = 1 + key.len() + START_TRAILER_BYTES + fact.body.len() <= MAX_FRAME_BYTES;
    let count = if inline {
        0
    } else {
        fact.body.len().div_ceil(MAX_PIECE_BYTES)
    };
    let count = u32::try_from(count).map_err(|_| FactFrameError::TooLarge)?;
    let mut start = Vec::with_capacity((1 + key.len() + START_TRAILER_BYTES).min(MAX_FRAME_BYTES));
    start.push(VERSION);
    start.extend_from_slice(&key);
    start.extend_from_slice(&attempt_start.to_be_bytes());
    start.extend_from_slice(&(fact.body.len() as u64).to_be_bytes());
    start.extend_from_slice(&count.to_be_bytes());
    start.extend_from_slice(&digest);
    start.push(u8::from(!inline));
    if inline {
        start.extend_from_slice(&fact.body);
    }
    let mut records = Vec::with_capacity(count as usize + if inline { 1 } else { 2 });
    records.push(event(
        &fact.key,
        attempt_start,
        "start",
        START_SCHEMA,
        &start,
    ));
    if !inline {
        for (index, bytes) in fact.body.chunks(MAX_PIECE_BYTES).enumerate() {
            let mut payload = Vec::with_capacity(PIECE_HEADER_BYTES + bytes.len());
            payload.push(VERSION);
            payload.extend_from_slice(&(index as u32).to_be_bytes());
            payload.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            payload.extend_from_slice(bytes);
            records.push(event(
                &fact.key,
                attempt_start,
                &format!("part-{index}"),
                PIECE_SCHEMA,
                &payload,
            ));
        }
        let mut seal = Vec::with_capacity(45);
        seal.push(VERSION);
        seal.extend_from_slice(&count.to_be_bytes());
        seal.extend_from_slice(&(fact.body.len() as u64).to_be_bytes());
        seal.extend_from_slice(&digest);
        records.push(event(&fact.key, attempt_start, "seal", SEAL_SCHEMA, &seal));
    }
    Ok(records)
}

fn take<'a>(bytes: &mut &'a [u8], count: usize) -> Result<&'a [u8], FactFrameError> {
    if bytes.len() < count {
        return Err(FactFrameError::Invalid);
    }
    let (head, rest) = bytes.split_at(count);
    *bytes = rest;
    Ok(head)
}

fn read_u8(bytes: &mut &[u8]) -> Result<u8, FactFrameError> {
    Ok(take(bytes, 1)?[0])
}

fn read_u16(bytes: &mut &[u8]) -> Result<u16, FactFrameError> {
    Ok(u16::from_be_bytes(take(bytes, 2)?.try_into().unwrap()))
}

fn read_u32(bytes: &mut &[u8]) -> Result<u32, FactFrameError> {
    Ok(u32::from_be_bytes(take(bytes, 4)?.try_into().unwrap()))
}

fn read_u64(bytes: &mut &[u8]) -> Result<u64, FactFrameError> {
    Ok(u64::from_be_bytes(take(bytes, 8)?.try_into().unwrap()))
}

fn check_event(
    actual: &NewEvent,
    key: &FactKey,
    attempt_start: u64,
    suffix: &str,
    schema_id: &str,
) -> Result<(), FactFrameError> {
    if actual.id != event_id(key, attempt_start, suffix) || actual.schema != schema(schema_id) {
        return Err(FactFrameError::Conflict);
    }
    Ok(())
}

pub struct ParsedStart<'a> {
    pub key: FactKey,
    pub attempt_start: u64,
    pub body_length: usize,
    pub count: u32,
    pub digest: [u8; 32],
    pub inline: Option<&'a [u8]>,
}

pub fn parse_start(start: &NewEvent) -> Result<ParsedStart<'_>, FactFrameError> {
    if start.schema != schema(START_SCHEMA) {
        return Err(FactFrameError::Conflict);
    }
    let mut bytes = start.payload.as_bytes();
    if read_u8(&mut bytes)? != VERSION {
        return Err(FactFrameError::Invalid);
    }
    let kind = FactKind::from_code(read_u8(&mut bytes)?).ok_or(FactFrameError::Invalid)?;
    let id_length = usize::from(read_u16(&mut bytes)?);
    let id = take(&mut bytes, id_length)?;
    let id = std::str::from_utf8(id).map_err(|_| FactFrameError::Invalid)?;
    let execution_id = if id.is_empty() {
        None
    } else {
        Some(ExecutionId::new(id).map_err(|_| FactFrameError::Invalid)?)
    };
    let ordinal = read_u64(&mut bytes)?;
    let key = FactKey::new(kind, execution_id, ordinal).ok_or(FactFrameError::Invalid)?;
    let attempt_start = read_u64(&mut bytes)?;
    check_event(start, &key, attempt_start, "start", START_SCHEMA)?;
    let body_length =
        usize::try_from(read_u64(&mut bytes)?).map_err(|_| FactFrameError::TooLarge)?;
    if body_length == 0 || body_length > MAX_BODY_BYTES {
        return Err(FactFrameError::TooLarge);
    }
    let count = read_u32(&mut bytes)?;
    let digest: [u8; 32] = take(&mut bytes, 32)?.try_into().unwrap();
    let mode = read_u8(&mut bytes)?;
    let inline = match mode {
        0 if count == 0 && start.payload.len() <= MAX_FRAME_BYTES && bytes.len() == body_length => {
            if Sha256::digest(bytes).as_slice() != digest {
                return Err(FactFrameError::Invalid);
            }
            Some(bytes)
        }
        1 if bytes.is_empty()
            && count != 0
            && usize::try_from(count).map_err(|_| FactFrameError::TooLarge)?
                == body_length.div_ceil(MAX_PIECE_BYTES)
            && 1 + key_bytes(&key).len() + START_TRAILER_BYTES + body_length > MAX_FRAME_BYTES =>
        {
            None
        }
        _ => return Err(FactFrameError::Invalid),
    };
    Ok(ParsedStart {
        key,
        attempt_start,
        body_length,
        count,
        digest,
        inline,
    })
}

/// One incremental authority for physical framing. It retains only the start
/// header and rolling hash; callers choose whether semantic body bytes are kept.
#[derive(Clone)]
pub struct FrameValidator {
    offset: u64,
    pending: Option<PendingFrame>,
}

#[derive(Clone)]
struct PendingFrame {
    key: FactKey,
    attempt_start: u64,
    body_length: usize,
    count: u32,
    digest: [u8; 32],
    start_digest: [u8; 32],
    next_piece: u32,
    bytes: usize,
    hash: Sha256,
}

pub enum FrameStep<'a> {
    Pending(Option<&'a [u8]>),
    Complete {
        key: FactKey,
        body: Option<&'a [u8]>,
    },
    Aborted,
}

impl FrameValidator {
    pub fn after(offset: u64) -> Self {
        Self {
            offset,
            pending: None,
        }
    }

    /// Dynamic key storage; the enclosing receiver counts the inline validator.
    pub(crate) fn allocation_bytes(&self) -> usize {
        self.pending
            .as_ref()
            .and_then(|pending| pending.key.execution_id())
            .map_or(0, |id| id.as_str().len())
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Advance past a frame that cannot be read. Returns whether a fact in
    /// progress was abandoned. The caller has already checked the position.
    pub(crate) fn skip(&mut self, position: u64) -> bool {
        let abandoned = self.pending.take().is_some();
        self.offset = position;
        abandoned
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn push<'a>(
        &mut self,
        record: &'a NewEvent,
        position: u64,
    ) -> Result<FrameStep<'a>, FactFrameError> {
        if self.offset.checked_add(1) != Some(position) {
            return Err(FactFrameError::Invalid);
        }
        let Some(pending) = &self.pending else {
            let parsed = parse_start(record)?;
            if parsed.attempt_start != position {
                return Err(FactFrameError::Invalid);
            }
            self.offset = position;
            if let Some(body) = parsed.inline {
                return Ok(FrameStep::Complete {
                    key: parsed.key,
                    body: Some(body),
                });
            }
            self.pending = Some(PendingFrame {
                key: parsed.key,
                attempt_start: position,
                body_length: parsed.body_length,
                count: parsed.count,
                digest: parsed.digest,
                start_digest: Sha256::digest(record.payload.as_bytes()).into(),
                next_piece: 0,
                bytes: 0,
                hash: Sha256::new(),
            });
            return Ok(FrameStep::Pending(None));
        };
        if record.schema == schema(ABORT_SCHEMA) {
            let mut payload = Vec::with_capacity(49);
            payload.push(VERSION);
            payload.extend_from_slice(&pending.attempt_start.to_be_bytes());
            payload.extend_from_slice(&self.offset.to_be_bytes());
            payload.extend_from_slice(&pending.start_digest);
            let expected = event(
                &pending.key,
                pending.attempt_start,
                &format!("abort-{}", self.offset),
                ABORT_SCHEMA,
                &payload,
            );
            if record != &expected {
                return Err(FactFrameError::Conflict);
            }
            self.pending = None;
            self.offset = position;
            return Ok(FrameStep::Aborted);
        }
        if pending.next_piece < pending.count {
            check_event(
                record,
                &pending.key,
                pending.attempt_start,
                &format!("part-{}", pending.next_piece),
                PIECE_SCHEMA,
            )?;
            let mut piece = record.payload.as_bytes();
            if read_u8(&mut piece)? != VERSION || read_u32(&mut piece)? != pending.next_piece {
                return Err(FactFrameError::Invalid);
            }
            let length = read_u32(&mut piece)? as usize;
            let expected = (pending.body_length - pending.bytes).min(MAX_PIECE_BYTES);
            if length != expected || piece.len() != length {
                return Err(FactFrameError::Invalid);
            }
            let mut next = pending.clone();
            next.hash.update(piece);
            next.bytes += length;
            next.next_piece += 1;
            if next.next_piece == next.count
                && next.hash.clone().finalize().as_slice() != next.digest
            {
                return Err(FactFrameError::Invalid);
            }
            self.pending = Some(next);
            self.offset = position;
            return Ok(FrameStep::Pending(Some(piece)));
        }
        check_event(
            record,
            &pending.key,
            pending.attempt_start,
            "seal",
            SEAL_SCHEMA,
        )?;
        let mut bytes = record.payload.as_bytes();
        if read_u8(&mut bytes)? != VERSION
            || read_u32(&mut bytes)? != pending.count
            || read_u64(&mut bytes)? != pending.body_length as u64
            || take(&mut bytes, 32)? != pending.digest
            || !bytes.is_empty()
            || pending.hash.clone().finalize().as_slice() != pending.digest
        {
            return Err(FactFrameError::Invalid);
        }
        let key = pending.key.clone();
        self.pending = None;
        self.offset = position;
        Ok(FrameStep::Complete { key, body: None })
    }
}

pub fn decode_first(records: &[NewEvent]) -> Result<FactDecode, FactFrameError> {
    let Some(start) = records.first() else {
        return Ok(FactDecode::Partial);
    };
    let parsed = parse_start(start)?;
    let mut validator = FrameValidator::after(
        parsed
            .attempt_start
            .checked_sub(1)
            .ok_or(FactFrameError::Invalid)?,
    );
    let mut body = Vec::with_capacity(parsed.body_length);
    for (index, record) in records.iter().enumerate() {
        match validator.push(
            record,
            parsed
                .attempt_start
                .checked_add(index as u64)
                .ok_or(FactFrameError::Invalid)?,
        )? {
            FrameStep::Pending(piece) => {
                if let Some(piece) = piece {
                    body.extend_from_slice(piece)
                }
            }
            FrameStep::Complete { key, body: piece } => {
                if let Some(piece) = piece {
                    body.extend_from_slice(piece)
                }
                return Ok(FactDecode::Complete {
                    fact: FramedFact { key, body },
                    records: index + 1,
                });
            }
            FrameStep::Aborted => return Err(FactFrameError::Conflict),
        }
    }
    Ok(FactDecode::Partial)
}

pub fn abort_event(start: &NewEvent, prefix_end: u64) -> Result<NewEvent, FactFrameError> {
    let parsed = parse_start(start)?;
    if parsed.inline.is_some() {
        return Err(FactFrameError::Invalid);
    }
    let mut payload = Vec::with_capacity(49);
    payload.push(VERSION);
    payload.extend_from_slice(&parsed.attempt_start.to_be_bytes());
    payload.extend_from_slice(&prefix_end.to_be_bytes());
    payload.extend_from_slice(&Sha256::digest(start.payload.as_bytes()));
    Ok(event(
        &parsed.key,
        parsed.attempt_start,
        &format!("abort-{prefix_end}"),
        ABORT_SCHEMA,
        &payload,
    ))
}

#[cfg(any(test, feature = "test-support"))]
pub fn test_abort_event(start: &NewEvent, prefix_end: u64) -> NewEvent {
    abort_event(start, prefix_end).expect("test uses a chunked start")
}

pub fn validate_abort_prefix(
    prefix: &[NewEvent],
    abort: &NewEvent,
    start_offset: u64,
    prefix_end: u64,
) -> Result<(), FactFrameError> {
    let mut validator =
        FrameValidator::after(start_offset.checked_sub(1).ok_or(FactFrameError::Invalid)?);
    for (index, record) in prefix.iter().enumerate() {
        if !matches!(
            validator.push(
                record,
                start_offset
                    .checked_add(index as u64)
                    .ok_or(FactFrameError::Invalid)?
            )?,
            FrameStep::Pending(_)
        ) {
            return Err(FactFrameError::Conflict);
        }
    }
    if validator.offset() != prefix_end || !validator.is_pending() {
        return Err(FactFrameError::Invalid);
    }
    if !matches!(
        validator.push(
            abort,
            prefix_end.checked_add(1).ok_or(FactFrameError::Invalid)?
        )?,
        FrameStep::Aborted
    ) {
        return Err(FactFrameError::Conflict);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> FactKey {
        FactKey::new(FactKind::SaveUnit, None, 0).unwrap()
    }

    #[test]
    fn incremental_validator_refuses_header_inline_piece_seal_and_abort_without_changing_state() {
        let fact = FramedFact {
            key: FactKey::new(FactKind::SaveUnit, None, 0).unwrap(),
            body: vec![b'x'; 100_000],
        };
        let frames = frame_fact(&fact, 1).unwrap();
        for bad_index in 0..frames.len() {
            let mut validator = FrameValidator::after(0);
            for (index, frame) in frames.iter().take(bad_index).enumerate() {
                validator.push(frame, index as u64 + 1).unwrap();
            }
            let before = validator.offset();
            let mut bad = frames[bad_index].clone();
            let mut payload = bad.payload.as_bytes().to_vec();
            payload[0] = 99;
            bad.payload = Payload::copy_from_slice(&payload);
            assert!(validator.push(&bad, bad_index as u64 + 1).is_err());
            assert_eq!(validator.offset(), before);
            for (index, frame) in frames.iter().enumerate().skip(bad_index) {
                validator.push(frame, index as u64 + 1).unwrap();
            }
            assert!(!validator.is_pending());
        }
        let inline = frame_fact(
            &FramedFact {
                key: fact.key.clone(),
                body: b"inline".to_vec(),
            },
            1,
        )
        .unwrap()
        .remove(0);
        let mut bad = inline.clone();
        let mut payload = bad.payload.as_bytes().to_vec();
        *payload.last_mut().unwrap() ^= 1;
        bad.payload = Payload::copy_from_slice(&payload);
        let mut validator = FrameValidator::after(0);
        assert!(validator.push(&bad, 1).is_err());
        assert_eq!(validator.offset(), 0);
        assert!(matches!(
            validator.push(&inline, 1).unwrap(),
            FrameStep::Complete { .. }
        ));
        let mut validator = FrameValidator::after(0);
        validator.push(&frames[0], 1).unwrap();
        validator.push(&frames[1], 2).unwrap();
        let abort = abort_event(&frames[0], 2).unwrap();
        let mut bad = abort.clone();
        let mut payload = bad.payload.as_bytes().to_vec();
        *payload.last_mut().unwrap() ^= 1;
        bad.payload = Payload::copy_from_slice(&payload);
        assert_eq!(
            validator.push(&bad, 3).err(),
            Some(FactFrameError::Conflict)
        );
        assert_eq!(validator.offset(), 2);
        assert!(validator.is_pending());
        assert!(matches!(
            validator.push(&abort, 3).unwrap(),
            FrameStep::Aborted
        ));
    }

    #[test]
    fn decoded_body_retains_exact_declared_capacity() {
        for length in [1, 512, 65_536, 65_537, 200_000] {
            let fact = FramedFact {
                key: key(),
                body: vec![b'x'; length],
            };
            let frames = frame_fact(&fact, 1).unwrap();
            let FactDecode::Complete {
                fact: decoded,
                records,
            } = decode_first(&frames).unwrap()
            else {
                panic!("complete frame sequence must decode")
            };
            assert_eq!(records, frames.len());
            assert_eq!(decoded, fact);
            assert_eq!(decoded.body.capacity(), length);
        }
    }

    #[test]
    fn an_inline_fact_has_one_stable_record() {
        let fact = FramedFact {
            key: key(),
            body: br#"{"input":"hello"}"#.to_vec(),
        };
        let records = frame_fact(&fact, 1).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(
            decode_first(&records).unwrap(),
            FactDecode::Complete { fact, records: 1 }
        );
    }

    #[test]
    fn a_large_fact_is_invisible_until_its_seal_and_detects_changed_bytes() {
        let fact = FramedFact {
            key: key(),
            body: vec![b'x'; 4 * 1024 * 1024],
        };
        let records = frame_fact(&fact, 1).unwrap();
        assert_eq!(records.len(), 66);
        assert!(matches!(
            decode_first(&records[..65]),
            Ok(FactDecode::Partial)
        ));
        assert_eq!(
            decode_first(&records).unwrap(),
            FactDecode::Complete {
                fact: fact.clone(),
                records: 66,
            }
        );
        let mut changed = fact;
        changed.body[0] ^= 1;
        let changed_records = frame_fact(&changed, 1).unwrap();
        assert_eq!(records[0].id, changed_records[0].id);
        assert_ne!(records[0].payload, changed_records[0].payload);
        let mut corrupt = records;
        corrupt[1].payload = changed_records[1].payload.clone();
        assert_eq!(decode_first(&corrupt[..65]), Err(FactFrameError::Invalid));
        assert_eq!(decode_first(&corrupt), Err(FactFrameError::Invalid));
    }

    #[test]
    fn abort_accepts_only_an_exact_incomplete_prefix() {
        let fact = FramedFact {
            key: key(),
            body: vec![b'x'; 200_000],
        };
        let frames = frame_fact(&fact, 7).unwrap();
        let marker = abort_event(&frames[0], 8).unwrap();
        assert!(validate_abort_prefix(&frames[..2], &marker, 7, 8).is_ok());
        let mut changed_piece = frames[..2].to_vec();
        changed_piece[1].payload = Payload::copy_from_slice(b"foreign");
        assert!(validate_abort_prefix(&changed_piece, &marker, 7, 8).is_err());
        let mut changed_marker = marker.clone();
        changed_marker.payload = Payload::copy_from_slice(b"foreign");
        assert!(validate_abort_prefix(&frames[..2], &changed_marker, 7, 8).is_err());
        assert!(validate_abort_prefix(&frames, &marker, 7, frames.len() as u64 + 6).is_err());
    }
}
