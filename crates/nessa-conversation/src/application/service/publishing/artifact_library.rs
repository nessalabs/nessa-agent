use super::super::{ConversationCaller, ConversationError, ConversationService};
use super::artifacts::store_error;
use crate::application::{
    artifact_kind, AccessAction, AccessAsk, AccessDecision, AccessDenial, ArtifactKind,
    ListedConversation, Reader,
};
use crate::domain::ChannelId;
use nessa_artifacts::{
    application::{
        ArtifactOwner, FacetsBound, LibraryOrder, LibraryPlace, LibraryWalk, ListedArtifact,
    },
    domain::{FoldedName, FolderId, Place, ProjectId},
};
use nessa_auth::domain::OwnerRef;
use nessa_conversation_core::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use std::collections::{BTreeSet, HashMap, HashSet};

pub const OWNER_ARTIFACT_READ: &str = "owner.artifact_read";

pub const APP_ARTIFACT_READS: [&str; 2] = ["app.own_artifacts_read", "app.person_artifacts_read"];

pub const SHARE_READ: &str = "share.read";

const WALK_BATCH: usize = 256;

pub const LIBRARY_SCAN_BUDGET: usize = 4096;

pub const LIBRARY_FACETS: usize = 65_536;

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
    pub seq: u64,
    pub at: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryAsk {
    pub sort: LibrarySort,
    pub cursor: Option<LibraryCursor>,
    pub limit: usize,
    pub channel: Option<ChannelId>,
    pub folder: Option<FolderId>,
    pub reach: Option<LibraryReach>,
    pub kind: Option<ArtifactKind>,
    pub app: Option<ExtensionAppId>,
    pub query: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryRow {
    pub conversation: Option<ConversationId>,
    pub artifact: ListedArtifact,
    pub kind: ArtifactKind,
    pub reach: LibraryReach,
    pub channel: Option<String>,
    pub place: Option<Place>,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryPage {
    pub incarnation: String,
    pub rows: Vec<LibraryRow>,
    pub next: Option<LibraryPlace>,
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
    reach: LibraryReach,
    channel: Option<ChannelId>,
    title: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::application::service) enum Reached {
    By(LibraryReach),
    Not,
    Unsure,
}

#[derive(Default)]
pub(in crate::application::service) struct Admissions {
    decided: HashMap<ConversationId, Option<Admitted>>,
    owners: HashMap<ArtifactOwner, Reached>,
    unsure: bool,
    undecided: HashSet<ConversationId>,
}

impl Admissions {
    fn admitted(&self, conversation: &ConversationId) -> Option<&Admitted> {
        self.decided.get(conversation).and_then(Option::as_ref)
    }

    fn undecided<'a>(
        &self,
        conversations: impl Iterator<Item = &'a ConversationId>,
    ) -> Vec<ConversationId> {
        let mut met = HashSet::new();
        conversations
            .filter(|conversation| {
                !self.decided.contains_key(*conversation) && met.insert(*conversation)
            })
            .cloned()
            .collect()
    }
}

#[derive(Clone, Copy)]
struct Kept<'a> {
    owned: Reached,
    folder: Option<FolderId>,
    project: Option<&'a ProjectId>,
}

struct Shown {
    conversation: Option<ConversationId>,
    reach: LibraryReach,
    channel: Option<String>,
    title: Option<String>,
}

impl LibraryAsk {
    fn keeps(&self, row: &ListedArtifact, name_holds: Option<&FoldedName>) -> bool {
        name_holds.is_none_or(|part| FoldedName::of(row.name.as_str()).holds(part))
            && self
                .kind
                .is_none_or(|kind| kind == artifact_kind(row.file.media_type().as_str()))
            && self.keeps_app(row.source.app())
    }

    fn keeps_app(&self, app: Option<&ExtensionAppId>) -> bool {
        self.app.as_ref().is_none_or(|asked| Some(asked) == app)
    }

    fn keeps_place(
        &self,
        reach: LibraryReach,
        folder: Option<FolderId>,
        channel: Option<&str>,
    ) -> bool {
        self.reach.is_none_or(|asked| asked == reach)
            && self.folder.is_none_or(|asked| folder == Some(asked))
            && self
                .channel
                .as_ref()
                .is_none_or(|asked| asked.as_str() == channel.unwrap_or(ChannelId::DEFAULT))
    }

    fn shown(
        &self,
        kept: Kept<'_>,
        conversation: Option<&ConversationId>,
        admissions: &Admissions,
    ) -> Option<Shown> {
        let chat = conversation.and_then(|conversation| admissions.admitted(conversation));
        let (reach, folder, channel) = match kept.owned {
            Reached::By(reach) => (reach, kept.folder, kept.project.map(ProjectId::as_str)),
            Reached::Not | Reached::Unsure => {
                let chat = chat?;
                (
                    chat.reach,
                    None,
                    chat.channel.as_ref().map(ChannelId::as_str),
                )
            }
        };
        self.keeps_place(reach, folder, channel).then(|| Shown {
            conversation: chat.and(conversation).cloned(),
            reach,
            channel: channel.map(str::to_owned),
            title: chat.and_then(|chat| chat.title.clone()),
        })
    }

    fn shows(
        &self,
        row: &ListedArtifact,
        owned: Reached,
        admissions: &Admissions,
    ) -> Option<Shown> {
        let kept = Kept {
            owned,
            folder: row.place.folder(),
            project: row.project.as_ref(),
        };
        let made_here = row
            .chats
            .iter()
            .filter(|chat| row.made_in.as_ref() == Some(chat));
        let others = row
            .chats
            .iter()
            .filter(|chat| row.made_in.as_ref() != Some(chat));
        made_here
            .chain(others)
            .filter_map(|chat| self.shown(kept, Some(chat), admissions))
            .find(|shown| shown.conversation.is_some())
            .or_else(|| self.shown(kept, None, admissions))
    }
}

fn order(sort: LibrarySort, below: Option<LibraryPlace>) -> LibraryOrder {
    match sort {
        LibrarySort::Newest => LibraryOrder::Newest {
            below: below.map(|place| place.seq),
        },
        LibrarySort::Recent => LibraryOrder::Recent { below },
    }
}

fn started(ask: &LibraryAsk, incarnation: &str) -> Result<Option<LibraryPlace>, ConversationError> {
    let Some(cursor) = &ask.cursor else {
        return Ok(None);
    };
    let at = match (ask.sort, cursor.at) {
        (LibrarySort::Newest, None) => 0,
        (LibrarySort::Recent, Some(at)) => at,
        _ => return Err(ConversationError::InvalidInput),
    };
    if cursor.incarnation != incarnation || cursor.seq == 0 {
        return Err(ConversationError::InvalidInput);
    }
    Ok(Some(LibraryPlace {
        at,
        seq: cursor.seq,
    }))
}

impl ConversationService {
    pub async fn artifact_library(
        &self,
        caller: &ConversationCaller,
        ask: LibraryAsk,
    ) -> Result<LibraryPage, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let store = self.artifacts()?;
        if ask.limit == 0 {
            return Err(ConversationError::InvalidInput);
        }
        let name_holds = match ask.query.as_deref() {
            Some("") => return Err(ConversationError::InvalidInput),
            Some(query) => Some(FoldedName::of(query)),
            None => None,
        };
        let incarnation = self
            .artifact_incarnation()
            .ok_or(ConversationError::MethodUnavailable)?
            .to_owned();
        let mut below = started(&ask, &incarnation)?;
        let person = caller.principal_id.as_str().to_owned();
        let mut admissions = Admissions::default();
        let mut rows = Vec::new();
        let mut scanned = 0_usize;
        let next = 'walk: loop {
            let batch = store
                .walk(LibraryWalk {
                    person: person.clone(),
                    order: order(ask.sort, below),
                    limit: WALK_BATCH,
                })
                .await
                .map_err(store_error)?;
            let size = batch.rows.len();
            let asked = admissions.undecided(batch.rows.iter().flat_map(|row| row.chats.iter()));
            self.admit_library(caller, asked, &mut admissions).await?;
            for (position, row) in batch.rows.into_iter().enumerate() {
                scanned += 1;
                let more = batch.more || position + 1 < size;
                let here = row.at;
                below = Some(here);
                let owned = self.owned_reach(caller, &row.owner, &mut admissions);
                let shown = ask
                    .keeps(&row, name_holds.as_ref())
                    .then(|| ask.shows(&row, owned, &admissions))
                    .flatten();
                if let Some(shown) = shown {
                    rows.push(LibraryRow {
                        conversation: shown.conversation,
                        kind: artifact_kind(row.file.media_type().as_str()),
                        reach: shown.reach,
                        channel: shown.channel,
                        place: matches!(owned, Reached::By(_)).then(|| row.place.clone()),
                        title: shown.title,
                        artifact: row,
                    });
                }
                if rows.len() == ask.limit || scanned >= LIBRARY_SCAN_BUDGET {
                    break 'walk more.then_some(here);
                }
            }
            if !batch.more {
                break None;
            }
        };
        let whole = !admissions.unsure;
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

    pub(in crate::application::service) async fn readable_titles(
        &self,
        caller: &ConversationCaller,
        chats: impl Iterator<Item = ConversationId>,
    ) -> Result<HashMap<ConversationId, Option<String>>, ConversationError> {
        let chats: Vec<_> = chats.collect();
        let mut admissions = Admissions::default();
        self.admit_library(caller, chats.clone(), &mut admissions)
            .await?;
        if admissions.unsure {
            return Err(ConversationError::Unavailable);
        }
        Ok(chats
            .into_iter()
            .filter_map(|chat| {
                let title = admissions.admitted(&chat)?.title.clone();
                Some((chat, title))
            })
            .collect())
    }

    async fn library_facets(
        &self,
        caller: &ConversationCaller,
        ask: &LibraryAsk,
        name_holds: Option<FoldedName>,
        admissions: &mut Admissions,
    ) -> Result<Option<Facets>, ConversationError> {
        let bound = FacetsBound {
            artifacts: LIBRARY_KINDS_ARTIFACTS,
            facets: LIBRARY_FACETS,
        };
        let Some(facets) = self
            .artifacts()?
            .facets(name_holds, bound)
            .await
            .map_err(store_error)?
        else {
            return Ok(None);
        };
        let chats: HashSet<_> = facets
            .iter()
            .filter_map(|facet| facet.conversation.as_ref())
            .collect();
        if chats.len() > LIBRARY_KINDS_CHATS {
            return Ok(None);
        }
        let mut met = [false; ArtifactKind::ALL.len()];
        let mut apps: BTreeSet<ExtensionAppId> = BTreeSet::new();
        for chunk in facets.chunks(WALK_BATCH) {
            let asked =
                admissions.undecided(chunk.iter().filter_map(|facet| facet.conversation.as_ref()));
            self.admit_library(caller, asked, admissions).await?;
            for facet in chunk {
                let owned = self.owned_reach(caller, &facet.owner, admissions);
                let undecided = facet
                    .conversation
                    .as_ref()
                    .is_some_and(|chat| admissions.undecided.contains(chat));
                if undecided || owned == Reached::Unsure {
                    return Ok(None);
                }
                let kept = Kept {
                    owned,
                    folder: facet.folder,
                    project: facet.project.as_ref(),
                };
                if ask
                    .shown(kept, facet.conversation.as_ref(), admissions)
                    .is_none()
                {
                    continue;
                }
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
        Ok(Some(Facets {
            kinds: ArtifactKind::ALL
                .into_iter()
                .zip(met)
                .filter_map(|(kind, met)| met.then_some(kind))
                .collect(),
            apps: (apps.len() <= LIBRARY_APPS).then(|| apps.into_iter().collect()),
        }))
    }

    pub(in crate::application::service) fn owned_reach(
        &self,
        caller: &ConversationCaller,
        owner: &ArtifactOwner,
        admissions: &mut Admissions,
    ) -> Reached {
        if let Some(reached) = admissions.owners.get(owner) {
            return *reached;
        }
        let reached = match self.may_on_owned(AccessAction::ArtifactRead, caller, owner) {
            Ok(true) => Reached::By(match owner.owner.subject() {
                OwnerRef::Person(_) => LibraryReach::Own,
                OwnerRef::Group(_) => LibraryReach::Group,
            }),
            Ok(false) => Reached::Not,
            Err(_) => {
                admissions.unsure = true;
                Reached::Unsure
            }
        };
        admissions.owners.insert(owner.clone(), reached);
        reached
    }

    async fn admit_library(
        &self,
        caller: &ConversationCaller,
        asked: Vec<ConversationId>,
        admissions: &mut Admissions,
    ) -> Result<(), ConversationError> {
        if asked.is_empty() {
            return Ok(());
        }
        let mut found: HashMap<ConversationId, ListedConversation> = HashMap::new();
        for archived in [false, true] {
            for listed in self
                .inner
                .listing
                .listed(&asked, archived, &Reader::Owner)
                .await?
            {
                found.insert(listed.conversation.id().clone(), listed);
            }
        }
        let mut admitted: Vec<(ConversationId, Admitted)> = Vec::new();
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
            .listed_channels(admitted.iter().map(|(id, _)| id.clone()).collect())
            .await?;
        for conversation in asked {
            admissions.decided.insert(conversation, None);
        }
        for (conversation, mut each) in admitted {
            each.channel = channels.get(&conversation).cloned();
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
#[path = "../../../../tests/conversation/artifact_library.rs"]
mod tests;
