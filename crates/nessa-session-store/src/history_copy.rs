use super::snapshot;
use nessa_agent_domain::agent_execution::sessions::{ProviderContext, SessionId};
use nessa_agent_ports::agent_execution::sessions::{
    storage::{SessionSaveGeneration, SessionSaveUnit, SessionStorage, SessionStorageLease},
    CommittedEventData, CommittedEventReader, EventRead, EventReadError, EventReadLimits,
    EventStart, SessionChange, StorageError,
};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;

const PAGE_EVENTS: usize = 256;
pub(super) const PAGE_BYTES: usize = 256 * 1024 * 1024;

/// How far a copy of a session's history goes: how many saved units it holds,
/// and a digest over all of them in order. Two histories with the same mark
/// hold the same units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistoryMark {
    /// Saved units from the beginning.
    pub units: u64,
    /// The digest of those units, chained in order. All zero for none.
    pub digest: [u8; 32],
}
impl HistoryMark {
    /// The mark of the same history with `unit` after it.
    pub fn and(self, unit: &[u8]) -> Self {
        let mut digest = Sha256::new();
        digest.update(b"nessa.history-copy\0");
        digest.update(self.digest);
        digest.update(unit);
        Self {
            units: self.units + 1,
            digest: digest.finalize().into(),
        }
    }
}

/// Some saved units of a history, in order, as another storage takes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryPiece {
    /// What the other storage has to hold already.
    pub after: HistoryMark,
    /// The units that follow, each encoded as a record holds it.
    pub units: Vec<Vec<u8>>,
    /// Whether the history ends here.
    pub last: bool,
}

/// Why a history could not be copied.
#[derive(Debug)]
pub enum HistoryCopyError {
    /// Part of the history cannot be read, so a copy would not be the same.
    Unreadable,
    /// The other storage holds something else than this history's beginning.
    DoesNotFollow,
    /// The storage refused.
    Storage(StorageError),
    /// The history could not be read.
    Read(EventReadError),
}
impl std::fmt::Display for HistoryCopyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable => write!(f, "part of the history cannot be read"),
            Self::DoesNotFollow => write!(f, "the history does not follow from what is there"),
            Self::Storage(error) => write!(f, "{error}"),
            Self::Read(error) => write!(f, "{error}"),
        }
    }
}
impl std::error::Error for HistoryCopyError {}
impl From<StorageError> for HistoryCopyError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}
impl From<EventReadError> for HistoryCopyError {
    fn from(error: EventReadError) -> Self {
        Self::Read(error)
    }
}

/// Reads a session's history unit by unit. It holds the session's writer lease,
/// so nothing is added meanwhile, and it starts no agent.
pub struct HistoryReader {
    _lease: Option<Box<dyn SessionStorageLease>>,
    reader: Option<Box<dyn CommittedEventReader>>,
    mark: HistoryMark,
    open: Option<(u64, Vec<SessionChange>)>,
    ready: VecDeque<Vec<u8>>,
}
impl HistoryReader {
    /// Begin at the start of `id`'s history. A session that is not there has an
    /// empty one. Taking the lease first also ends a save that was cut off just
    /// before its last record, so a copy never misses it.
    ///
    /// # Errors
    /// [`StorageError::Busy`] while an agent or a writer holds the session, and
    /// the storage's own errors.
    pub async fn open(
        storage: &dyn SessionStorage,
        id: SessionId,
    ) -> Result<Self, HistoryCopyError> {
        let lease = storage.open_existing(id.clone()).await?;
        if let Some(lease) = &lease {
            lease.load().await?.into_published(&id)?;
        }
        Self::of_a_held_session(storage, id, lease).await
    }

    async fn of_a_held_session(
        storage: &dyn SessionStorage,
        id: SessionId,
        lease: Option<Box<dyn SessionStorageLease>>,
    ) -> Result<Self, HistoryCopyError> {
        let reader = match storage.events(id, EventStart::Beginning).await {
            Ok(reader) => Some(reader),
            Err(EventReadError::NotFound) => None,
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            _lease: lease,
            reader,
            mark: HistoryMark::default(),
            open: None,
            ready: VecDeque::new(),
        })
    }

    /// How far this reader has come.
    pub fn mark(&self) -> HistoryMark {
        self.mark
    }

    /// Pass over what the other storage holds.
    ///
    /// # Errors
    /// [`HistoryCopyError::DoesNotFollow`] when this history does not begin
    /// with it, or this reader is past it.
    pub async fn skip_to(&mut self, there: HistoryMark) -> Result<(), HistoryCopyError> {
        while self.mark.units < there.units {
            if self.take_unit().await?.is_none() {
                return Err(HistoryCopyError::DoesNotFollow);
            }
        }
        if self.mark == there {
            Ok(())
        } else {
            Err(HistoryCopyError::DoesNotFollow)
        }
    }

    /// Read to the end and say how far that is.
    ///
    /// # Errors
    /// As [`Self::next_piece`].
    pub async fn end(&mut self) -> Result<HistoryMark, HistoryCopyError> {
        while self.take_unit().await?.is_some() {}
        Ok(self.mark)
    }

    /// The next units, up to `max_bytes` of them but at least one while there
    /// are any.
    ///
    /// # Errors
    /// [`HistoryCopyError::Unreadable`] at a record this build cannot read, and
    /// the storage's own errors.
    pub async fn next_piece(&mut self, max_bytes: usize) -> Result<HistoryPiece, HistoryCopyError> {
        let after = self.mark;
        let mut units: Vec<Vec<u8>> = Vec::new();
        let mut bytes = 0;
        loop {
            self.fill().await?;
            let Some(next) = self.ready.front() else {
                return Ok(HistoryPiece {
                    after,
                    units,
                    last: true,
                });
            };
            if !units.is_empty() && bytes + next.len() > max_bytes {
                return Ok(HistoryPiece {
                    after,
                    units,
                    last: false,
                });
            }
            bytes += next.len();
            units.extend(self.take_unit().await?);
        }
    }

    async fn take_unit(&mut self) -> Result<Option<Vec<u8>>, HistoryCopyError> {
        self.fill().await?;
        let unit = self.ready.pop_front();
        if let Some(unit) = &unit {
            self.mark = self.mark.and(unit);
        }
        Ok(unit)
    }

    async fn fill(&mut self) -> Result<(), HistoryCopyError> {
        let limits = EventReadLimits::new(PAGE_EVENTS, PAGE_BYTES)?;
        while self.ready.is_empty() {
            let Some(reader) = &mut self.reader else {
                return Ok(());
            };
            match reader.read(limits).await? {
                EventRead::Preparing => {}
                EventRead::Idle(_) => {
                    self.close_unit()?;
                    self.reader = None;
                }
                EventRead::Page(page) => {
                    for event in page.events() {
                        let CommittedEventData::Change(change) = event.data() else {
                            return Err(HistoryCopyError::Unreadable);
                        };
                        let position = event.cursor().position();
                        if self.open.as_ref().is_some_and(|(at, _)| *at != position) {
                            self.close_unit()?;
                        }
                        self.open
                            .get_or_insert_with(|| (position, Vec::new()))
                            .1
                            .push(change.clone());
                    }
                }
            }
        }
        Ok(())
    }

    fn close_unit(&mut self) -> Result<(), HistoryCopyError> {
        if let Some((_, changes)) = self.open.take() {
            self.ready
                .push_back(snapshot::encode_semantic_batch(&changes)?);
        }
        Ok(())
    }
}

/// Adds pieces of another storage's history to this one, under the session's
/// writer lease.
pub struct HistoryWriter {
    lease: Box<dyn SessionStorageLease>,
    binding: SessionSaveGeneration,
    context: ProviderContext,
    mark: HistoryMark,
}
impl HistoryWriter {
    /// Take the writer lease of `id` and find out how far its history goes.
    ///
    /// # Errors
    /// [`StorageError::Busy`] while an agent or another writer holds the
    /// session, and [`HistoryCopyError::Unreadable`] when what is here cannot
    /// be read.
    pub async fn open(
        storage: &dyn SessionStorage,
        id: SessionId,
    ) -> Result<Self, HistoryCopyError> {
        let lease = storage.open(id.clone()).await?;
        let (saved, binding) = lease.load().await?.into_published(&id)?;
        let mark = HistoryReader::of_a_held_session(storage, id, None)
            .await?
            .end()
            .await?;
        Ok(Self {
            lease,
            binding,
            context: saved.map_or(ProviderContext::Absent, |saved| saved.provider_context),
            mark,
        })
    }

    /// How far the history here goes.
    pub fn mark(&self) -> HistoryMark {
        self.mark
    }

    /// Add `piece`. Every unit is checked as one that an agent saved here, and
    /// either all of them are kept or none. An empty piece only checks that the
    /// two histories agree.
    ///
    /// # Errors
    /// [`HistoryCopyError::DoesNotFollow`] when `piece` does not begin where
    /// this history ends, and the storage's refusal of a unit.
    pub async fn add(&mut self, piece: &HistoryPiece) -> Result<HistoryMark, HistoryCopyError> {
        if piece.after != self.mark {
            return Err(HistoryCopyError::DoesNotFollow);
        }
        let mut mark = self.mark;
        let mut context = self.context.clone();
        let mut units = Vec::with_capacity(piece.units.len());
        for bytes in &piece.units {
            let changes = snapshot::decode_semantic_batch(bytes, &context)?;
            if snapshot::encode_semantic_batch(&changes)? != *bytes {
                return Err(HistoryCopyError::Unreadable);
            }
            for change in &changes {
                if let SessionChange::Opened { context: next, .. }
                | SessionChange::ProviderContext { after: next, .. } = change
                {
                    context = next.clone();
                }
            }
            mark = mark.and(bytes);
            units.push(SessionSaveUnit::new(changes)?);
        }
        if units.is_empty() {
            return Ok(mark);
        }
        let receipt = self.lease.save_changes(self.binding.clone(), units).await?;
        self.binding = receipt.next().clone();
        self.context = context;
        self.mark = mark;
        Ok(mark)
    }
}
