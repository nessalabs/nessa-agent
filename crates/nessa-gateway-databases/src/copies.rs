use async_trait::async_trait;
use nessa_contract_databases::methods::DatabasesSetBackError as Refusal;
use nessa_contract_databases::shapes;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, DatabaseOutcome,
};
use nessa_conversation::domain::{ChatDatabase, ChatDatabases, MissingDatabase};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::{Caller, Refused};
use nessa_product_values::SharedRefusal;

const MOST_COPIES: usize = 50;
const MOST_BYTES_FOR_COPIES: usize = 4 * 1024;

#[async_trait]
pub trait CopiesOfChats: Send + Sync {
    async fn copies(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<Option<ChatDatabases>, ConversationError>;
    async fn set_back(
        &self,
        caller: &Caller,
        chat: &ConversationId,
        asked: (String, bool),
        request: String,
    ) -> Result<DatabaseOutcome, ConversationError>;
}

fn asks(caller: &Caller) -> ConversationCaller {
    ConversationCaller {
        organization_id: caller.organization().clone(),
        principal_id: caller.principal().clone(),
        surface_id: caller.credential().as_str().to_owned(),
        action_id: caller.frame().to_owned(),
        person: None,
    }
}

#[async_trait]
impl CopiesOfChats for ConversationService {
    async fn copies(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<Option<ChatDatabases>, ConversationError> {
        self.own_databases(chat, &asks(caller)).await
    }

    async fn set_back(
        &self,
        caller: &Caller,
        chat: &ConversationId,
        asked: (String, bool),
        request: String,
    ) -> Result<DatabaseOutcome, ConversationError> {
        self.set_database_back(chat.clone(), asks(caller), asked, request)
            .await
    }
}

pub(crate) const NOT_KNOWN: ChatDatabases = ChatDatabases {
    items: Vec::new(),
    is_all: false,
};

pub(crate) fn shown(ChatDatabases { items, is_all }: ChatDatabases) -> shapes::DatabaseCopies {
    let all = items.len();
    let (missing, own): (Vec<_>, Vec<_>) = items.into_iter().partition(|one| one.missing.is_some());
    let mut room = MOST_BYTES_FOR_COPIES;
    let fits = |one: &shapes::DatabaseCopy| {
        let size = serde_json::to_string(one).map_or(usize::MAX, |text| text.len());
        let left = room.checked_sub(size);
        room = left.unwrap_or(room);
        left.is_some()
    };
    let copies = missing.into_iter().chain(own).map(copy);
    let items: Vec<_> = copies.filter(fits).take(MOST_COPIES).collect();
    shapes::DatabaseCopies {
        has_more: !is_all || items.len() < all,
        items,
    }
}

fn copy(one: ChatDatabase) -> shapes::DatabaseCopy {
    use shapes::DatabaseCopyMissing as Why;
    shapes::DatabaseCopy {
        path: one.path,
        source: one.source,
        name: one.name_there,
        missing: one.missing.map(|why| match why {
            MissingDatabase::InUse => Why::InUse,
            MissingDatabase::TooLarge => Why::TooLarge,
            MissingDatabase::TooSlow => Why::TooSlow,
            MissingDatabase::NoRoom => Why::NoRoom,
            MissingDatabase::NotIgnored => Why::NotIgnored,
            MissingDatabase::NotLookedFor => Why::NotLookedFor,
            MissingDatabase::Address => Why::Address,
            MissingDatabase::Failed => Why::Failed,
            MissingDatabase::ServerOff => Why::ServerOff,
            MissingDatabase::NotAllowed => Why::NotAllowed,
            MissingDatabase::NoProgram => Why::NoProgram,
            MissingDatabase::Shared => Why::Shared,
        }),
        can_set_back: one.can_be_set_back,
    }
}

pub(crate) fn answered(
    outcome: Result<DatabaseOutcome, ConversationError>,
) -> Result<shapes::DatabasesSetBackResult, Refused<Refusal>> {
    Err(Refused::Because(match outcome {
        Ok(DatabaseOutcome::Done) => return Ok(shapes::DatabasesSetBackResult {}),
        Ok(DatabaseOutcome::BeingSetUp) | Err(ConversationError::TurnRunning) => {
            Refusal::SessionIsWorking
        }
        Ok(DatabaseOutcome::ThereNow) => Refusal::DatabaseThereNow,
        Ok(DatabaseOutcome::NoCopy) => Refusal::DatabaseCopyNotFound,
        Ok(DatabaseOutcome::Missing(why)) => match why {
            MissingDatabase::InUse => Refusal::DatabaseInUse,
            MissingDatabase::TooLarge => Refusal::DatabaseTooLarge,
            MissingDatabase::NoRoom => Refusal::DatabaseNoRoom,
            MissingDatabase::NotIgnored => Refusal::DatabaseNotIgnored,
            MissingDatabase::TooSlow => return Err(Refused::Unknown(Refusal::DatabaseTooSlow)),
            MissingDatabase::NotLookedFor
            | MissingDatabase::Address
            | MissingDatabase::ServerOff
            | MissingDatabase::NotAllowed
            | MissingDatabase::NoProgram
            | MissingDatabase::Shared
            | MissingDatabase::Failed => {
                return Err(Refused::Unknown(Refusal::DatabaseUnreachable))
            }
        },
        Err(ConversationError::NotFound | ConversationError::Deleted) => Refusal::SessionNotFound,
        Err(_) => return Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
    }))
}
