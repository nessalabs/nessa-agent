use std::fs::File;
use std::path::{Path, PathBuf};

use super::ports::{
    DeferredSessionSource, FetchProgress, PublicationIds, RestoreAudit, RestoreFacts,
    RestorePolicyEvaluator, SessionSourceError,
};
use super::restore::{open_deferred_conversation, OpenReport, OpenRequest, QuarantineLayout};
use crate::domain::{
    audit_path, commands_after_restore, decode_accepted_restore, decode_deferred,
    deferred_conversation_ids, historical_commands_are_blocked, read_journal,
    AcceptedRestorePointer, Fingerprint, RestoreFault, IDENTITY_BODY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeferredOpenFailure {
    SourceMissing,
    SourceChanged,
    Unavailable,
}

pub trait DeferredConversationOpen: Send + Sync {
    fn open(&self, conversation_id: &str) -> Result<(), DeferredOpenFailure>;
}

pub struct AbsentSessionSource;

impl DeferredSessionSource for AbsentSessionSource {
    fn write_session(
        &self,
        _conversation_id: &str,
        _destination: &mut File,
        _progress: &mut dyn FetchProgress,
    ) -> Result<(), SessionSourceError> {
        Err(SessionSourceError::Missing)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptedBinding {
    pub live: PathBuf,
    pub audit: PathBuf,
    pub source: Option<PathBuf>,
}

impl From<AcceptedRestorePointer> for AcceptedBinding {
    fn from(pointer: AcceptedRestorePointer) -> Self {
        Self {
            live: PathBuf::from(pointer.live),
            audit: PathBuf::from(pointer.audit),
            source: pointer.source.map(PathBuf::from),
        }
    }
}

pub fn binding_from_pointer(text: &str) -> Result<AcceptedBinding, RestoreFault> {
    decode_accepted_restore(text).map(AcceptedBinding::from)
}

pub fn confirm_accepted(
    live: &Path,
    layout: &dyn QuarantineLayout,
    audit: &dyn RestoreAudit,
) -> Result<(), RestoreFault> {
    let anchored = layout.anchor(live)?;
    let label = audit_path(anchored.path())?;
    let loaded = match layout.load(&anchored) {
        Ok(loaded) => loaded,
        Err(_) => return Err(RestoreFault::NotAccepted),
    };
    if read_journal(&loaded.journal).is_err() {
        return Err(RestoreFault::NotAccepted);
    }
    let digest = Fingerprint::of(loaded.journal.as_bytes()).hex();
    let ready = layout.ready(&anchored)?;
    match audit.is_accepted_live(&label, &digest, ready.as_deref()) {
        Ok(true) => {}
        Ok(false) => return Err(RestoreFault::NotAccepted),
        Err(_) => return Err(RestoreFault::Audit),
    }
    let identity = layout.read_relative(&anchored, "identity.txt")?;
    if identity.as_slice() != IDENTITY_BODY.as_bytes() {
        return Err(RestoreFault::Tamper);
    }
    let replay = layout.read_relative(&anchored, "replay.blocked")?;
    if !historical_commands_are_blocked(&replay) {
        return Err(RestoreFault::Tamper);
    }
    Ok(())
}

pub fn list_accepted_conversations(
    live: &Path,
    layout: &dyn QuarantineLayout,
    audit: &dyn RestoreAudit,
) -> Result<Vec<String>, RestoreFault> {
    confirm_accepted(live, layout, audit)?;
    let anchored = layout.anchor(live)?;
    let bytes = layout.read_relative(&anchored, "deferred.txt")?;
    let text = std::str::from_utf8(&bytes).map_err(|_| RestoreFault::Tamper)?;
    Ok(deferred_conversation_ids(&decode_deferred(text)?))
}

pub struct AcceptedFetch<'a> {
    pub live: &'a Path,
    pub conversation_id: &'a str,
    pub facts: RestoreFacts<'a>,
    pub policy: &'a dyn RestorePolicyEvaluator,
    pub audit: &'a dyn RestoreAudit,
    pub layout: &'a dyn QuarantineLayout,
    pub source: &'a dyn DeferredSessionSource,
    pub ids: &'a dyn PublicationIds,
    pub progress: &'a mut dyn FetchProgress,
}

pub fn open_accepted_conversation(
    fetch: &mut AcceptedFetch<'_>,
) -> Result<OpenReport, RestoreFault> {
    confirm_accepted(fetch.live, fetch.layout, fetch.audit)?;
    open_deferred_conversation(
        &OpenRequest {
            facts: RestoreFacts {
                kind: fetch.facts.kind,
                cause: fetch.facts.cause,
                action: fetch.facts.action,
            },
            root: fetch.live,
            conversation_id: fetch.conversation_id,
        },
        fetch.policy,
        fetch.audit,
        fetch.layout,
        fetch.source,
        fetch.ids,
        fetch.progress,
    )
}

pub fn deliver_historical_commands(
    replay: &[u8],
    commands: &[String],
    run: &mut dyn FnMut(&str),
) -> Result<(), RestoreFault> {
    if !historical_commands_are_blocked(replay) {
        return Err(RestoreFault::Tamper);
    }
    for command in commands_after_restore(replay, commands) {
        run(command);
    }
    Ok(())
}
