//! Command control records on the existing SQLite runtime: one small stream
//! per principal request, so requests never wait on each other.
use super::{
    record::{store_error, RecordStorage, Reservation},
    save_batch::RecordRuntime,
    MAX_STORED_RECORD_BYTES,
};
use crate::application::agent_execution::{
    commands::{
        CreationBinding, CreationFuture, CreationReceipt, CreationStage, CreationStorage,
        CreationStorageError, CreationStorageLease, CreationTaskFault, MutationBinding,
        MutationOperation, MutationOutcome, MutationReceipt, MutationStage,
    },
    permissions::ActionContext,
    sessions::StorageError,
};
use crate::domain::agent_execution::{executions::ExecutionId, sessions::SessionId};
use event_stream::{
    Cursor, EventId, EventReader, EventSink, LifecycleAction, LifecycleOperationId,
    LifecycleRequest, NewEvent, PageLimits, Payload, SchemaId, SchemaRef, StreamId, StreamKey,
};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::Mutex;

pub(super) const CONTROL_STREAM_PREFIX: &str = "nessa:commands:";
const SCHEMA: &str = "nessa.creation";
const COMMAND_SCHEMA: &str = "nessa.command";
/// A request's whole history: accepted, attempted, then its end.
const MAX_REQUEST_EVENTS: u64 = 3;
const MAX_RECORD_BYTES: usize = 3 * ActionContext::MAX_IDENTITY_BYTES + SessionId::MAX_BYTES + 48;
const MAX_COMMAND_BYTES: usize =
    3 * ActionContext::MAX_IDENTITY_BYTES + SessionId::MAX_BYTES + ExecutionId::MAX_BYTES + 64;
const PAGE: PageLimits = PageLimits {
    max_records: 64,
    // The shared runtime requires each page to accommodate its event envelope,
    // even when this command schema's own records are much smaller.
    max_bytes: MAX_STORED_RECORD_BYTES,
};

struct Control {
    inner: Arc<ControlInner>,
}
enum Held {
    Creation(CreationReceipt),
    Mutation(MutationReceipt),
}
enum Slot {
    Missing,
    Empty(StreamKey),
    Written(StreamKey),
}

struct ControlInner {
    _reservation: Reservation,
    runtime: RecordRuntime,
    id: StreamId,
    /// The request's stream. Commands are listed in catalog order, which is
    /// the order stream lifetimes began, so a lifetime begins only at the
    /// request's first save and under `admissions` together with that save's
    /// commit: catalog order is then first-commit order. An open alone admits
    /// nothing. Guarded with `receipts`, which every save holds.
    stream: Mutex<Slot>,
    admissions: Arc<Mutex<()>>,
    principal: String,
    request: String,
    receipts: Mutex<HashMap<String, Held>>,
    writable: bool,
}
/// The control stream holding one principal request's history. The principal's
/// length goes first, so no two (principal, request) pairs share a stream.
pub(super) fn control_stream_id(principal: &str, request: &str) -> String {
    let mut digest = Sha256::new();
    digest.update((principal.len() as u64).to_be_bytes());
    digest.update(principal.as_bytes());
    digest.update(request.as_bytes());
    format!("{CONTROL_STREAM_PREFIX}{:x}", digest.finalize())
}
impl RecordStorage {
    fn observed_commands<T: Send + 'static>(
        &self,
        principal: String,
        project: fn(Held) -> Option<T>,
    ) -> CreationFuture<'_, Vec<T>> {
        Box::pin(async move {
            ActionContext::new(&principal, "control", "observe")
                .map_err(|_| corrupt("invalid command principal"))?;
            let runtime = self.runtime().await?;
            read_commands(runtime, Some(&principal), project)
                .await
                .map_err(Into::into)
        })
    }
}
impl CreationStorage for RecordStorage {
    fn creations(&self, principal: String) -> CreationFuture<'_, Vec<CreationReceipt>> {
        self.observed_commands(principal, |held| match held {
            Held::Creation(receipt) => Some(receipt),
            Held::Mutation(_) => None,
        })
    }
    fn mutations(&self, principal: String) -> CreationFuture<'_, Vec<MutationReceipt>> {
        self.observed_commands(principal, |held| match held {
            Held::Mutation(receipt) => Some(receipt),
            Held::Creation(_) => None,
        })
    }
    fn observed_mutations(&self) -> CreationFuture<'_, Vec<MutationReceipt>> {
        Box::pin(async move {
            let runtime = self.runtime().await?;
            read_commands(runtime, None, |held| match held {
                Held::Mutation(receipt) => Some(receipt),
                Held::Creation(_) => None,
            })
            .await
            .map_err(Into::into)
        })
    }
    fn open_creation(
        &self,
        principal: String,
        request: String,
        create: bool,
    ) -> CreationFuture<'_, Option<Arc<dyn CreationStorageLease>>> {
        Box::pin(async move {
            // Validate identity before hashing it or retaining caller capacity.
            let actor = ActionContext::new(&principal, "control", &request)
                .map_err(|_| corrupt("invalid command identity"))?;
            let principal = actor.principal_id().to_owned();
            let request = actor.request_id().to_owned();
            let id = control_stream_id(&principal, &request);
            let reservation = Reservation::acquire(self.owner.clone(), &id)?;
            let admissions = self.admissions.clone();
            let runtime = self.runtime().await?.clone();
            tokio::spawn(async move {
                let id = StreamId::new(&id).map_err(|_| corrupt("invalid control stream ID"))?;
                let stream = runtime.find_stream(&id).await.map_err(store_error)?;
                if stream.is_none() && !create {
                    return Ok::<_, CreationStorageError>(None);
                }
                let receipts = match &stream {
                    Some(stream) => {
                        replay(&runtime, stream, Some(&principal), Some(&request)).await?
                    }
                    None => HashMap::new(),
                };
                let slot = match stream {
                    None => Slot::Missing,
                    Some(stream)
                        if runtime
                            .bounds(&stream)
                            .await
                            .map_err(store_error)?
                            .tail
                            .offset
                            == 0 =>
                    {
                        Slot::Empty(stream)
                    }
                    Some(stream) => Slot::Written(stream),
                };
                Ok(Some(Arc::new(Control {
                    inner: Arc::new(ControlInner {
                        _reservation: reservation,
                        runtime,
                        id,
                        stream: Mutex::new(slot),
                        admissions,
                        principal,
                        request,
                        receipts: Mutex::new(receipts),
                        writable: create,
                    }),
                }) as Arc<dyn CreationStorageLease>))
            })
            .await
            .map_err(|error| {
                CreationStorageError::TaskFault(CreationTaskFault::from_join_error(error))
            })?
        })
    }
}

/// Most command streams one catalog page lists.
const LISTING_PAGE: usize = 256;

// Every command stream, in the order its request was first saved (streams are
// made at the first save), read through the store's own catalog: no private table is read, so the same code runs on
// SQLite and on the shared Postgres store (ADR 1705).
async fn read_commands<T>(
    runtime: &RecordRuntime,
    principal: Option<&str>,
    project: fn(Held) -> Option<T>,
) -> Result<Vec<T>, StorageError> {
    let mut result = Vec::new();
    let mut after = 0;
    loop {
        let page = runtime
            .streams(CONTROL_STREAM_PREFIX, after, LISTING_PAGE)
            .await
            .map_err(store_error)?;
        for listing in &page.streams {
            after = listing.position;
            let mut held = replay(runtime, &listing.stream, None, None).await?;
            for receipt in held.values() {
                let actor = match receipt {
                    Held::Creation(receipt) => receipt.binding().actor(),
                    Held::Mutation(receipt) => receipt.binding().actor(),
                };
                if listing.stream.id.as_str()
                    != control_stream_id(actor.principal_id(), actor.request_id())
                {
                    return Err(corrupt("command observation identity disagrees"));
                }
            }
            collect_commands(&mut held, principal, &mut result, project);
        }
        if page.complete {
            return Ok(result);
        }
    }
}

fn collect_commands<T>(
    held: &mut HashMap<String, Held>,
    principal: Option<&str>,
    result: &mut Vec<T>,
    project: fn(Held) -> Option<T>,
) {
    for (_, receipt) in held.drain() {
        let actor = match &receipt {
            Held::Creation(receipt) => receipt.binding().actor(),
            Held::Mutation(receipt) => receipt.binding().actor(),
        };
        if principal.is_none_or(|principal| actor.principal_id() == principal) {
            if let Some(receipt) = project(receipt) {
                result.push(receipt);
            }
        }
    }
}

impl ControlInner {
    /// The request's stream, made now if this is its first save.
    async fn append(&self, event: NewEvent) -> Result<(), StorageError> {
        let mut slot = self.stream.lock().await;
        if let Slot::Written(stream) = &*slot {
            self.runtime
                .append(stream, event)
                .await
                .map_err(store_error)?;
            return Ok(());
        }
        let _admitting = self.admissions.lock().await;
        let stale = match std::mem::replace(&mut *slot, Slot::Missing) {
            Slot::Missing => self
                .runtime
                .find_stream(&self.id)
                .await
                .map_err(store_error)?,
            Slot::Empty(stream) | Slot::Written(stream) => Some(stream),
        };
        // A lifetime left empty by an earlier first save that failed began
        // before requests admitted since; a fresh one begins now.
        let fresh = match stale {
            None => self
                .runtime
                .create_stream(&self.id)
                .await
                .map_err(store_error)?,
            Some(stale) => self.restart(stale).await?,
        };
        match self.runtime.append(&fresh, event).await {
            Ok(_) => {
                *slot = Slot::Written(fresh);
                Ok(())
            }
            Err(error) => {
                *slot = Slot::Empty(fresh);
                Err(store_error(error))
            }
        }
    }

    async fn restart(&self, stale: StreamKey) -> Result<StreamKey, StorageError> {
        let mut digest = Sha256::new();
        digest.update(stale.id.as_str().as_bytes());
        digest.update(stale.incarnation.0);
        let operation = LifecycleOperationId::new(format!("nessa-admit-{:x}", digest.finalize()))
            .map_err(|error| corrupt(&error.to_string()))?;
        self.runtime
            .change_lifecycle(LifecycleRequest {
                operation_id: operation,
                expected: stale,
                action: LifecycleAction::Reset,
            })
            .await
            .map_err(store_error)?
            .replacement
            .ok_or_else(|| corrupt("a reset command stream has no new lifetime"))
    }

    /// A lease answers for the one request it was opened for.
    fn holds(&self, request_id: &str) -> Result<(), CreationStorageError> {
        if request_id == self.request {
            Ok(())
        } else {
            Err(corrupt("another request's command history").into())
        }
    }
}
impl CreationStorageLease for Control {
    fn load(&self, request_id: &str) -> CreationFuture<'_, Option<CreationReceipt>> {
        let request_id = request_id.to_owned();
        let inner = self.inner.clone();
        Box::pin(async move {
            inner.holds(&request_id)?;
            match inner.receipts.lock().await.get(&request_id) {
                Some(Held::Creation(receipt)) => Ok(Some(receipt.clone())),
                Some(Held::Mutation(_)) => Err(CreationStorageError::ForeignRequest),
                None => Ok(None),
            }
        })
    }
    fn save(&self, receipt: CreationReceipt) -> CreationFuture<'_, ()> {
        let inner = self.inner.clone();
        Box::pin(async move {
            tokio::spawn(async move {
                if !inner.writable {
                    return Err(corrupt("read-only creation lease").into());
                }
                if receipt.binding().actor().principal_id() != inner.principal {
                    return Err(StorageError::IdentityMismatch.into());
                }
                inner.holds(receipt.binding().actor().request_id())?;
                let mut receipts = inner.receipts.lock().await;
                check_creation(&receipts, &receipt)?;
                let event = encode(&receipt)?;
                // Outstanding append keeps this same principal reservation even
                // when its caller stops waiting. Event identity stays unchanged.
                inner.append(event).await?;
                receipts.insert(
                    receipt.binding().actor().request_id().into(),
                    Held::Creation(receipt),
                );
                Ok::<_, CreationStorageError>(())
            })
            .await
            .map_err(|error| {
                CreationStorageError::TaskFault(CreationTaskFault::from_join_error(error))
            })?
        })
    }
    fn load_mutation(&self, request_id: &str) -> CreationFuture<'_, Option<MutationReceipt>> {
        let request_id = request_id.to_owned();
        let inner = self.inner.clone();
        Box::pin(async move {
            inner.holds(&request_id)?;
            match inner.receipts.lock().await.get(&request_id) {
                Some(Held::Mutation(receipt)) => Ok(Some(receipt.clone())),
                Some(Held::Creation(_)) => Err(CreationStorageError::ForeignRequest),
                None => Ok(None),
            }
        })
    }
    fn save_mutation(&self, receipt: MutationReceipt) -> CreationFuture<'_, ()> {
        let inner = self.inner.clone();
        Box::pin(async move {
            tokio::spawn(async move {
                if !inner.writable {
                    return Err(corrupt("read-only creation lease").into());
                }
                if receipt.binding().actor().principal_id() != inner.principal {
                    return Err(StorageError::IdentityMismatch.into());
                }
                inner.holds(receipt.binding().actor().request_id())?;
                let mut receipts = inner.receipts.lock().await;
                check_mutation(&receipts, &receipt)?;
                let event = encode_mutation(&receipt)?;
                inner.append(event).await?;
                receipts.insert(
                    receipt.binding().actor().request_id().into(),
                    Held::Mutation(receipt),
                );
                Ok::<_, CreationStorageError>(())
            })
            .await
            .map_err(|error| {
                CreationStorageError::TaskFault(CreationTaskFault::from_join_error(error))
            })?
        })
    }
}
fn check_creation(
    receipts: &HashMap<String, Held>,
    next: &CreationReceipt,
) -> Result<(), CreationStorageError> {
    match receipts.get(next.binding().actor().request_id()) {
        Some(Held::Mutation(_)) => Err(CreationStorageError::ForeignRequest),
        Some(Held::Creation(previous)) if previous == next => Ok(()),
        Some(Held::Creation(previous))
            if previous.binding() == next.binding()
                && previous.advance(next.stage()).as_ref() == Ok(next) =>
        {
            Ok(())
        }
        Some(_) => Err(corrupt("conflicting creation history").into()),
        None if next.stage() != CreationStage::Accepted => {
            Err(corrupt("creation has no acceptance").into())
        }
        None => Ok(()),
    }
}
fn check_mutation(
    receipts: &HashMap<String, Held>,
    next: &MutationReceipt,
) -> Result<(), CreationStorageError> {
    match receipts.get(next.binding().actor().request_id()) {
        Some(Held::Creation(_)) => Err(CreationStorageError::ForeignRequest),
        Some(Held::Mutation(previous)) if previous == next => Ok(()),
        Some(Held::Mutation(previous))
            if previous.binding() == next.binding()
                && previous.advance(next.stage(), next.outcome()).as_ref() == Ok(next) =>
        {
            Ok(())
        }
        Some(_) => Err(corrupt("conflicting command history").into()),
        None if next.stage() != MutationStage::Accepted => {
            Err(corrupt("command has no acceptance").into())
        }
        None => Ok(()),
    }
}
fn replay_error(error: CreationStorageError) -> StorageError {
    match error {
        CreationStorageError::Storage(error) => error,
        CreationStorageError::ForeignRequest => corrupt("conflicting command identity"),
        CreationStorageError::UnsupportedObservation => corrupt("unsupported command observation"),
        CreationStorageError::TaskFault(_) => corrupt("command replay task fault"),
    }
}
/// One request's command history. With `principal` and `request` set, every
/// record must belong to them; without, the stream must hold one request.
async fn replay(
    runtime: &RecordRuntime,
    stream: &StreamKey,
    principal: Option<&str>,
    request: Option<&str>,
) -> Result<HashMap<String, Held>, StorageError> {
    let bounds = runtime.bounds(stream).await.map_err(store_error)?;
    if bounds.floor.offset != 0 || bounds.tail.offset > MAX_REQUEST_EVENTS {
        return Err(corrupt(
            "creation control history exceeds bounds or lost its prefix",
        ));
    }
    let mut receipts = HashMap::new();
    let mut cursor = Cursor::new(stream.clone(), 0);
    while cursor.offset < bounds.tail.offset {
        let page = runtime
            .read_after(&cursor, PAGE, Some(&bounds.tail))
            .await
            .map_err(store_error)?;
        if page.records.is_empty() {
            return Err(corrupt("creation control page made no progress"));
        }
        for record in page.records {
            if record.cursor.stream != *stream || record.cursor.offset != cursor.offset + 1 {
                return Err(corrupt("creation control positions disagree"));
            }
            let held = match record.event.schema.id.as_str() {
                SCHEMA => {
                    let receipt = decode(&record.event)?;
                    if principal.is_some_and(|principal| {
                        receipt.binding().actor().principal_id() != principal
                    }) {
                        return Err(StorageError::IdentityMismatch);
                    }
                    check_creation(&receipts, &receipt).map_err(replay_error)?;
                    if encode(&receipt)? != record.event {
                        return Err(corrupt("creation control event identity disagrees"));
                    }
                    Held::Creation(receipt)
                }
                COMMAND_SCHEMA => {
                    let receipt = decode_mutation(&record.event)?;
                    if principal.is_some_and(|principal| {
                        receipt.binding().actor().principal_id() != principal
                    }) {
                        return Err(StorageError::IdentityMismatch);
                    }
                    check_mutation(&receipts, &receipt).map_err(replay_error)?;
                    if encode_mutation(&receipt)? != record.event {
                        return Err(corrupt("command control event identity disagrees"));
                    }
                    Held::Mutation(receipt)
                }
                _ => return Err(corrupt("unknown command control schema")),
            };
            let request_id = match &held {
                Held::Creation(receipt) => receipt.binding().actor().request_id().to_owned(),
                Held::Mutation(receipt) => receipt.binding().actor().request_id().to_owned(),
            };
            let expected = request.or_else(|| receipts.keys().next().map(String::as_str));
            if expected.is_some_and(|expected| expected != request_id) {
                return Err(corrupt("control stream holds another request"));
            }
            receipts.insert(request_id, held);
            cursor = record.cursor.clone();
        }
    }
    Ok(receipts)
}
fn stage_byte(stage: CreationStage) -> u8 {
    match stage {
        CreationStage::Accepted => 0,
        CreationStage::Attempted => 1,
        CreationStage::Ready => 2,
    }
}
fn encode(receipt: &CreationReceipt) -> Result<NewEvent, StorageError> {
    let binding = receipt.binding();
    let actor = binding.actor();
    let mut body = vec![stage_byte(receipt.stage())];
    for value in [
        actor.principal_id(),
        actor.surface_id(),
        actor.request_id(),
        binding.target().as_str(),
    ] {
        let len = u16::try_from(value.len()).map_err(|_| StorageError::TooLarge)?;
        body.extend_from_slice(&len.to_be_bytes());
        body.extend_from_slice(value.as_bytes());
    }
    body.extend_from_slice(binding.fingerprint());
    let mut identity = Sha256::new();
    identity.update(actor.request_id().as_bytes());
    identity.update([stage_byte(receipt.stage())]);
    let event = NewEvent {
        id: EventId::new(format!("creation-{:x}", identity.finalize()))
            .map_err(|_| corrupt("invalid event ID"))?,
        schema: SchemaRef {
            id: SchemaId::new(SCHEMA).map_err(|_| corrupt("invalid schema ID"))?,
            version: 1,
        },
        payload: Payload::copy_from_slice(&body),
    };
    if body.len() > MAX_RECORD_BYTES || event.accounted_bytes() > MAX_STORED_RECORD_BYTES {
        return Err(StorageError::TooLarge);
    }
    Ok(event)
}
fn decode(event: &NewEvent) -> Result<CreationReceipt, StorageError> {
    // Schema id and version are owned by replay's canonical re-encode. This
    // decoder only reads the creation payload.
    if event.payload.len() > MAX_RECORD_BYTES {
        return Err(corrupt("invalid creation event envelope"));
    }
    let body = event.payload.as_bytes();
    let (&stage, mut rest) = body
        .split_first()
        .ok_or_else(|| corrupt("missing creation stage"))?;
    let mut text = || -> Result<String, StorageError> {
        let len = rest
            .get(..2)
            .ok_or_else(|| corrupt("missing creation field size"))?;
        let len = usize::from(u16::from_be_bytes([len[0], len[1]]));
        let value = rest
            .get(2..2 + len)
            .ok_or_else(|| corrupt("truncated creation field"))?;
        let value = std::str::from_utf8(value)
            .map_err(|_| corrupt("invalid creation text"))?
            .to_owned();
        rest = &rest[2 + len..];
        Ok(value)
    };
    let principal = text()?;
    let surface = text()?;
    let request = text()?;
    let target = text()?;
    let fingerprint: [u8; 32] = rest
        .try_into()
        .map_err(|_| corrupt("invalid fingerprint size"))?;
    let actor = ActionContext::new(principal, surface, request)
        .map_err(|_| corrupt("invalid creation actor"))?;
    let target = SessionId::new(target).map_err(|_| corrupt("invalid creation target"))?;
    let accepted = CreationReceipt::accepted(CreationBinding::new(actor, target, fingerprint));
    match stage {
        0 => Ok(accepted),
        1 => accepted.advance(CreationStage::Attempted),
        2 => accepted
            .advance(CreationStage::Attempted)?
            .advance(CreationStage::Ready),
        _ => Err(corrupt("unknown creation stage")),
    }
}
fn operation_byte(operation: MutationOperation) -> u8 {
    match operation {
        MutationOperation::Submit => 1,
        MutationOperation::Stop => 2,
    }
}
fn mutation_stage_byte(stage: MutationStage) -> u8 {
    match stage {
        MutationStage::Accepted => 0,
        MutationStage::Attempted => 1,
        MutationStage::Settled => 2,
    }
}
fn outcome_byte(outcome: Option<MutationOutcome>) -> u8 {
    match outcome {
        None => 0,
        Some(MutationOutcome::Dispatched) => 1,
        Some(MutationOutcome::Withdrawn) => 2,
        Some(MutationOutcome::Cancelled) => 3,
        Some(MutationOutcome::AlreadyFinal) => 4,
        Some(MutationOutcome::NoEffect) => 5,
        Some(MutationOutcome::RefusedBeforeAttempt) => 8,
        Some(MutationOutcome::ModelChangedBeforeAttempt) => 9,
        Some(MutationOutcome::AgentChangedBeforeAttempt) => 10,
        Some(MutationOutcome::RefusedAfterSave) => 6,
        Some(MutationOutcome::UnavailableAfterSave) => 7,
    }
}
fn encode_mutation(receipt: &MutationReceipt) -> Result<NewEvent, StorageError> {
    let binding = receipt.binding();
    let actor = binding.actor();
    let mut body = vec![
        mutation_stage_byte(receipt.stage()),
        outcome_byte(receipt.outcome()),
        operation_byte(binding.operation()),
    ];
    for value in [
        actor.principal_id(),
        actor.surface_id(),
        actor.request_id(),
        binding.target().as_str(),
        binding.turn_id().as_str(),
    ] {
        let len = u16::try_from(value.len()).map_err(|_| StorageError::TooLarge)?;
        body.extend_from_slice(&len.to_be_bytes());
        body.extend_from_slice(value.as_bytes());
    }
    body.extend_from_slice(binding.fingerprint());
    let mut identity = Sha256::new();
    identity.update(actor.request_id().as_bytes());
    identity.update([mutation_stage_byte(receipt.stage())]);
    let event = NewEvent {
        id: EventId::new(format!("command-{:x}", identity.finalize()))
            .map_err(|_| corrupt("invalid event ID"))?,
        schema: SchemaRef {
            id: SchemaId::new(COMMAND_SCHEMA).map_err(|_| corrupt("invalid schema ID"))?,
            version: 1,
        },
        payload: Payload::copy_from_slice(&body),
    };
    if body.len() > MAX_COMMAND_BYTES || event.accounted_bytes() > MAX_STORED_RECORD_BYTES {
        return Err(StorageError::TooLarge);
    }
    Ok(event)
}
fn decode_mutation(event: &NewEvent) -> Result<MutationReceipt, StorageError> {
    if event.payload.len() > MAX_COMMAND_BYTES {
        return Err(corrupt("invalid command event envelope"));
    }
    let body = event.payload.as_bytes();
    if body.len() < 3 {
        return Err(corrupt("missing command header"));
    }
    let stage = body[0];
    let outcome = body[1];
    let operation = body[2];
    let mut rest = &body[3..];
    let mut text = || -> Result<String, StorageError> {
        let len = rest
            .get(..2)
            .ok_or_else(|| corrupt("missing command field size"))?;
        let len = usize::from(u16::from_be_bytes([len[0], len[1]]));
        let value = rest
            .get(2..2 + len)
            .ok_or_else(|| corrupt("truncated command field"))?;
        let value = std::str::from_utf8(value)
            .map_err(|_| corrupt("invalid command text"))?
            .to_owned();
        rest = &rest[2 + len..];
        Ok(value)
    };
    let principal = text()?;
    let surface = text()?;
    let request = text()?;
    let target = text()?;
    let turn = text()?;
    let fingerprint: [u8; 32] = rest
        .try_into()
        .map_err(|_| corrupt("invalid fingerprint size"))?;
    let actor = ActionContext::new(principal, surface, request)
        .map_err(|_| corrupt("invalid command actor"))?;
    let target = SessionId::new(target).map_err(|_| corrupt("invalid command target"))?;
    let operation = match operation {
        1 => MutationOperation::Submit,
        2 => MutationOperation::Stop,
        _ => return Err(corrupt("unknown command operation")),
    };
    let accepted = MutationReceipt::accepted(MutationBinding::new(
        actor,
        operation,
        target,
        &turn,
        fingerprint,
    )?);
    let outcome = match outcome {
        0 => None,
        1 => Some(MutationOutcome::Dispatched),
        2 => Some(MutationOutcome::Withdrawn),
        3 => Some(MutationOutcome::Cancelled),
        4 => Some(MutationOutcome::AlreadyFinal),
        5 => Some(MutationOutcome::NoEffect),
        6 => Some(MutationOutcome::RefusedAfterSave),
        7 => Some(MutationOutcome::UnavailableAfterSave),
        8 => Some(MutationOutcome::RefusedBeforeAttempt),
        9 => Some(MutationOutcome::ModelChangedBeforeAttempt),
        10 => Some(MutationOutcome::AgentChangedBeforeAttempt),
        _ => return Err(corrupt("unknown command outcome")),
    };
    match (stage, outcome) {
        (0, None) => Ok(accepted),
        (1, None) => accepted.advance(MutationStage::Attempted, None),
        (
            2,
            Some(
                outcome @ (MutationOutcome::AlreadyFinal
                | MutationOutcome::RefusedBeforeAttempt
                | MutationOutcome::ModelChangedBeforeAttempt
                | MutationOutcome::AgentChangedBeforeAttempt),
            ),
        ) => accepted.advance(MutationStage::Settled, Some(outcome)),
        (2, Some(outcome)) => accepted
            .advance(MutationStage::Attempted, None)?
            .advance(MutationStage::Settled, Some(outcome)),
        _ => Err(corrupt("unknown command stage")),
    }
}
fn corrupt(message: &str) -> StorageError {
    StorageError::Corrupt(message.into())
}

#[cfg(test)]
#[path = "../../../tests/infrastructure/session_storage/creation.rs"]
mod tests;
