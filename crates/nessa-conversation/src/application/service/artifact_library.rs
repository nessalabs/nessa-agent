use super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    artifact_kind, fold_name, AccessAction, AccessAsk, AccessDecision, AccessDenial, ArtifactKind,
    KindsBound, ListedArtifact, ListedConversation, ListingPlace, Reader, Walk, WalkOrder,
};
use crate::domain::ChannelId;
use nessa_auth::domain::OwnerRef;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;

pub const OWNER_ARTIFACT_READ: &str = "owner.artifact_read";

pub const APP_ARTIFACT_READS: [&str; 2] = ["app.own_artifacts_read", "app.person_artifacts_read"];

pub const SHARE_READ: &str = "share.read";

const WALK_BATCH: usize = 256;

pub const LIBRARY_SCAN_BUDGET: usize = 4096;

pub const LIBRARY_KINDS_CHATS: usize = 4096;

pub const LIBRARY_KINDS_ARTIFACTS: usize = 65_536;

pub const LIBRARY_APPS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LibraryReach {
    Own,
    Group,
    Share,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibrarySort {
    #[default]
    Newest,
    Recent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryCursor {
    pub incarnation: String,
    pub seq: i64,
    pub at: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryAsk {
    pub sort: LibrarySort,
    pub cursor: Option<LibraryCursor>,
    pub limit: usize,
    pub channel: Option<ChannelId>,
    pub reach: Option<LibraryReach>,
    pub kind: Option<ArtifactKind>,
    pub app: Option<ExtensionAppId>,
    pub query: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryRow {
    pub conversation: ConversationId,
    pub seq: i64,
    pub at: u64,
    pub opened_at_ms: Option<u64>,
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
    pub next: Option<ListingPlace>,
    pub whole: bool,
    pub kinds: Option<Vec<ArtifactKind>>,
    pub apps: Option<Vec<ExtensionAppId>>,
}

struct Facets {
    kinds: Vec<ArtifactKind>,
    apps: Option<Vec<ExtensionAppId>>,
}

#[derive(Clone, Debug)]
struct Admitted {
    id: ConversationId,
    reach: LibraryReach,
    channel: Option<ChannelId>,
    title: Option<String>,
}

enum Reached {
    By(LibraryReach),
    Not,
    Unsure,
}

#[derive(Default)]
struct Admissions {
    decided: HashMap<String, Option<Admitted>>,
    unsure: bool,
    undecided: HashSet<String>,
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
    fn keeps(&self, row: &ListedArtifact, admitted: &Admitted, name_holds: Option<&str>) -> bool {
        name_holds.is_none_or(|text| row.name_folded.contains(text))
            && self
                .kind
                .is_none_or(|kind| kind == artifact_kind(&row.media_type))
            && self.keeps_app(row.app.as_ref())
            && self.keeps_chat(admitted)
    }

    fn keeps_app(&self, app: Option<&ExtensionAppId>) -> bool {
        self.app.as_ref().is_none_or(|asked| Some(asked) == app)
    }

    fn keeps_chat(&self, admitted: &Admitted) -> bool {
        self.reach.is_none_or(|reach| reach == admitted.reach)
            && self.channel.as_ref().is_none_or(|channel| {
                admitted
                    .channel
                    .as_ref()
                    .map_or(channel.as_str() == ChannelId::DEFAULT, |held| {
                        held == channel
                    })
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
        if ask.limit == 0 {
            return Err(ConversationError::InvalidInput);
        }
        let name_holds = match ask.query.as_deref() {
            Some("") => return Err(ConversationError::InvalidInput),
            Some(query) => Some(fold_name(query)),
            None => None,
        };
        let incarnation = store.incarnation().await?;
        let mut below = match &ask.cursor {
            None => None,
            Some(cursor) => {
                let at = match (ask.sort, cursor.at) {
                    (LibrarySort::Newest, None) => 0,
                    (LibrarySort::Recent, Some(at)) => at,
                    _ => return Err(ConversationError::InvalidInput),
                };
                if cursor.incarnation != incarnation || cursor.seq < 1 {
                    return Err(ConversationError::InvalidInput);
                }
                Some(ListingPlace {
                    at,
                    seq: cursor.seq,
                })
            }
        };
        let person = caller.principal_id.as_str().to_owned();
        let mut admissions = Admissions::default();
        let mut rows = Vec::new();
        let mut scanned = 0_usize;
        let next = 'walk: loop {
            let order = match ask.sort {
                LibrarySort::Newest => WalkOrder::Newest {
                    below: below.map(|place| place.seq),
                },
                LibrarySort::Recent => WalkOrder::Recent { below },
            };
            let batch = store
                .walk(Walk {
                    person: person.clone(),
                    order,
                    limit: WALK_BATCH,
                })
                .await?;
            let ended = batch.len() < WALK_BATCH;
            let size = batch.len();
            let asked = admissions.undecided(batch.iter().map(|row| row.conversation.as_str()));
            self.admit_library(caller, asked, &mut admissions).await?;
            for (place, row) in batch.into_iter().enumerate() {
                scanned += 1;
                let more = !(ended && place + 1 == size);
                let here = ListingPlace {
                    at: row.at,
                    seq: row.seq,
                };
                below = Some(here);
                if let Some(admitted) = admissions.admitted(&row.conversation) {
                    if ask.keeps(&row.artifact, admitted, name_holds.as_deref()) {
                        rows.push(LibraryRow {
                            conversation: admitted.id.clone(),
                            seq: row.seq,
                            at: row.at,
                            opened_at_ms: row.opened_at_ms,
                            kind: artifact_kind(&row.artifact.media_type),
                            artifact: row.artifact,
                            reach: admitted.reach,
                            channel: admitted.channel.clone(),
                            title: admitted.title.clone(),
                        });
                        if rows.len() == ask.limit {
                            break 'walk more.then_some(here);
                        }
                    }
                }
                if scanned >= LIBRARY_SCAN_BUDGET {
                    break 'walk more.then_some(here);
                }
            }
            if ended {
                break None;
            }
        };
        let owed = store.owed_first(LIBRARY_SCAN_BUDGET + 1).await?;
        let mut whole = owed.len() <= LIBRARY_SCAN_BUDGET;
        for chunk in owed.chunks(WALK_BATCH).take_while(|_| whole) {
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
        let whole = whole && !admissions.unsure;
        let facets = match ask.cursor {
            None => {
                self.library_facets(caller, &ask, name_holds, &mut admissions)
                    .await?
            }
            Some(_) => None,
        };
        let (kinds, apps) = match facets {
            Some(Facets { kinds, apps }) => (Some(kinds), apps),
            None => (None, None),
        };
        Ok(LibraryPage {
            incarnation,
            rows,
            next,
            whole,
            kinds,
            apps,
        })
    }

    async fn library_facets(
        &self,
        caller: &ConversationCaller,
        ask: &LibraryAsk,
        name_holds: Option<String>,
        admissions: &mut Admissions,
    ) -> Result<Option<Facets>, ConversationError> {
        let index = self
            .inner
            .artifact_listing
            .get()
            .cloned()
            .ok_or(ConversationError::MethodUnavailable)?;
        let Some(chats) = index
            .store()
            .chat_facets(
                name_holds,
                KindsBound {
                    chats: LIBRARY_KINDS_CHATS,
                    artifacts: LIBRARY_KINDS_ARTIFACTS,
                },
            )
            .await?
        else {
            return Ok(None);
        };
        let mut met = [false; ArtifactKind::ALL.len()];
        let mut apps: BTreeSet<ExtensionAppId> = BTreeSet::new();
        for chunk in chats.chunks(WALK_BATCH) {
            let asked = admissions.undecided(chunk.iter().map(|chat| chat.conversation.as_str()));
            self.admit_library(caller, asked, admissions).await?;
            for chat in chunk {
                if admissions.undecided.contains(&chat.conversation) {
                    return Ok(None);
                }
                let Some(admitted) = admissions.admitted(&chat.conversation) else {
                    continue;
                };
                if !ask.keeps_chat(admitted) {
                    continue;
                }
                for facet in &chat.facets {
                    let kind = artifact_kind(&facet.media_type);
                    if ask.keeps_app(facet.app.as_ref()) {
                        if let Some(at) = ArtifactKind::ALL.iter().position(|each| *each == kind) {
                            met[at] = true;
                        }
                    }
                    if ask.kind.is_none_or(|asked| asked == kind) {
                        apps.extend(facet.app.clone());
                    }
                }
            }
        }
        Ok(Some(Facets {
            kinds: ArtifactKind::ALL
                .into_iter()
                .zip(met)
                .filter_map(|(kind, met)| met.then_some(kind))
                .collect(),
            apps: (apps.len() <= LIBRARY_APPS).then(|| apps.into_iter().collect()),
        }))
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
            let reach = match self.library_reach(&listed.conversation, caller) {
                Reached::By(reach) => reach,
                Reached::Not => continue,
                Reached::Unsure => {
                    admissions.unsure = true;
                    admissions.undecided.insert(conversation.clone());
                    continue;
                }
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
    ) -> Reached {
        let ask = AccessAsk::person(
            AccessAction::ArtifactRead,
            conversation,
            &caller.organization_id,
            &caller.principal_id,
        );
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { policies } => {
                let by = |id: &str| policies.iter().any(|policy| policy == id);
                if by(OWNER_ARTIFACT_READ) || APP_ARTIFACT_READS.into_iter().any(by) {
                    Reached::By(match conversation.owner().subject() {
                        OwnerRef::Person(_) => LibraryReach::Own,
                        OwnerRef::Group(_) => LibraryReach::Group,
                    })
                } else if by(SHARE_READ) {
                    Reached::By(LibraryReach::Share)
                } else {
                    Reached::Not
                }
            }
            AccessDecision::Deny(AccessDenial::Unavailable) => Reached::Unsure,
            AccessDecision::Deny(_) => Reached::Not,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/artifact_library.rs"]
mod tests;
