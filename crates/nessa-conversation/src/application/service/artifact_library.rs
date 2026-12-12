use super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    artifact_kind, AccessAction, AccessAsk, AccessDecision, AccessDenial, ArtifactKind,
    ListedArtifact, ListedConversation, Reader, Walk,
};
use crate::domain::ChannelId;
use nessa_auth::domain::OwnerRef;
use nessa_protocol::conversation::domain::ConversationId;
use std::collections::HashMap;

pub const MAX_LIBRARY_PAGE: usize = 200;

pub const MAX_LIBRARY_QUERY_CHARS: usize = 128;

pub const OWNER_ARTIFACT_READ: &str = "owner.artifact_read";

const WALK_BATCH: usize = 256;

const SCAN_BUDGET: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LibraryReach {
    Own,
    Group,
    Share,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryCursor {
    pub incarnation: String,
    pub seq: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryAsk {
    pub cursor: Option<LibraryCursor>,
    pub limit: usize,
    pub channel: Option<String>,
    pub reach: Option<LibraryReach>,
    pub kind: Option<ArtifactKind>,
    pub query: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryRow {
    pub conversation: ConversationId,
    pub seq: i64,
    pub artifact: ListedArtifact,
    pub kind: ArtifactKind,
    pub reach: LibraryReach,
    pub channel: Option<ChannelId>,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryPage {
    pub incarnation: String,
    pub rows: Vec<LibraryRow>,
    pub next: Option<i64>,
    pub whole: bool,
}

#[derive(Clone, Debug)]
struct Admitted {
    id: ConversationId,
    reach: LibraryReach,
    channel: Option<ChannelId>,
    title: Option<String>,
}

#[derive(Default)]
struct Admissions {
    decided: HashMap<String, Option<Admitted>>,
}

impl Admissions {
    fn admitted(&self, conversation: &str) -> Option<&Admitted> {
        self.decided.get(conversation).and_then(Option::as_ref)
    }

    fn undecided<'a>(&self, conversations: impl Iterator<Item = &'a str>) -> Vec<String> {
        let mut asked: Vec<String> = Vec::new();
        for conversation in conversations {
            if !self.decided.contains_key(conversation) && !asked.iter().any(|a| a == conversation)
            {
                asked.push(conversation.to_owned());
            }
        }
        asked
    }
}

impl LibraryAsk {
    fn keeps(&self, row: &ListedArtifact, admitted: &Admitted) -> bool {
        self.reach.is_none_or(|reach| reach == admitted.reach)
            && self
                .kind
                .is_none_or(|kind| kind == artifact_kind(&row.media_type))
            && self.channel.as_deref().is_none_or(|channel| {
                admitted
                    .channel
                    .as_ref()
                    .is_some_and(|held| held.as_str() == channel)
            })
    }
}

impl ConversationService {
    pub async fn artifact_library(
        &self,
        caller: &ConversationCaller,
        ask: LibraryAsk,
    ) -> Result<LibraryPage, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let index = self
            .inner
            .artifact_listing
            .get()
            .cloned()
            .ok_or(ConversationError::MethodUnavailable)?;
        let store = index.store();
        if ask.limit == 0 || ask.limit > MAX_LIBRARY_PAGE {
            return Err(ConversationError::InvalidInput);
        }
        let name_holds = match ask.query.as_deref() {
            Some(query) => {
                let count = query.chars().count();
                if count == 0 || count > MAX_LIBRARY_QUERY_CHARS {
                    return Err(ConversationError::InvalidInput);
                }
                Some(query.to_lowercase())
            }
            None => None,
        };
        let incarnation = store.incarnation().await?;
        if let Some(cursor) = &ask.cursor {
            if cursor.incarnation != incarnation || cursor.seq < 1 {
                return Err(ConversationError::InvalidInput);
            }
        }
        let mut admissions = Admissions::default();
        let mut rows = Vec::new();
        let mut below = ask.cursor.as_ref().map(|cursor| cursor.seq);
        let mut scanned = 0_usize;
        let next = 'walk: loop {
            let batch = store
                .walk(Walk {
                    below,
                    name_holds: name_holds.clone(),
                    limit: WALK_BATCH,
                })
                .await?;
            let ended = batch.len() < WALK_BATCH;
            let asked = admissions.undecided(batch.iter().map(|row| row.conversation.as_str()));
            self.admit_library(caller, asked, &mut admissions).await?;
            for row in batch {
                scanned += 1;
                below = Some(row.seq);
                if let Some(admitted) = admissions.admitted(&row.conversation) {
                    if ask.keeps(&row.artifact, admitted) {
                        rows.push(LibraryRow {
                            conversation: admitted.id.clone(),
                            seq: row.seq,
                            kind: artifact_kind(&row.artifact.media_type),
                            artifact: row.artifact,
                            reach: admitted.reach,
                            channel: admitted.channel.clone(),
                            title: admitted.title.clone(),
                        });
                        if rows.len() == ask.limit {
                            break 'walk Some(row.seq);
                        }
                    }
                }
                if scanned >= SCAN_BUDGET {
                    break 'walk Some(row.seq);
                }
            }
            if ended {
                break None;
            }
        };
        let owed = store.owed().await?;
        let mut whole = true;
        for chunk in owed.chunks(WALK_BATCH) {
            let asked = admissions.undecided(chunk.iter().map(String::as_str));
            self.admit_library(caller, asked, &mut admissions).await?;
            if chunk
                .iter()
                .any(|conversation| admissions.admitted(conversation).is_some())
            {
                whole = false;
                break;
            }
        }
        Ok(LibraryPage {
            incarnation,
            rows,
            next,
            whole,
        })
    }

    async fn admit_library(
        &self,
        caller: &ConversationCaller,
        asked: Vec<String>,
        admissions: &mut Admissions,
    ) -> Result<(), ConversationError> {
        if asked.is_empty() {
            return Ok(());
        }
        let ids: Vec<ConversationId> = asked
            .iter()
            .filter_map(|conversation| ConversationId::new(conversation).ok())
            .collect();
        let mut found: HashMap<String, ListedConversation> = HashMap::new();
        for archived in [false, true] {
            for listed in self
                .inner
                .listing
                .listed(&ids, archived, &Reader::Owner)
                .await?
            {
                found.insert(listed.conversation.id().to_string(), listed);
            }
        }
        let mut admitted: Vec<(String, Admitted)> = Vec::new();
        for conversation in &asked {
            let Some(listed) = found.get(conversation) else {
                continue;
            };
            let Some(reach) = self.library_reach(&listed.conversation, caller)? else {
                continue;
            };
            admitted.push((
                conversation.clone(),
                Admitted {
                    id: listed.conversation.id().clone(),
                    reach,
                    channel: None,
                    title: listed
                        .summary
                        .title()
                        .map(|title| title.as_str().to_owned()),
                },
            ));
        }
        let channels = self
            .listed_channels(admitted.iter().map(|(_, each)| each.id.clone()).collect())
            .await?;
        for conversation in asked {
            admissions.decided.insert(conversation, None);
        }
        for (conversation, mut each) in admitted {
            each.channel = channels.get(&each.id).cloned();
            admissions.decided.insert(conversation, Some(each));
        }
        Ok(())
    }

    fn library_reach(
        &self,
        conversation: &crate::domain::Conversation,
        caller: &ConversationCaller,
    ) -> Result<Option<LibraryReach>, ConversationError> {
        let ask = AccessAsk::person(
            AccessAction::ArtifactRead,
            conversation,
            &caller.organization_id,
            &caller.principal_id,
        );
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { policies } => Ok(Some(
                if policies.iter().any(|policy| policy == OWNER_ARTIFACT_READ) {
                    match conversation.owner().subject() {
                        OwnerRef::Person(_) => LibraryReach::Own,
                        OwnerRef::Group(_) => LibraryReach::Group,
                    }
                } else {
                    LibraryReach::Share
                },
            )),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Metadata),
            AccessDecision::Deny(_) => Ok(None),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/artifact_library.rs"]
mod tests;
