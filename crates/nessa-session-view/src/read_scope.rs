use super::domain::{
    conversation_catalogue_schema, conversation_catalogue_stream, is_conversation_catalogue_stream,
};
use nessa_auth_core::Owner;
use nessa_conversation_core::ConversationId;
use nessa_sync::replication::catalogue::CatalogueSourceError;
use nessa_sync::replication::domain::{Id, Scope};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadRefusal {
    InvalidRequest,
    Unauthorized,
    Forbidden,
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiverReadScope {
    pub receiver_id: String,
    pub owner: Owner,
    pub conversation_id: ConversationId,
    pub access_epoch: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueReadScope {
    pub receiver_id: String,
    pub owner: Owner,
    pub access_epoch: u64,
}

pub fn passive_read_selector(receiver: &str, epoch: u64) -> Result<(Id, Id), ReadRefusal> {
    let receiver = Id::new(receiver).map_err(|_| ReadRefusal::Unverifiable)?;
    let epoch = Id::new(format!("epoch-{epoch}")).map_err(|_| ReadRefusal::Unverifiable)?;
    Ok((receiver, epoch))
}

pub fn validate_passive_read_selector(
    receiver: &str,
    epoch: u64,
    scope: &Scope,
) -> Result<(), ReadRefusal> {
    let (receiver, epoch) = passive_read_selector(receiver, epoch)?;
    if scope.receiver() != &receiver {
        return Err(ReadRefusal::WrongReceiver);
    }
    if scope.access_epoch() != &epoch {
        return Err(ReadRefusal::StaleEpoch);
    }
    Ok(())
}

pub fn validate_record_selector(
    admitted: &ReceiverReadScope,
    scope: &Scope,
) -> Result<(), ReadRefusal> {
    if scope.stream().as_str() != admitted.conversation_id.to_string() {
        return Err(ReadRefusal::WrongOwner);
    }
    validate_passive_read_selector(&admitted.receiver_id, admitted.access_epoch, scope)
}

pub fn validate_catalogue_selector(
    admitted: &CatalogueReadScope,
    scope: &Scope,
) -> Result<(), ReadRefusal> {
    if scope.stream() != &conversation_catalogue_stream(&admitted.owner) {
        return Err(ReadRefusal::WrongOwner);
    }
    validate_passive_read_selector(&admitted.receiver_id, admitted.access_epoch, scope)
}

pub fn check_catalogue_scope_identity(
    owner: &Owner,
    scope: &Scope,
) -> Result<(), CatalogueSourceError> {
    if scope.schema() != &conversation_catalogue_schema()
        || scope.stream() != &conversation_catalogue_stream(owner)
    {
        return Err(CatalogueSourceError::IdentityChanged);
    }
    Ok(())
}

pub fn check_granted_catalogue_scope(
    receiver: &str,
    epoch: u64,
    scope: &Scope,
) -> Result<(), ReadRefusal> {
    if scope.schema() != &conversation_catalogue_schema()
        || !is_conversation_catalogue_stream(scope.stream())
    {
        return Err(ReadRefusal::WrongOwner);
    }
    validate_passive_read_selector(receiver, epoch, scope)
}

#[cfg(test)]
#[path = "../tests/read_scope.rs"]
mod tests;
