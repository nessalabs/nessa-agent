//! Reads, commits and ends semantic facts through an event stream.
//! `nessa-session-records` owns what the physical records of one fact say. This
//! module owns their order in the stream: it reads whole facts a page at a
//! time, appends the missing records of one, and ends an attempt left partial.

use event_stream::{Cursor, EventReader, EventRuntime, NewEvent, PageLimits, Record, StreamKey};
use nessa_agent_engine::agent_execution::sessions::records::FactKey;
use nessa_session_records::stream_fact::{
    abort_event, decode_first, frame_fact, is_abort, parse_start, validate_abort_prefix,
    FactDecode, FactFrameError, FramedFact,
};
use std::{collections::VecDeque, sync::Arc};

const PAGE: PageLimits = PageLimits {
    max_records: 16,
    max_bytes: 1024 * 1024,
};

#[derive(Debug)]
pub(crate) enum FactCommitError {
    Frame(FactFrameError),
    Stream(event_stream::Error),
    Conflict,
    InvalidStream,
}

impl From<event_stream::Error> for FactCommitError {
    fn from(value: event_stream::Error) -> Self {
        Self::Stream(value)
    }
}

impl std::fmt::Display for FactCommitError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Frame(error) => write!(formatter, "invalid fact frame: {error:?}"),
            Self::Stream(error) => write!(formatter, "record stream: {error}"),
            Self::Conflict => formatter.write_str("fact conflicts with committed record"),
            Self::InvalidStream => formatter.write_str("record stream returned invalid evidence"),
        }
    }
}

impl std::error::Error for FactCommitError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FactRead {
    Absent,
    Partial,
    Aborted {
        cursor: Cursor,
        key: FactKey,
        digest: [u8; 32],
    },
    Complete {
        fact: FramedFact,
        cursor: Cursor,
    },
}

/// Read one complete logical fact after `after`, or report an unfinished tail.
/// This stops at the first fact seal even when the page also contains later facts.
pub(crate) async fn read_next_fact(
    reader: &dyn EventReader,
    stream: &StreamKey,
    after: &Cursor,
) -> Result<FactRead, FactCommitError> {
    FactScanner::start(reader, stream, after, PAGE)
        .await?
        .next(reader, after)
        .await
}

/// Reads the facts of a stream one after another, up to a tail captured
/// before it starts, a page of records at a time. Records read past one fact
/// are kept for the next, so a whole history is read once, in pages: read
/// fact by fact, each fact would cost a bound and a page of its own, and a
/// long history as many store round trips as it has facts (#1006).
///
/// It holds only for a stream nothing appends to while it reads, as one
/// open's replay under its writer reservation; a caller that changes the
/// stream (an abort of a partial fact) starts a new one.
pub(crate) struct FactScanner {
    stream: StreamKey,
    through: Cursor,
    page: PageLimits,
    /// Records read and not yet taken, in order, from just after `taken`.
    buffered: VecDeque<Arc<Record>>,
    taken: Cursor,
}
impl FactScanner {
    async fn start(
        reader: &dyn EventReader,
        stream: &StreamKey,
        after: &Cursor,
        page: PageLimits,
    ) -> Result<Self, FactCommitError> {
        let bounds = reader.bounds(stream).await?;
        if after.stream != *stream
            || bounds.floor.stream != *stream
            || after.offset < bounds.floor.offset
            || after.offset > bounds.tail.offset
        {
            return Err(FactCommitError::InvalidStream);
        }
        Self::up_to(stream, &bounds.tail, page)
    }
    /// A scanner for `stream` that reads no record past `through`, a bound
    /// the caller has just read and checked, in pages of `page`.
    pub(crate) fn up_to(
        stream: &StreamKey,
        through: &Cursor,
        page: PageLimits,
    ) -> Result<Self, FactCommitError> {
        if through.stream != *stream {
            return Err(FactCommitError::InvalidStream);
        }
        Ok(Self {
            stream: stream.clone(),
            through: through.clone(),
            page,
            buffered: VecDeque::new(),
            taken: through.clone(),
        })
    }
    /// The record just after `cursor`: from what was read already when it
    /// follows on from there, else from the store.
    async fn record_after(
        &mut self,
        reader: &dyn EventReader,
        cursor: &Cursor,
    ) -> Result<Arc<Record>, FactCommitError> {
        if self.taken != *cursor {
            self.buffered.clear();
            self.taken = cursor.clone();
        }
        if self.buffered.is_empty() {
            let page = reader
                .read_after(cursor, self.page, Some(&self.through))
                .await?;
            self.buffered.extend(page.records);
        }
        let record = self
            .buffered
            .pop_front()
            .ok_or(FactCommitError::InvalidStream)?;
        if record.cursor.stream != self.stream || record.cursor.offset != cursor.offset + 1 {
            return Err(FactCommitError::InvalidStream);
        }
        self.taken = record.cursor.clone();
        Ok(record)
    }
    /// One complete logical fact after `after`, or an unfinished tail. Stops
    /// at the first fact seal; what was read past it is kept for the next.
    pub(crate) async fn next(
        &mut self,
        reader: &dyn EventReader,
        after: &Cursor,
    ) -> Result<FactRead, FactCommitError> {
        if after.stream != self.stream || after.offset > self.through.offset {
            return Err(FactCommitError::InvalidStream);
        }
        if after.offset == self.through.offset {
            return Ok(FactRead::Absent);
        }
        let mut cursor = after.clone();
        let mut expected_count = None;
        let mut events = Vec::new();
        while cursor.offset < self.through.offset {
            let record = self.record_after(reader, &cursor).await?;
            if expected_count.is_none() {
                let start = parse_start(&record.event).map_err(FactCommitError::Frame)?;
                if start.attempt_start != record.cursor.offset {
                    return Err(FactCommitError::InvalidStream);
                }
                expected_count = Some(start.inline.map_or(start.count as usize + 2, |_| 1));
            }
            if is_abort(&record.event) {
                validate_abort_prefix(&events, &record.event, after.offset + 1, cursor.offset)
                    .map_err(FactCommitError::Frame)?;
                return Ok(FactRead::Aborted {
                    cursor: record.cursor.clone(),
                    key: parse_start(&events[0]).map_err(FactCommitError::Frame)?.key,
                    digest: parse_start(&events[0])
                        .map_err(FactCommitError::Frame)?
                        .digest,
                });
            }
            events.push(record.event.clone());
            cursor = record.cursor.clone();
            if events.len() == expected_count.expect("parsed start") {
                let FactDecode::Complete { fact, records } =
                    decode_first(&events).map_err(FactCommitError::Frame)?
                else {
                    return Err(FactCommitError::InvalidStream);
                };
                if records != events.len() {
                    return Err(FactCommitError::InvalidStream);
                }
                return Ok(FactRead::Complete { fact, cursor });
            }
        }
        if !matches!(
            decode_first(&events).map_err(FactCommitError::Frame)?,
            FactDecode::Partial
        ) {
            return Err(FactCommitError::InvalidStream);
        }
        Ok(FactRead::Partial)
    }
}

/// End a fully validated incomplete physical attempt after exclusive reopen.
/// A retry after a lost abort acknowledgement observes the exact terminal marker.
pub(crate) async fn abort_partial_fact<R: EventRuntime>(
    runtime: &R,
    stream: &StreamKey,
    after: &Cursor,
) -> Result<Cursor, FactCommitError> {
    let bounds = runtime.bounds(stream).await?;
    if bounds.floor.offset > after.offset || bounds.tail.offset <= after.offset {
        return Err(FactCommitError::InvalidStream);
    }
    let mut cursor = after.clone();
    let mut prefix = Vec::new();
    while cursor.offset < bounds.tail.offset {
        let page = runtime
            .read_after(&cursor, PAGE, Some(&bounds.tail))
            .await?;
        if page.records.is_empty() {
            return Err(FactCommitError::InvalidStream);
        }
        for record in page.records {
            if record.cursor.offset != cursor.offset + 1 || record.cursor.stream != *stream {
                return Err(FactCommitError::InvalidStream);
            }
            cursor = record.cursor.clone();
            prefix.push(record.event.clone());
        }
    }
    let start = prefix.first().ok_or(FactCommitError::InvalidStream)?;
    let marker = abort_event(start, cursor.offset).map_err(FactCommitError::Frame)?;
    validate_abort_prefix(&prefix, &marker, after.offset + 1, cursor.offset)
        .map_err(FactCommitError::Frame)?;
    let receipt = runtime.append(stream, marker.clone()).await?;
    if receipt.record.event != marker
        || receipt.record.cursor.stream != *stream
        || receipt.record.cursor.offset != cursor.offset + 1
    {
        return Err(FactCommitError::InvalidStream);
    }
    match read_next_fact(runtime, stream, after).await? {
        FactRead::Aborted {
            cursor: verified, ..
        } if verified == receipt.record.cursor => Ok(verified),
        _ => Err(FactCommitError::InvalidStream),
    }
}

async fn matching_suffix(
    reader: &dyn EventReader,
    stream: &StreamKey,
    after: &Cursor,
    expected: &[NewEvent],
) -> Result<(usize, Cursor), FactCommitError> {
    let bounds = reader.bounds(stream).await?;
    if after.stream != *stream
        || bounds.floor.stream != *stream
        || bounds.tail.stream != *stream
        || after.offset < bounds.floor.offset
        || after.offset > bounds.tail.offset
    {
        return Err(FactCommitError::InvalidStream);
    }
    let mut cursor = after.clone();
    let mut matched = 0;
    while cursor.offset < bounds.tail.offset {
        let page = reader.read_after(&cursor, PAGE, Some(&bounds.tail)).await?;
        if page.records.is_empty() {
            return Err(FactCommitError::InvalidStream);
        }
        for record in page.records {
            let wanted = expected.get(matched).ok_or(FactCommitError::Conflict)?;
            if record.cursor.stream != *stream
                || record.cursor.offset != cursor.offset + 1
                || record.event != *wanted
            {
                return Err(FactCommitError::Conflict);
            }
            cursor = record.cursor.clone();
            matched += 1;
            if matched == expected.len() {
                return Ok((matched, cursor));
            }
        }
    }
    Ok((matched, cursor))
}

/// Confirm one logical fact after its previous committed cursor. An uncertain
/// append is retried by reading the same physical IDs and exact bytes first.
/// A complete fact can be recovered even when later records follow it.
pub(crate) async fn commit_fact<R: EventRuntime>(
    runtime: &R,
    stream: &StreamKey,
    after: &Cursor,
    fact: &FramedFact,
) -> Result<Cursor, FactCommitError> {
    let expected = frame_fact(fact, after.offset + 1).map_err(FactCommitError::Frame)?;
    commit_expected(runtime, stream, after, &expected).await
}

/// Append an already framed fact. A caller that framed several facts for one
/// batch passes each fact's slice so the bytes are not framed twice.
pub(crate) async fn commit_expected<R: EventRuntime>(
    runtime: &R,
    stream: &StreamKey,
    after: &Cursor,
    expected: &[NewEvent],
) -> Result<Cursor, FactCommitError> {
    let (matched, mut cursor) = matching_suffix(runtime, stream, after, expected).await?;
    if matched == expected.len() {
        return Ok(cursor);
    }
    for event in expected.iter().skip(matched) {
        let receipt = runtime.append(stream, event.clone()).await?;
        if receipt.record.event != *event
            || receipt.record.cursor.stream != *stream
            || receipt.record.cursor.offset != cursor.offset + 1
        {
            return Err(FactCommitError::InvalidStream);
        }
        cursor = receipt.record.cursor.clone();
    }
    // Each receipt above named this exact event at the next offset, so the
    // suffix is the expected one without reading it back.
    Ok(cursor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use event_stream::{
        infrastructure::{SqliteFailureInjection, SqliteOptions, SqliteStore},
        Bounds, EventConfig, EventSink, Page, PersistenceProfile, Runtime, RuntimeConfig, StreamId,
    };
    use nessa_agent_engine::agent_execution::sessions::records::FactKind;
    use std::future::Future;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    use tokio::sync::Mutex;

    fn key() -> FactKey {
        FactKey::new(FactKind::SaveUnit, None, 0).unwrap()
    }

    #[tokio::test]
    async fn an_abort_is_a_physical_terminal_and_the_same_logical_key_can_start_again() {
        let directory = tempfile::tempdir().unwrap();
        let options = SqliteOptions::new(directory.path().join("abort.sqlite3"));
        let config = RuntimeConfig {
            events: EventConfig {
                max_bytes: 1024 * 1024,
                minimum_persistence: PersistenceProfile::ProcessRestart,
            },
            ..RuntimeConfig::default()
        };
        let runtime = Runtime::<SqliteStore>::open(options, config).await.unwrap();
        let stream = runtime
            .create_stream(&StreamId::new("conversation").unwrap())
            .await
            .unwrap();
        let start = Cursor::new(stream.clone(), 0);
        let abandoned = FramedFact {
            key: key(),
            body: vec![b'x'; 200_000],
        };
        let frames = frame_fact(&abandoned, 1).unwrap();
        runtime.append(&stream, frames[0].clone()).await.unwrap();
        runtime.append(&stream, frames[1].clone()).await.unwrap();
        assert!(matches!(
            read_next_fact(&runtime, &stream, &start).await.unwrap(),
            FactRead::Partial
        ));
        let aborted = abort_partial_fact(&runtime, &stream, &start).await.unwrap();
        assert_eq!(aborted.offset, 3);
        assert!(matches!(
            read_next_fact(&runtime, &stream, &start).await.unwrap(),
            FactRead::Aborted { cursor, .. } if cursor == aborted
        ));
        let replacement = FramedFact {
            key: key(),
            body: vec![b'y'; 200_000],
        };
        let replacement_frames = frame_fact(&replacement, aborted.offset + 1).unwrap();
        assert_ne!(frames[0].id, replacement_frames[0].id);
        let committed = commit_fact(&runtime, &stream, &aborted, &replacement)
            .await
            .unwrap();
        assert!(matches!(
            read_next_fact(&runtime, &stream, &aborted).await.unwrap(),
            FactRead::Complete { fact, cursor } if fact == replacement && cursor == committed
        ));
        runtime.append(&stream, frames[2].clone()).await.unwrap();
        assert!(matches!(
            read_next_fact(&runtime, &stream, &committed).await,
            Err(FactCommitError::Frame(_))
        ));
        assert!(
            runtime
                .shutdown(Duration::from_secs(5))
                .await
                .unwrap()
                .closed
        );
    }

    #[tokio::test]
    async fn all_pieces_with_changed_bytes_and_no_seal_refuse_abort() {
        let directory = tempfile::tempdir().unwrap();
        let options = SqliteOptions::new(directory.path().join("corrupt-tail.sqlite3"));
        let config = RuntimeConfig {
            events: EventConfig {
                max_bytes: 1024 * 1024,
                minimum_persistence: PersistenceProfile::ProcessRestart,
            },
            ..RuntimeConfig::default()
        };
        let runtime = Runtime::<SqliteStore>::open(options, config).await.unwrap();
        let stream = runtime
            .create_stream(&StreamId::new("conversation").unwrap())
            .await
            .unwrap();
        let start = Cursor::new(stream.clone(), 0);
        let fact = FramedFact {
            key: key(),
            body: vec![b'x'; 200_000],
        };
        let frames = frame_fact(&fact, 1).unwrap();
        let mut changed = fact.clone();
        changed.body[0] = b'y';
        let changed_frames = frame_fact(&changed, 1).unwrap();
        for (index, frame) in frames.iter().enumerate().take(frames.len() - 1) {
            let mut frame = frame.clone();
            if index == 1 {
                frame.payload = changed_frames[1].payload.clone();
            }
            runtime.append(&stream, frame).await.unwrap();
        }
        assert!(matches!(
            read_next_fact(&runtime, &stream, &start).await,
            Err(FactCommitError::Frame(FactFrameError::Invalid))
        ));
        assert!(matches!(
            abort_partial_fact(&runtime, &stream, &start).await,
            Err(FactCommitError::Frame(FactFrameError::Invalid))
        ));
        assert_eq!(
            runtime.bounds(&stream).await.unwrap().tail.offset,
            (frames.len() - 1) as u64
        );
        assert!(
            runtime
                .shutdown(Duration::from_secs(5))
                .await
                .unwrap()
                .closed
        );
    }

    #[tokio::test]
    async fn sqlite_restart_resumes_a_partial_fact_and_recovers_its_original_cursor() {
        let directory = tempfile::tempdir().unwrap();
        let options = SqliteOptions::new(directory.path().join("facts.sqlite3"));
        let config = RuntimeConfig {
            events: EventConfig {
                max_bytes: 1024 * 1024,
                minimum_persistence: PersistenceProfile::ProcessRestart,
            },
            ..RuntimeConfig::default()
        };
        let stream_id = StreamId::new("conversation").unwrap();
        let runtime = Runtime::<SqliteStore>::open(options.clone(), config.clone())
            .await
            .unwrap();
        let stream = runtime.create_stream(&stream_id).await.unwrap();
        let start = Cursor::new(stream.clone(), 0);
        let fact = FramedFact {
            key: key(),
            body: serde_json::to_vec(&"x".repeat(4 * 1024 * 1024)).unwrap(),
        };
        let records = frame_fact(&fact, 1).unwrap();
        assert!(records.len() > 2);
        runtime.append(&stream, records[0].clone()).await.unwrap();
        runtime.append(&stream, records[1].clone()).await.unwrap();
        let mut changed = fact.clone();
        changed.body[1] ^= 1;
        assert!(matches!(
            commit_fact(&runtime, &stream, &start, &changed).await,
            Err(FactCommitError::Conflict)
        ));
        let report = runtime.shutdown(Duration::from_secs(5)).await.unwrap();
        assert!(report.closed);

        let reopened = Runtime::<SqliteStore>::open(options, config).await.unwrap();
        let same_stream = reopened.create_stream(&stream_id).await.unwrap();
        assert_eq!(same_stream, stream);
        let committed = commit_fact(&reopened, &stream, &start, &fact)
            .await
            .unwrap();
        assert_eq!(committed.offset, records.len() as u64);
        assert_eq!(
            commit_fact(&reopened, &stream, &start, &fact)
                .await
                .unwrap(),
            committed
        );
        let report = reopened.shutdown(Duration::from_secs(5)).await.unwrap();
        assert!(report.closed);
    }

    #[tokio::test]
    async fn sqlite_store_reconciles_lost_append_reply_without_a_second_record() {
        let directory = tempfile::tempdir().unwrap();
        let mut options = SqliteOptions::new(directory.path().join("lost-reply.sqlite3"));
        options.failure_injection = Some(SqliteFailureInjection::AfterCommitAcknowledgementLost);
        let config = RuntimeConfig {
            events: EventConfig {
                max_bytes: 1024 * 1024,
                minimum_persistence: PersistenceProfile::ProcessRestart,
            },
            ..RuntimeConfig::default()
        };
        let runtime = Runtime::<SqliteStore>::open(options, config).await.unwrap();
        let stream = runtime
            .create_stream(&StreamId::new("conversation").unwrap())
            .await
            .unwrap();
        let start = Cursor::new(stream.clone(), 0);
        let fact = FramedFact {
            key: key(),
            body: br#"{"input":"hello"}"#.to_vec(),
        };
        let first = commit_fact(&runtime, &stream, &start, &fact).await.unwrap();
        let receipt = commit_fact(&runtime, &stream, &start, &fact).await.unwrap();
        assert_eq!(first, receipt);
        assert_eq!(receipt.offset, 1);
        assert_eq!(runtime.bounds(&stream).await.unwrap().tail.offset, 1);
        let report = runtime.shutdown(Duration::from_secs(5)).await.unwrap();
        assert!(report.closed);
    }

    #[tokio::test]
    async fn read_stops_at_each_seal_and_keeps_an_unsealed_tail_invisible() {
        let directory = tempfile::tempdir().unwrap();
        let options = SqliteOptions::new(directory.path().join("read.sqlite3"));
        let config = RuntimeConfig {
            events: EventConfig {
                max_bytes: 1024 * 1024,
                minimum_persistence: PersistenceProfile::ProcessRestart,
            },
            ..RuntimeConfig::default()
        };
        let runtime = Runtime::<SqliteStore>::open(options, config).await.unwrap();
        let stream = runtime
            .create_stream(&StreamId::new("conversation").unwrap())
            .await
            .unwrap();
        let start = Cursor::new(stream.clone(), 0);
        let first = FramedFact {
            key: key(),
            body: br#"{"input":"one"}"#.to_vec(),
        };
        let second = FramedFact {
            key: FactKey::new(FactKind::SaveUnit, None, 1).unwrap(),
            body: vec![b'x'; 2 * 1024 * 1024],
        };
        let first_end = commit_fact(&runtime, &stream, &start, &first)
            .await
            .unwrap();
        let second_records = frame_fact(&second, first_end.offset + 1).unwrap();
        for event in second_records.iter().take(second_records.len() - 1) {
            runtime.append(&stream, event.clone()).await.unwrap();
        }
        assert_eq!(
            read_next_fact(&runtime, &stream, &start).await.unwrap(),
            FactRead::Complete {
                fact: first,
                cursor: first_end.clone(),
            }
        );
        assert_eq!(
            read_next_fact(&runtime, &stream, &first_end).await.unwrap(),
            FactRead::Partial
        );
        runtime
            .append(&stream, second_records.last().unwrap().clone())
            .await
            .unwrap();
        let FactRead::Complete { fact, cursor } =
            read_next_fact(&runtime, &stream, &first_end).await.unwrap()
        else {
            panic!("sealed fact was not visible");
        };
        assert_eq!(fact, second);
        assert_eq!(
            read_next_fact(&runtime, &stream, &cursor).await.unwrap(),
            FactRead::Absent
        );
        assert!(
            runtime
                .shutdown(Duration::from_secs(5))
                .await
                .unwrap()
                .closed
        );
    }

    /// Counts the store calls a reader makes.
    struct Counted<'a> {
        runtime: &'a Runtime<SqliteStore>,
        calls: AtomicUsize,
    }
    #[async_trait]
    impl EventReader for Counted<'_> {
        async fn create_stream(&self, id: &StreamId) -> event_stream::Result<StreamKey> {
            self.runtime.create_stream(id).await
        }
        async fn find_stream(&self, id: &StreamId) -> event_stream::Result<Option<StreamKey>> {
            self.runtime.find_stream(id).await
        }
        async fn bounds(&self, stream: &StreamKey) -> event_stream::Result<Bounds> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.runtime.bounds(stream).await
        }
        async fn read_after(
            &self,
            after: &Cursor,
            limits: PageLimits,
            through: Option<&Cursor>,
        ) -> event_stream::Result<Page> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.runtime.read_after(after, limits, through).await
        }
    }

    /// Every fact of `stream` after its start, read by `read`, as what each
    /// was and where it ended.
    async fn every_fact<F, R>(
        stream: &StreamKey,
        mut read: F,
    ) -> Vec<(FactKey, Option<FramedFact>, Cursor)>
    where
        F: FnMut(Cursor) -> R,
        R: Future<Output = FactRead>,
    {
        let mut found = Vec::new();
        let mut at = Cursor::new(stream.clone(), 0);
        loop {
            match read(at.clone()).await {
                FactRead::Absent => return found,
                FactRead::Complete { fact, cursor } => {
                    found.push((fact.key.clone(), Some(fact), cursor.clone()));
                    at = cursor;
                }
                FactRead::Aborted { cursor, key, .. } => {
                    found.push((key, None, cursor.clone()));
                    at = cursor;
                }
                FactRead::Partial => panic!("nothing is left unfinished"),
            }
        }
    }

    #[tokio::test]
    async fn a_replay_reads_a_long_history_once_in_pages_and_finds_what_fact_by_fact_reads_find() {
        let directory = tempfile::tempdir().unwrap();
        let options = SqliteOptions::new(directory.path().join("scan.sqlite3"));
        let config = RuntimeConfig {
            events: EventConfig {
                max_bytes: 1024 * 1024,
                minimum_persistence: PersistenceProfile::ProcessRestart,
            },
            ..RuntimeConfig::default()
        };
        let page = config.reads.page;
        let runtime = Runtime::<SqliteStore>::open(options, config).await.unwrap();
        let stream = runtime
            .create_stream(&StreamId::new("conversation").unwrap())
            .await
            .unwrap();
        // A history as long as a busy conversation's, with each kind of
        // physical fact in it, placed so pages end inside facts: one framed
        // over records that cross a page's record count, one larger than a
        // page's bytes, an attempt aborted partway, and inline facts around
        // them.
        let mut cursor = Cursor::new(stream.clone(), 0);
        let mut ordinal = 0;
        let mut commit = async |cursor: &Cursor, body: Vec<u8>| {
            let fact = FramedFact {
                key: FactKey::new(FactKind::SaveUnit, None, ordinal).unwrap(),
                body,
            };
            ordinal += 1;
            commit_fact(&runtime, &stream, cursor, &fact).await.unwrap()
        };
        for turn in 0..250 {
            cursor = commit(
                &cursor,
                format!(r#"{{"input":"turn {turn}"}}"#).into_bytes(),
            )
            .await;
        }
        let crossing = cursor.offset;
        cursor = commit(&cursor, vec![b'x'; 300_000]).await;
        assert!(crossing < page.max_records as u64 && cursor.offset > page.max_records as u64);
        for turn in 250..1_000 {
            cursor = commit(
                &cursor,
                format!(r#"{{"input":"turn {turn}"}}"#).into_bytes(),
            )
            .await;
        }
        cursor = commit(&cursor, vec![b'z'; 3 * page.max_bytes / 2]).await;
        let cut = FramedFact {
            key: FactKey::new(FactKind::SaveUnit, None, 2_000).unwrap(),
            body: vec![b'y'; 200_000],
        };
        let frames = frame_fact(&cut, cursor.offset + 1).unwrap();
        for event in frames.iter().take(2) {
            runtime.append(&stream, event.clone()).await.unwrap();
        }
        let abort_from = cursor.clone();
        cursor = abort_partial_fact(&runtime, &stream, &abort_from)
            .await
            .unwrap();
        let tail = commit(&cursor, br#"{"done":true}"#.to_vec()).await;

        // Fact by fact. That read now uses the scanner too, one fact per
        // scanner; the earlier tests of `read_next_fact` hold it to the
        // physical format on their own.
        let (reader, key) = (&runtime, &stream);
        let expected = every_fact(&stream, |at| async move {
            read_next_fact(reader, key, &at).await.unwrap()
        })
        .await;
        assert_eq!(expected.len(), 1_004);
        assert_eq!(expected.last().unwrap().2, tail);

        let counted = Counted {
            runtime: &runtime,
            calls: AtomicUsize::new(0),
        };
        let scanner = Mutex::new(FactScanner::up_to(&stream, &tail, page).unwrap());
        let found = every_fact(&stream, |at| {
            let (counted, scanner) = (&counted, &scanner);
            async move { scanner.lock().await.next(counted, &at).await.unwrap() }
        })
        .await;
        assert_eq!(found, expected);
        // Pages of the store's size, and one more for each page its bytes
        // cut short; fact by fact this was a bound and a page for each of
        // the 1,004 facts.
        let pages = tail.offset.div_ceil(page.max_records as u64) as usize;
        let calls = counted.calls.load(Ordering::SeqCst);
        assert!(calls <= pages + 4, "{calls} store calls for {pages} pages");
    }
}
