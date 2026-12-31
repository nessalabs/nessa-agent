use super::{ConversationError, ConversationFuture, LiveChanges};
use nessa_auth_ports::{
    application::session::SignedIn,
    domain::{OrganizationId, PrincipalId},
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::{
    CompanionLends, CompanionUse, CompanionUseNumber, ConversationCompanion,
};
use nessa_types::app_identity::ExtensionAppId;
use std::{
    collections::HashMap,
    fmt,
    sync::atomic::{AtomicU64, Ordering},
    sync::{Arc, Mutex, PoisonError},
};

pub const MAX_COMPANIONS: usize = 8;
pub const MOST_BESIDE: usize = 9;
const _: () = assert!(MOST_BESIDE == MAX_COMPANIONS + 1);

const NESSAS_VIEWS: [&str; 1] = ["simulator"];

pub trait CompanionViews: Send + Sync {
    fn declared<'a>(
        &'a self,
        views: &'a [(ExtensionAppId, String)],
    ) -> ConversationFuture<'a, Vec<bool>>;
}

pub trait LentToolNames: Send + Sync {
    fn command(&self) -> &str;
    fn everywhere<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> ConversationFuture<'a, Vec<LendsEverywhere>>;
    fn names<'a>(
        &'a self,
        standing: &'a [KeptCompanion],
        everywhere: &'a [LendsEverywhere],
    ) -> ConversationFuture<'a, Vec<String>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LendsEverywhere {
    pub app: ExtensionAppId,
    pub principal: PrincipalId,
    pub acts_for: PrincipalId,
    pub organization: OrganizationId,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CompanionOwner {
    Nessa,
    App(ExtensionAppId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanionKey {
    pub owner: CompanionOwner,
    pub view: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanionWords {
    pub at: Option<String>,
    pub title: String,
    pub status: Option<String>,
    pub lends: CompanionLends,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Companion {
    pub key: CompanionKey,
    pub words: CompanionWords,
}

#[derive(Clone)]
pub struct SetterSignIn(pub Arc<dyn SignedIn>);

#[derive(Clone, Debug)]
pub struct PlacedCompanion {
    pub companion: Companion,
    pub signed_in: SetterSignIn,
}

impl PlacedCompanion {
    pub fn by(signed_in: impl SignedIn + 'static, companion: Companion) -> Self {
        Self {
            companion,
            signed_in: SetterSignIn(Arc::new(signed_in)),
        }
    }
}

impl fmt::Debug for SetterSignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SetterSignIn")
    }
}

impl PartialEq for SetterSignIn {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SetterSignIn {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCompanion {
    pub companion: Companion,
    pub set_by: PrincipalId,
    pub signed_in: SetterSignIn,
    pub set_for: PrincipalId,
    pub organization: OrganizationId,
    pub last_use: Option<CompanionUse>,
}

impl CompanionKey {
    pub fn is_nessas_own(&self) -> bool {
        self.owner == CompanionOwner::Nessa && NESSAS_VIEWS.contains(&self.view.as_str())
    }
}

impl KeptCompanion {
    pub fn view(self) -> ConversationCompanion {
        ConversationCompanion {
            last_use: self.last_use,
            ..self.companion.view()
        }
    }

    fn lends_as(&self, other: &Self) -> bool {
        self.companion.key == other.companion.key
            && self.companion.words.at == other.companion.words.at
            && self.companion.words.lends == other.companion.words.lends
            && self.set_by == other.set_by
            && self.set_for == other.set_for
            && self.organization == other.organization
    }
}

impl Companion {
    pub(super) fn view(self) -> ConversationCompanion {
        ConversationCompanion {
            plugin_id: match self.key.owner {
                CompanionOwner::Nessa => None,
                CompanionOwner::App(app) => Some(app.as_str().to_owned()),
            },
            view: self.key.view,
            at: self.words.at,
            title: self.words.title,
            status: self.words.status,
            lends: self.words.lends,
            last_use: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompanionsFull;

#[derive(Debug)]
pub enum CompanionError {
    NotAllowed,
    Chat(ConversationError),
}

impl From<ConversationError> for CompanionError {
    fn from(error: ConversationError) -> Self {
        Self::Chat(error)
    }
}

type ByChat = HashMap<ConversationId, Vec<KeptCompanion>>;

#[derive(Default)]
pub struct Companions {
    by_chat: Mutex<ByChat>,
    uses: AtomicU64,
    order: tokio::sync::Mutex<()>,
    views: Option<Arc<dyn CompanionViews>>,
    pub(super) lent_tools: Option<Arc<dyn LentToolNames>>,
}

impl Companions {
    pub(super) fn new(
        views: Option<Arc<dyn CompanionViews>>,
        lent_tools: Option<Arc<dyn LentToolNames>>,
    ) -> Self {
        Self {
            views,
            lent_tools,
            ..Default::default()
        }
    }

    pub fn views(&self) -> Option<Arc<dyn CompanionViews>> {
        self.views.clone()
    }

    fn with<R>(&self, f: impl FnOnce(&mut ByChat) -> R) -> R {
        f(&mut self.by_chat.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn kept(&self, chat: &ConversationId) -> Vec<KeptCompanion> {
        self.with(|chats| chats.get(chat).cloned().unwrap_or_default())
    }

    pub fn still_lends(&self, chat: &ConversationId, read: &KeptCompanion) -> bool {
        self.with(|chats| {
            chats
                .get(chat)
                .is_some_and(|kept| kept.iter().any(|one| one.lends_as(read)))
        })
    }

    pub fn used(
        &self,
        chat: &ConversationId,
        read: &KeptCompanion,
        tool: &str,
        sent: Vec<CompanionUseNumber>,
        now_ms: u64,
    ) -> Option<u64> {
        self.with(|chats| {
            let kept = chats.get_mut(chat).into_iter().flatten();
            let one = kept.into_iter().find(|one| one.lends_as(read))?;
            let number = now_ms.max(self.uses.load(Ordering::Relaxed) + 1);
            self.uses.store(number, Ordering::Relaxed);
            one.last_use = Some(CompanionUse {
                number,
                tool: tool.to_owned(),
                sent,
                answered: None,
            });
            Some(number)
        })
    }

    pub fn answered(
        &self,
        chat: &ConversationId,
        number: u64,
        answered: Vec<CompanionUseNumber>,
    ) -> bool {
        self.with(|chats| {
            let kept = chats.get_mut(chat).into_iter().flatten();
            let mut uses = kept.filter_map(|one| one.last_use.as_mut());
            let this = uses.find(|one| one.number == number);
            this.map(|this| this.answered = Some(answered)).is_some()
        })
    }

    pub async fn in_order(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.order.lock().await
    }

    pub fn has_no_room(&self, chat: &ConversationId, key: &CompanionKey) -> bool {
        self.with(|chats| {
            chats.get(chat).is_some_and(|kept| {
                kept.len() >= MAX_COMPANIONS && kept.iter().all(|one| &one.companion.key != key)
            })
        })
    }

    pub fn set(
        &self,
        chat: &ConversationId,
        mut companion: KeptCompanion,
    ) -> Result<bool, CompanionsFull> {
        self.with(|chats| {
            let kept = chats.entry(chat.clone()).or_default();
            let key = &companion.companion.key;
            if let Some(one) = kept.iter_mut().find(|one| &one.companion.key == key) {
                let changed = one.companion != companion.companion || !one.lends_as(&companion);
                if one.companion.words.at == companion.companion.words.at {
                    companion.last_use = one.last_use.take();
                }
                *one = companion;
                return Ok(changed);
            }
            if kept.len() >= MAX_COMPANIONS {
                return Err(CompanionsFull);
            }
            kept.push(companion);
            Ok(true)
        })
    }

    pub fn remove(&self, chat: &ConversationId, key: &CompanionKey, at: Option<&str>) -> bool {
        self.with(|chats| {
            let Some(kept) = chats.get_mut(chat) else {
                return false;
            };
            let before = kept.len();
            kept.retain(|one| {
                let shows = one.companion.words.at.as_deref();
                &one.companion.key != key || (at.is_some() && shows != at)
            });
            let removed = kept.len() < before;
            if kept.is_empty() {
                chats.remove(chat);
            }
            removed
        })
    }

    pub async fn forget(&self, chat: &ConversationId) {
        let _order = self.in_order().await;
        self.with(|chats| chats.remove(chat));
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.with(|chats| chats.is_empty())
    }

    pub fn wake(&self, changes: &LiveChanges) {
        let chats: Vec<_> = self.with(|chats| chats.keys().cloned().collect());
        chats.iter().for_each(|chat| changes.publish(chat));
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/companions.rs"]
pub(in crate::application) mod tests;
