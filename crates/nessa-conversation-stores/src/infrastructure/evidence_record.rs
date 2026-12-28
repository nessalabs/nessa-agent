use crate::application::{ConversationError, ConversationFuture};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_local_storage::{open, sync_directory, OpenMode, PrivateTempFile};
use nessa_telemetry::{Fact, Run, MOST_ID};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

pub(super) fn commit_telling(
    directory: PathBuf,
    id: String,
    value: Value,
    max_bytes: usize,
    fact: Fact,
) -> ConversationFuture<'static, ()> {
    let committed = commit_new_evidence(directory, id, value, max_bytes);
    Box::pin(async move {
        if committed.await? {
            Run::here().raise(fact);
        }
        Ok(())
    })
}

pub(super) fn commit_new_evidence(
    directory: PathBuf,
    id: String,
    value: Value,
    max_bytes: usize,
) -> ConversationFuture<'static, bool> {
    Box::pin(async move {
        nessa_telemetry::blocking(move || {
            let destination = directory.join(format!("{id}.json"));
            if let Stored::Agrees = stored_evidence(&destination, &value, &id, max_bytes)? {
                sync_directory(&directory).map_err(audit("sync a directory"))?;
                return Ok(false);
            }
            let mut file = PrivateTempFile::new_in(&directory).map_err(audit("open a record"))?;
            serde_json::to_writer(file.as_file_mut(), &value).map_err(|error| {
                tracing::error!(record = %id, %error, "could not write evidence");
                ConversationError::Audit
            })?;
            file.as_file_mut()
                .write_all(b"\n")
                .and_then(|_| file.as_file().sync_all())
                .map_err(audit("sync a record"))?;
            if let Err(error) = file.publish(&destination) {
                if error.kind() != ErrorKind::AlreadyExists {
                    tracing::error!(record = %id, %error, "could not publish a record");
                    return Err(ConversationError::Audit);
                }
                return match stored_evidence(&destination, &value, &id, max_bytes)? {
                    Stored::Agrees => {
                        sync_directory(&directory).map_err(audit("sync a directory"))?;
                        Ok(false)
                    }
                    Stored::Absent => {
                        tracing::error!(
                            record = %id,
                            "a record published first is already gone"
                        );
                        Err(ConversationError::Audit)
                    }
                };
            }
            sync_directory(&directory).map_err(audit("sync a directory"))?;
            Ok(true)
        })
        .await
        .map_err(|_| ConversationError::Audit)?
    })
}

fn audit(doing: &'static str) -> impl Fn(io::Error) -> ConversationError {
    move |error| {
        tracing::error!(%error, "could not {doing} for durable evidence");
        ConversationError::Audit
    }
}

const MAY_DIFFER_BETWEEN_WRITERS: &str = "observedAtMs";

#[derive(Debug)]
pub(super) enum Stored {
    Absent,
    Agrees,
}

pub(super) fn stored_evidence(
    destination: &Path,
    value: &Value,
    id: &str,
    max_bytes: usize,
) -> Result<Stored, ConversationError> {
    let mut file = match open(destination, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Stored::Absent),
        Err(error) => {
            tracing::error!(record = %id, %error, "could not read stored evidence");
            return Err(ConversationError::Audit);
        }
    };
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(audit("read a record"))?;
    if bytes.len() > max_bytes {
        tracing::error!(record = %id, "a stored record is larger than any this writes");
        return Err(ConversationError::Audit);
    }
    let stored: Value = serde_json::from_slice(&bytes).map_err(|_| ConversationError::Audit)?;
    if comparable(stored) != comparable(value.clone()) {
        tracing::error!(
            record = %id,
            "stored evidence contradicts this submission"
        );
        return Err(ConversationError::Audit);
    }
    Ok(Stored::Agrees)
}

fn comparable(mut value: Value) -> Value {
    let _ = value
        .as_object_mut()
        .and_then(|object| object.remove(MAY_DIFFER_BETWEEN_WRITERS));
    value
}

pub(super) fn told_id(id: &str) -> Cow<'_, str> {
    if id.len() <= MOST_ID {
        return Cow::Borrowed(id);
    }
    Cow::Owned(format!("long-{}", &digest_of(id.as_bytes())[..16]))
}

pub(super) fn digest_of(bytes: &[u8]) -> String {
    Sha256Digest::from_bytes(Sha256::digest(bytes).into()).to_hex()
}
