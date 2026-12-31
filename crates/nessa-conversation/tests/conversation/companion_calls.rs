use super::*;
use crate::application::companions::tests::someones;
use crate::application::{
    AppHoldings, Companion, CompanionError, CompanionKey, CompanionOwner, CompanionViews,
    CompanionWords, ConversationFuture, ConversationRepository, HeldGrant, KeptCompanion,
    LendsEverywhere, LentToolNames, OwnerTransfer, PlacedCompanion, ReadOpening, RevisionHold,
    ShareGrant, ShareGrantChange, ShareGrantList, ShareGrantReceipt, ShareGrants, SharedUseWiring,
    MAX_COMPANIONS,
};
use nessa_auth_ports::{
    application::{
        app_credential::{AppReach, AppReaches, AppRights},
        credential_admin::AuthRevisionSource,
        group_admin::{GroupClosure, GroupClosureReader},
        ports::{AccessError, PortFuture, RegistryFence},
        resource_shares::{ShareRole, ShareRow, ShareRows, SharedKind, SharedResource},
    },
    domain::{CredentialId, GroupId, OrganizationId, Owner, OwnerRef},
};
use nessa_session_view::view::{CompanionLends, CompanionUseNumber};
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;

const PHONES: &str = "app:person:phones";

struct Shares(
    Mutex<Option<Vec<ShareRow>>>,
    Mutex<Result<Option<String>, ConversationError>>,
);

impl Shares {
    fn none() -> Arc<Self> {
        Arc::new(Self(Mutex::new(Some(Vec::new())), Mutex::new(Ok(None))))
    }

    fn with(&self, role: ShareRole, subject: OwnerRef, ends_at_ms: Option<u64>) {
        *self.0.lock().unwrap() = Some(vec![ShareRow {
            subject,
            role,
            ends_at_ms,
        }]);
    }
}

impl ShareRows for Shares {
    fn reaching(
        &self,
        _: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        assert_eq!(resource.kind, SharedKind::Conversation);
        self.0
            .lock()
            .unwrap()
            .clone()
            .ok_or(AccessError::Unavailable)
    }
}

impl RegistryFence for Shares {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>> {
        Box::pin(async { Ok(Box::new(()) as Box<dyn Send>) })
    }
}

impl AuthRevisionSource for Shares {
    fn revision(&self) -> Result<u64, AccessError> {
        Ok(1)
    }

    fn subscribe(&self) -> Result<std::sync::mpsc::Receiver<u64>, AccessError> {
        Err(AccessError::Unavailable)
    }
}

impl ShareGrants for Shares {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>> {
        unreachable!("lending asks for no single grant")
    }
    fn change(&self, _: ShareGrantChange) -> ConversationFuture<'_, ShareGrantReceipt> {
        unreachable!("lending changes no grant")
    }
    fn grants<'a>(&'a self, id: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList> {
        Box::pin(async move {
            let receiver = self.1.lock().unwrap().clone()?;
            let grant = |receiver| ShareGrant {
                conversation_id: id.clone(),
                principal_id: PrincipalId::new("kai").unwrap(),
                receiver_id: Some(receiver),
                credential_id: CredentialId::new("phone-key").unwrap(),
                access: crate::domain::ShareAccess::read(),
                policy_revision: 1,
                granted_at_ms: 0,
            };
            Ok(ShareGrantList {
                grants: receiver.into_iter().map(grant).collect(),
                change_revision: 1,
            })
        })
    }
    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, Option<crate::domain::ToolPolicy>> {
        unreachable!("lending reads no policy")
    }
    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        unreachable!("lending holds no revision")
    }
}

#[derive(Default)]
struct Views {
    undeclared: Mutex<Vec<String>>,
    unread: Mutex<bool>,
    holds_nothing: Mutex<bool>,
    pauses: Mutex<Option<Arc<tokio::sync::Barrier>>>,
    deletes: Mutex<Option<(ConversationService, ConversationId)>>,
    deleting: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl CompanionViews for Views {
    fn declared<'a>(
        &'a self,
        views: &'a [(ExtensionAppId, String)],
    ) -> ConversationFuture<'a, Vec<bool>> {
        Box::pin(async move {
            let pauses = self.pauses.lock().unwrap().take();
            if let Some(pause) = pauses {
                pause.wait().await;
                pause.wait().await;
            }
            let deletes = self.deletes.lock().unwrap().take();
            if let Some((service, id)) = deletes {
                let mut deleting = tokio::spawn(async move { delete(&service, &id).await });
                let left_waiting = std::time::Duration::from_millis(200);
                if tokio::time::timeout(left_waiting, &mut deleting)
                    .await
                    .is_err()
                {
                    *self.deleting.lock().unwrap() = Some(deleting);
                }
            }
            if *self.unread.lock().unwrap() {
                return Err(ConversationError::Unavailable);
            }
            let undeclared = self.undeclared.lock().unwrap();
            Ok(views
                .iter()
                .map(|(_, view)| !undeclared.contains(view))
                .collect())
        })
    }
}

impl AppHoldings for Views {
    fn holds<'a>(&'a self, _: &'a PrincipalId) -> ConversationFuture<'a, Vec<PluginRight>> {
        Box::pin(async move {
            Ok(if *self.holds_nothing.lock().unwrap() {
                Vec::new()
            } else {
                vec![PluginRight::SessionsChangeEverywhere]
            })
        })
    }

    fn project_of<'a>(&'a self, _: &'a PrincipalId) -> ConversationFuture<'a, Option<ChannelId>> {
        Box::pin(async { Ok(None) })
    }
}

impl AppReaches for Views {
    fn reach(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
        _: u64,
    ) -> Result<Option<AppReach>, AccessError> {
        let app = principal.as_str().strip_prefix("app:person:");
        Ok(app.map(|app| AppReach {
            app: ExtensionAppId::new(app).unwrap(),
            acts_for: PrincipalId::new("person").unwrap(),
            rights: AppRights::new(PluginRight::SessionsChangeEverywhere, &[]),
        }))
    }
}

impl GroupClosureReader for Views {
    fn closure(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        let member = principal.as_str() == "person";
        let team = member.then(|| GroupId::new("team").unwrap());
        Ok(GroupClosure {
            revision: 1,
            groups: team.into_iter().collect(),
            stands_for: None,
        })
    }
}

async fn delete(service: &ConversationService, id: &ConversationId) {
    let answer = service.delete(id.clone(), caller("person", "delete")).await;
    assert!(
        matches!(
            answer,
            Ok(true) | Err(ConversationError::DeletionIncomplete(_))
        ),
        "{answer:?}"
    );
}

struct Beside {
    fixture: Fixture,
    views: Arc<Views>,
    chat: ConversationId,
}

fn key(view: &str) -> CompanionKey {
    CompanionKey {
        owner: CompanionOwner::App(ExtensionAppId::new("phones").unwrap()),
        view: view.to_owned(),
    }
}

fn placed(companion: Companion) -> PlacedCompanion {
    PlacedCompanion {
        companion,
        signed_in: someones(),
    }
}

fn of_nessa(view: &str) -> Companion {
    Companion {
        key: CompanionKey {
            owner: CompanionOwner::Nessa,
            view: view.to_owned(),
        },
        words: companion(view, "iPhone 17").words,
    }
}

fn companion(view: &str, title: &str) -> Companion {
    Companion {
        key: key(view),
        words: CompanionWords {
            at: Some("udid-1".to_owned()),
            title: title.to_owned(),
            status: Some("Running".to_owned()),
            lends: CompanionLends::Everything,
        },
    }
}

impl Beside {
    async fn a_chat() -> Self {
        Self::a_chat_with(RequestedConversation::default()).await
    }

    async fn a_chat_with(asked: RequestedConversation) -> Self {
        Self::a_chat_with_lent(asked, None).await
    }

    async fn a_chat_with_lent(
        asked: RequestedConversation,
        lent_tools: Option<Arc<dyn crate::application::LentToolNames>>,
    ) -> Self {
        Self::a_chat_shared_as(asked, lent_tools, None).await
    }

    async fn a_chat_shared_as(
        asked: RequestedConversation,
        lent_tools: Option<Arc<dyn crate::application::LentToolNames>>,
        shares: Option<Arc<Shares>>,
    ) -> Self {
        let views = Arc::new(Views::default());
        let fixture = Fixture::knowing_apps_with_wiring(views.clone(), |_, _, wiring| {
            wiring.companion_views = Some(views.clone());
            wiring.app_holdings = Some(views.clone());
            wiring.lent_tools = lent_tools;
            wiring.note_authors = shares.clone().map(|shares| shares as _);
            wiring.shared_use = shares.map(|shares| SharedUseWiring {
                fence: shares.clone(),
                revisions: shares.clone(),
                rows: shares,
            });
        });
        let chat = new_id();
        fixture
            .service
            .create(chat.clone(), caller("person", "create"), asked)
            .await
            .unwrap();
        Self {
            fixture,
            views,
            chat,
        }
    }

    async fn sets(&self, who: &str, view: &str, title: &str) -> Result<bool, CompanionError> {
        self.fixture
            .service
            .set_companion(
                self.chat.clone(),
                caller(who, "set"),
                placed(companion(view, title)),
            )
            .await
    }

    async fn removes(&self, who: &str, view: &str) -> Result<bool, CompanionError> {
        self.fixture
            .service
            .remove_companion(self.chat.clone(), caller(who, "remove"), key(view), None)
            .await
    }

    async fn moves(&self, from: OwnerRef, to: OwnerRef) {
        let person = caller("person", "give");
        let of = |subject| Owner::new(person.organization_id.clone(), subject);
        let transfer = OwnerTransfer {
            from: of(from),
            to: of(to),
            initiator: person.principal_id.clone(),
            surface: "panel".into(),
            action: "give".into(),
            at_ms: 5,
        };
        let moving = self.fixture.service.owner_moves().moving().await;
        let moved = self
            .fixture
            .metadata
            .transfer(&self.chat, &transfer, &moving);
        assert!(moved.await.unwrap());
    }

    async fn goes_to_the_team_during_a_check(&self) {
        let pause = Arc::new(tokio::sync::Barrier::new(2));
        *self.views.pauses.lock().unwrap() = Some(pause.clone());
        pause.wait().await;
        let person = OwnerRef::Person(PrincipalId::new("person").unwrap());
        let team = OwnerRef::Group(GroupId::new("team").unwrap());
        self.moves(person, team).await;
        pause.wait().await;
    }

    async fn shown(&self) -> Vec<String> {
        self.shown_to("person").await
    }

    async fn shown_to(&self, who: &str) -> Vec<String> {
        self.fixture
            .service
            .read(self.chat.clone(), caller(who, "read"))
            .await
            .unwrap()
            .companions
            .into_iter()
            .map(|one| one.title)
            .collect()
    }
}

#[tokio::test]
async fn spec_companion_003_listed_in_order_and_followers_told() {
    let beside = Beside::a_chat().await;
    let mut heard = beside.fixture.service.live_changes(&beside.chat);
    assert!(beside.sets(PHONES, "phone", "iPhone 17e").await.unwrap());
    assert!(heard.has_changed().unwrap());
    assert!(!beside.sets(PHONES, "phone", "iPhone 17e").await.unwrap());
    assert!(beside.sets(PHONES, "logs", "Logs").await.unwrap());
    assert_eq!(beside.shown().await, ["iPhone 17e", "Logs"]);
    heard.borrow_and_update();
    assert!(beside.removes("person", "phone").await.unwrap());
    assert!(heard.has_changed().unwrap());
    assert!(!beside.removes("person", "phone").await.unwrap());
    assert_eq!(beside.shown().await, ["Logs"]);
}

#[tokio::test]
async fn spec_companion_002_removed_while_it_is_being_set_stays_away() {
    let beside = Beside::a_chat().await;
    beside.sets(PHONES, "phone", "iPhone 17").await.unwrap();
    let pause = Arc::new(tokio::sync::Barrier::new(2));
    *beside.views.pauses.lock().unwrap() = Some(pause.clone());
    let removed_meanwhile = async {
        pause.wait().await;
        let goes_on = async {
            for _ in 0..50 {
                tokio::task::yield_now().await;
            }
            pause.wait().await;
        };
        tokio::join!(beside.removes("person", "phone"), goes_on).0
    };
    let (set, removed) = tokio::join!(
        beside.sets(PHONES, "phone", "iPhone Air"),
        removed_meanwhile
    );
    assert!(set.unwrap() && removed.unwrap());
    assert!(beside.fixture.service.no_companions());
}

#[tokio::test]
async fn spec_companion_002_removed_only_while_it_shows_what_is_named() {
    let beside = Beside::a_chat().await;
    let mut phone = companion("phone", "iPhone");
    phone.words.at = Some("17".to_owned());
    let service = &beside.fixture.service;
    let chat = || beside.chat.clone();
    let set = service.set_companion(chat(), caller(PHONES, "set"), placed(phone));
    assert!(set.await.unwrap());
    let removes = |at: &str| {
        let person = caller("person", "remove");
        service.remove_companion(chat(), person, key("phone"), Some(at.to_owned()))
    };
    assert!(!removes("air").await.unwrap());
    assert_eq!(beside.shown().await, ["iPhone"]);
    assert!(removes("17").await.unwrap());
    assert!(service.no_companions());
}

#[tokio::test]
async fn spec_companion_003_right_turned_off_and_followers_told() {
    let beside = Beside::a_chat().await;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    let heard = beside.fixture.service.live_changes(&beside.chat);
    *beside.views.holds_nothing.lock().unwrap() = true;
    beside.fixture.service.companion_views_changed();
    assert!(heard.has_changed().unwrap());
    assert!(beside.shown().await.is_empty());
    *beside.views.holds_nothing.lock().unwrap() = false;
    assert_eq!(beside.shown().await, ["iPhone"]);
}

#[tokio::test]
async fn spec_companion_003_not_shown_once_the_chat_is_anothers() {
    let beside = Beside::a_chat().await;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    let person = |who: &str| OwnerRef::Person(PrincipalId::new(who).unwrap());
    let team = OwnerRef::Group(GroupId::new("team").unwrap());
    beside.moves(person("person"), team.clone()).await;
    beside.moves(team, person("another")).await;
    for unread in [false, true, false] {
        *beside.views.unread.lock().unwrap() = unread;
        assert!(beside.shown_to("another").await.is_empty());
    }
    beside.moves(person("another"), person("person")).await;
    assert_eq!(beside.shown().await, ["iPhone"]);
}

#[tokio::test]
async fn spec_companion_003_chat_given_away_while_its_companions_are_checked() {
    for opening in [ReadOpening::Open, ReadOpening::LiveOnly] {
        let beside = Beside::a_chat().await;
        beside.sets(PHONES, "phone", "iPhone").await.unwrap();
        let pause = Arc::new(tokio::sync::Barrier::new(2));
        *beside.views.pauses.lock().unwrap() = Some(pause.clone());
        let person = |who: &str| OwnerRef::Person(PrincipalId::new(who).unwrap());
        let team = || OwnerRef::Group(GroupId::new("team").unwrap());
        let reads =
            beside
                .fixture
                .service
                .read_at(beside.chat.clone(), caller("person", "read"), opening);
        let gives_away = async {
            pause.wait().await;
            beside.moves(person("person"), team()).await;
            beside.moves(team(), person("another")).await;
            pause.wait().await;
        };
        let (read, ()) = tokio::join!(reads, gives_away);
        assert!(matches!(read, Err(ConversationError::NotFound)));
    }
}

#[tokio::test]
async fn spec_companion_003_chat_given_to_the_readers_team_while_its_companions_are_checked() {
    for opening in [ReadOpening::Open, ReadOpening::LiveOnly] {
        let beside = Beside::a_chat().await;
        beside.sets(PHONES, "phone", "iPhone").await.unwrap();
        let (read, ()) = tokio::join!(
            beside
                .fixture
                .service
                .read_at(beside.chat.clone(), caller("person", "read"), opening),
            beside.goes_to_the_team_during_a_check()
        );
        assert!(read.unwrap().0.companions.is_empty());
    }
}

#[tokio::test]
async fn spec_companion_002_refused_when_the_chat_goes_to_a_team_while_it_is_checked() {
    let beside = Beside::a_chat().await;
    let (set, ()) = tokio::join!(
        beside.sets(PHONES, "phone", "iPhone"),
        beside.goes_to_the_team_during_a_check()
    );
    assert!(set.is_err());
    assert!(beside.fixture.service.no_companions());
}

#[tokio::test]
async fn spec_companion_004_place_given_up_only_when_known_to_be_gone() {
    let beside = Beside::a_chat().await;
    for n in 0..MAX_COMPANIONS {
        let view = format!("v{n}");
        beside.sets(PHONES, &view, &view).await.unwrap();
    }
    *beside.views.unread.lock().unwrap() = true;
    assert!(beside.shown().await.is_empty());
    assert!(matches!(
        beside.sets(PHONES, "ninth", "Ninth").await,
        Err(CompanionError::Chat(ConversationError::Unavailable))
    ));
    *beside.views.unread.lock().unwrap() = false;
    assert_eq!(beside.shown().await.len(), MAX_COMPANIONS);
    beside
        .views
        .undeclared
        .lock()
        .unwrap()
        .push("v0".to_owned());
    beside.sets(PHONES, "ninth", "Ninth").await.unwrap();
    let shown = beside.shown().await;
    assert_eq!(shown.len(), MAX_COMPANIONS);
    assert_eq!(shown.first().map(String::as_str), Some("v1"));
    assert_eq!(shown.last().map(String::as_str), Some("Ninth"));
}

#[tokio::test]
async fn spec_companion_004_gone_with_the_chat() {
    let beside = Beside::a_chat().await;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    delete(&beside.fixture.service, &beside.chat).await;
    assert!(beside.fixture.service.no_companions());
    assert!(beside.sets(PHONES, "phone", "iPhone").await.is_err());
    assert!(beside.fixture.service.no_companions());
}

#[tokio::test]
async fn spec_companion_004_ninth_refused_as_a_stranger_and_an_undeclared_view_are() {
    let beside = Beside::a_chat().await;
    beside
        .views
        .undeclared
        .lock()
        .unwrap()
        .push("undeclared".to_owned());
    assert!(matches!(
        beside.sets(PHONES, "undeclared", "No").await,
        Err(CompanionError::Chat(ConversationError::MethodUnavailable))
    ));
    assert!(matches!(
        beside.sets("stranger", "phone", "No").await,
        Err(CompanionError::Chat(ConversationError::NotFound))
    ));
    for n in 0..MAX_COMPANIONS {
        let view = format!("v{n}");
        beside.sets(PHONES, &view, &view).await.unwrap();
    }
    assert!(matches!(
        beside.sets(PHONES, "ninth", "No").await,
        Err(CompanionError::Chat(
            ConversationError::PrincipalLimitReached
        ))
    ));
    assert!(matches!(
        beside.removes("stranger", "v0").await,
        Err(CompanionError::Chat(ConversationError::NotFound))
    ));
    assert_eq!(beside.shown().await.len(), MAX_COMPANIONS);
}

#[tokio::test]
async fn spec_companion_004_set_during_delete() {
    let beside = Beside::a_chat().await;
    let deletes = (beside.fixture.service.clone(), beside.chat.clone());
    *beside.views.deletes.lock().unwrap() = Some(deletes);
    assert!(matches!(
        beside.sets(PHONES, "phone", "iPhone").await,
        Err(CompanionError::Chat(ConversationError::Deleted))
    ));
    let deleting = beside.views.deleting.lock().unwrap().take();
    deleting
        .expect("the deletion waits for the one being set")
        .await
        .unwrap();
    assert!(beside.fixture.service.no_companions());
}

#[tokio::test]
async fn spec_companion_003_kept_while_its_chat_is_archived() {
    let beside = Beside::a_chat().await;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    for archived in [true, false] {
        beside
            .fixture
            .service
            .archive(beside.chat.clone(), caller("person", "archive"), archived)
            .await
            .unwrap();
        assert_eq!(beside.shown().await, ["iPhone"]);
    }
}

#[tokio::test]
async fn spec_companion_001_a_person_puts_only_nessas_own_views_there() {
    let beside = Beside::a_chat().await;
    let sets = |who: &str, view: &str| {
        let who = caller(who, "set");
        beside
            .fixture
            .service
            .set_companion(beside.chat.clone(), who, placed(of_nessa(view)))
    };
    assert!(matches!(
        sets("person", "teapot").await,
        Err(CompanionError::Chat(ConversationError::MethodUnavailable))
    ));
    assert!(matches!(
        sets(PHONES, "simulator").await,
        Err(CompanionError::NotAllowed)
    ));
    assert!(beside.shown().await.is_empty());
    assert!(sets("person", "simulator").await.unwrap());
    assert!(!sets("person", "simulator").await.unwrap());
    assert_eq!(beside.shown().await, ["iPhone 17"]);
}

#[tokio::test]
async fn spec_companion_001_002_another_plugins_and_a_persons_are_refused_by_the_policy() {
    let beside = Beside::a_chat().await;
    let not_allowed = |answer| matches!(answer, Err(CompanionError::NotAllowed));
    assert!(not_allowed(beside.sets("person", "phone", "No").await));
    assert!(not_allowed(
        beside.sets("app:person:other", "phone", "No").await
    ));
    assert!(beside.shown().await.is_empty());
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    assert!(not_allowed(
        beside.removes("app:person:other", "phone").await
    ));
    assert_eq!(beside.shown().await, ["iPhone"]);
    assert!(beside.removes(PHONES, "phone").await.unwrap());
}

#[tokio::test]
async fn spec_lent_002_what_stands_beside_a_chat_is_that_chats_alone_and_only_while_known() {
    let beside = Beside::a_chat().await;
    let service = &beside.fixture.service;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    let standing = service.standing_companions(&beside.chat).await.unwrap();
    let [phone] = &standing[..] else {
        panic!("one stands");
    };
    assert_eq!(phone.companion.key.view, "phone");
    assert_eq!(phone.set_by.as_str(), PHONES);
    assert_eq!(phone.set_for.as_str(), "person");
    let other = service.standing_companions(&new_id()).await.unwrap();
    assert!(other.is_empty());
    *beside.views.unread.lock().unwrap() = true;
    assert!(matches!(
        service.standing_companions(&beside.chat).await,
        Err(ConversationError::Unavailable)
    ));
    *beside.views.unread.lock().unwrap() = false;
    beside.removes("person", "phone").await.unwrap();
    let gone = service.standing_companions(&beside.chat).await.unwrap();
    assert!(gone.is_empty());
}

#[tokio::test]
async fn spec_lent_002_010_one_changed_while_it_is_read_no_longer_lends() {
    let read_while = |changed: Option<Companion>| async move {
        let beside = Beside::a_chat().await;
        beside.sets(PHONES, "phone", "iPhone").await.unwrap();
        let service = &beside.fixture.service;
        let read = service.standing_companions(&beside.chat).await;
        let read = read.unwrap().remove(0);
        assert_eq!(read.companion.words.at.as_deref(), Some("udid-1"));
        let pause = Arc::new(tokio::sync::Barrier::new(2));
        *beside.views.pauses.lock().unwrap() = Some(pause.clone());
        let changes = async {
            pause.wait().await;
            beside.removes("person", "phone").await.unwrap();
            if let Some(changed) = changed {
                let by = caller(PHONES, "set");
                let set = service.set_companion(beside.chat.clone(), by, placed(changed));
                set.await.unwrap();
            }
            pause.wait().await;
        };
        let lends = service.companion_lends_steady(&beside.chat, &read);
        let (lends, ()) = tokio::join!(lends, changes);
        lends.unwrap().is_some()
    };
    assert!(!read_while(None).await);
    let mut moved = companion("phone", "iPhone");
    moved.words.at = Some("udid-2".to_owned());
    assert!(!read_while(Some(moved)).await);
    let mut only_looks = companion("phone", "iPhone");
    only_looks.words.lends = CompanionLends::Reading;
    assert!(!read_while(Some(only_looks)).await);
    let mut says_more = companion("phone", "iPhone 17e");
    says_more.words.status = Some("Locked".to_owned());
    assert!(read_while(Some(says_more)).await);
}

#[tokio::test]
async fn spec_lent_011_the_last_use_is_told_and_kept_until_another_thing_is_shown() {
    let beside = Beside::a_chat().await;
    let service = &beside.fixture.service;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    beside.sets(PHONES, "logs", "Logs").await.unwrap();
    let read = service.standing_companions(&beside.chat).await;
    let read = read.unwrap().remove(0);
    let last = || async {
        let view = service.read(beside.chat.clone(), caller("person", "read"));
        let companions = view.await.unwrap().companions;
        companions.into_iter().map(|one| one.last_use)
    };
    assert!(last().await.all(|one| one.is_none()));
    let mut heard = service.live_changes(&beside.chat);
    heard.borrow_and_update();
    let x = || {
        vec![CompanionUseNumber {
            name: "x".to_owned(),
            value: 5000,
        }]
    };
    let number = service.companion_used(&beside.chat, &read, "tap", x());
    let number = number.unwrap();
    assert!(heard.has_changed().unwrap());
    let first = last().await.collect::<Vec<_>>();
    let used = first[0].as_ref().unwrap();
    assert_eq!((used.tool.as_str(), &used.sent), ("tap", &x()));
    assert_eq!((&used.answered, &first[1]), (&None, &None));
    let mut only_looks = companion("phone", "iPhone");
    only_looks.words.lends = CompanionLends::Reading;
    let set = service.set_companion(
        beside.chat.clone(),
        caller(PHONES, "set"),
        placed(only_looks),
    );
    set.await.unwrap();
    heard.borrow_and_update();
    service.companion_answered(&beside.chat, number, x());
    assert!(heard.has_changed().unwrap());
    let answered = last().await.next().unwrap().unwrap();
    let told = (answered.number, answered.answered);
    assert_eq!(told, (number, Some(x())));
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    service.companion_used(&beside.chat, &read, "tap", x());
    let again = last().await.next().unwrap().unwrap();
    assert!(again.number > used.number);
    service.companion_answered(&beside.chat, number, x());
    assert_eq!(last().await.next().unwrap(), Some(again.clone()));
    assert_eq!(again.answered, None);

    beside.sets(PHONES, "phone", "iPhone 17").await.unwrap();
    assert_eq!(last().await.next().unwrap(), Some(again));
    let mut moved = companion("phone", "iPhone 17");
    moved.words.at = Some("udid-2".to_owned());
    let set = service.set_companion(beside.chat.clone(), caller(PHONES, "set"), placed(moved));
    set.await.unwrap();
    assert_eq!(last().await.next().unwrap(), None);
    heard.borrow_and_update();
    service.companion_used(&beside.chat, &read, "tap", x());
    service.companion_answered(&beside.chat, number, x());
    assert!(!heard.has_changed().unwrap());
    assert_eq!(last().await.next().unwrap(), None);
}

#[tokio::test]
async fn spec_lent_004_a_chat_given_away_lends_nothing_and_waits_for_a_use_let_through() {
    let beside = Beside::a_chat().await;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    let service = &beside.fixture.service;
    let read = service.standing_companions(&beside.chat).await;
    let read = read.unwrap().remove(0);
    let lends = || service.companion_lends_steady(&beside.chat, &read);
    let person = |who: &str| OwnerRef::Person(PrincipalId::new(who).unwrap());
    let team = || OwnerRef::Group(GroupId::new("team").unwrap());

    let let_through = lends().await.unwrap().expect("it still lends");
    let gives = beside.moves(person("person"), team());
    tokio::pin!(gives);
    let moment = std::time::Duration::from_millis(50);
    assert!(tokio::time::timeout(moment, &mut gives).await.is_err());
    drop(let_through);
    gives.await;

    let pause = Arc::new(tokio::sync::Barrier::new(2));
    *beside.views.pauses.lock().unwrap() = Some(pause.clone());
    let gives_on = async {
        pause.wait().await;
        beside.moves(team(), person("another")).await;
        pause.wait().await;
    };
    let (lent, ()) = tokio::join!(lends(), gives_on);
    assert!(lent.unwrap().is_none());
    assert!(service.inner.companions.kept(&beside.chat).contains(&read));
}

#[tokio::test]
async fn spec_lent_009_what_a_person_put_there_is_not_lent_once_the_chat_is_anothers() {
    let beside = Beside::a_chat().await;
    let service = &beside.fixture.service;
    let by = caller("person", "set");
    let set = service.set_companion(beside.chat.clone(), by, placed(of_nessa("simulator")));
    assert!(set.await.unwrap());
    let read = service.standing_companions(&beside.chat).await;
    let read = read.unwrap().remove(0);
    let lends = || service.companion_lends_steady(&beside.chat, &read);
    let person = |who: &str| OwnerRef::Person(PrincipalId::new(who).unwrap());
    let team = || OwnerRef::Group(GroupId::new("team").unwrap());

    let let_through = lends().await.unwrap().expect("it lends to its own chat");
    let gives = beside.moves(person("person"), team());
    tokio::pin!(gives);
    let moment = std::time::Duration::from_millis(50);
    assert!(tokio::time::timeout(moment, &mut gives).await.is_err());
    drop(let_through);
    gives.await;
    beside.moves(team(), person("another")).await;

    assert!(lends().await.unwrap().is_none());
    let lent = service.standing_companions(&beside.chat).await.unwrap();
    assert!(lent.is_empty());
}

struct Names(Mutex<Vec<String>>, Mutex<Vec<LendsEverywhere>>);

impl LentToolNames for Names {
    fn command(&self) -> &str {
        "/opt/nessa"
    }

    fn everywhere<'a>(
        &'a self,
        _: &'a OrganizationId,
    ) -> ConversationFuture<'a, Vec<LendsEverywhere>> {
        let everywhere = self.1.lock().unwrap().clone();
        Box::pin(async move { Ok(everywhere) })
    }

    fn names<'a>(
        &'a self,
        standing: &'a [KeptCompanion],
        everywhere: &'a [LendsEverywhere],
    ) -> ConversationFuture<'a, Vec<String>> {
        assert!(!standing.is_empty() || !everywhere.is_empty());
        let names = self.0.lock().unwrap().clone();
        Box::pin(async move { Ok(names) })
    }
}

async fn lending(tools: &[&str]) -> (Beside, Arc<Names>) {
    lending_with(RequestedConversation::default(), tools).await
}

async fn lending_with(asked: RequestedConversation, tools: &[&str]) -> (Beside, Arc<Names>) {
    let tools = tools.iter().map(|&tool| tool.to_owned()).collect();
    let names = Arc::new(Names(Mutex::new(tools), Mutex::default()));
    let beside = Beside::a_chat_with_lent(asked, Some(names.clone())).await;
    (beside, names)
}

#[tokio::test]
async fn spec_lent_007_an_agent_is_told_once_and_again_when_it_changes() {
    let (beside, names) = lending(&["phones/tap"]).await;
    let (fixture, chat) = (&beside.fixture, &beside.chat);
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    let told = fixture.says(chat, "first").await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("phones/tap."), "{told:?}");
    assert!(told[0].contains("`/opt/nessa tool`"), "{told:?}");
    assert!(fixture.says(chat, "second").await.is_empty());
    names.0.lock().unwrap().push("phones/home".to_owned());
    let told = fixture.says(chat, "third").await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("phones/tap, phones/home."), "{told:?}");
}

#[tokio::test]
async fn spec_lent_007_an_agent_is_told_once_when_the_tools_are_gone() {
    let (beside, _names) = lending(&["phones/tap"]).await;
    let (fixture, chat) = (&beside.fixture, &beside.chat);
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    assert_eq!(fixture.says(chat, "first").await.len(), 1);
    fixture
        .service
        .remove_companion(chat.clone(), caller("person", "remove"), key("phone"), None)
        .await
        .unwrap();
    assert_eq!(
        fixture.says(chat, "second").await,
        [crate::domain::NOTHING_LENT]
    );
    assert!(fixture.says(chat, "third").await.is_empty());
}

#[tokio::test]
async fn spec_lent_007_a_chat_nothing_was_lent_to_is_told_nothing() {
    let (bare, _names) = lending(&["phones/tap"]).await;
    assert!(bare.fixture.says(&bare.chat, "first").await.is_empty());
    let (toolless, _names) = lending(&[]).await;
    toolless.sets(PHONES, "phone", "iPhone").await.unwrap();
    let told = toolless.fixture.says(&toolless.chat, "first").await;
    assert!(told.is_empty(), "{told:?}");
}

#[tokio::test]
async fn spec_lent_007_an_agent_that_runs_no_tools_is_told_nothing() {
    let asked = RequestedConversation {
        agent: Some(crate::application::RequestedAgent::Known(AgentId::CLAUDE)),
        model: Some(TOOLLESS_MODEL.to_owned()),
        ..RequestedConversation::default()
    };
    let (beside, _names) = lending_with(asked, &["phones/tap"]).await;
    beside.sets(PHONES, "phone", "iPhone").await.unwrap();
    let told = beside.fixture.says(&beside.chat, "first").await;
    assert!(told.is_empty(), "{told:?}");
}

fn lends_for(person: &str) -> LendsEverywhere {
    LendsEverywhere {
        app: ExtensionAppId::new("notes").unwrap(),
        principal: PrincipalId::new("app:person:notes").unwrap(),
        acts_for: PrincipalId::new(person).unwrap(),
        organization: OrganizationId::new("org").unwrap(),
    }
}

async fn lending_everywhere(shares: Option<Arc<Shares>>) -> (Beside, Arc<Names>) {
    let names = Arc::new(Names(
        Mutex::new(vec!["notes/find".to_owned()]),
        Mutex::new(vec![lends_for("person"), lends_for("another")]),
    ));
    let asked = RequestedConversation::default();
    let bare = Beside::a_chat_shared_as(asked, Some(names.clone()), shares).await;
    (bare, names)
}

#[tokio::test]
async fn spec_lent_013_a_chat_with_nothing_beside_it_is_lent_what_belongs_to_no_view() {
    let (bare, names) = lending_everywhere(Some(Shares::none())).await;
    let (service, chat) = (&bare.fixture.service, &bare.chat);
    let lending = service.lend_everywhere(chat).await.unwrap();
    assert_eq!(lending, [lends_for("person")]);
    let steady = |one| async move { service.lends_everywhere_steady(chat, &one).await };
    assert!(steady(lends_for("person")).await.unwrap().is_some());
    assert!(steady(lends_for("another")).await.unwrap().is_none());
    let told = bare.fixture.says(chat, "first").await;
    assert!(told[0].contains("notes/find."), "{told:?}");
    names.1.lock().unwrap().clear();
    assert!(steady(lends_for("person")).await.unwrap().is_none());
    let told = bare.fixture.says(chat, "second").await;
    assert_eq!(told, [crate::domain::NOTHING_LENT]);
}

#[tokio::test]
async fn spec_lent_013_a_chat_shared_with_anybody_is_lent_nothing_until_the_share_ends() {
    let shares = Shares::none();
    let (bare, _names) = lending_everywhere(Some(shares.clone())).await;
    let (service, chat) = (&bare.fixture.service, &bare.chat);
    let person = || OwnerRef::Person(PrincipalId::new("kai").unwrap());
    let group = || OwnerRef::Group(GroupId::new("team").unwrap());
    let lends = || async { !service.lend_everywhere(chat).await.unwrap().is_empty() };
    assert!(lends().await);
    for (role, subject) in [(ShareRole::Use, person()), (ShareRole::Read, group())] {
        shares.with(role, subject, None);
        assert!(!lends().await);
        let lent = lends_for("person");
        let steady = service.lends_everywhere_steady(chat, &lent).await;
        assert!(steady.unwrap().is_none());
    }
    shares.with(ShareRole::Use, person(), Some(0));
    assert!(lends().await);
    *shares.0.lock().unwrap() = None;
    assert!(service.lend_everywhere(chat).await.is_err());
}

#[tokio::test]
async fn spec_lent_013_a_chat_shared_with_a_device_is_lent_nothing() {
    let shares = Shares::none();
    let (bare, _names) = lending_everywhere(Some(shares.clone())).await;
    let (service, chat) = (&bare.fixture.service, &bare.chat);
    *shares.1.lock().unwrap() = Ok(Some("phone".to_owned()));
    assert!(service.lend_everywhere(chat).await.unwrap().is_empty());
    *shares.1.lock().unwrap() = Err(ConversationError::Unavailable);
    assert!(service.lend_everywhere(chat).await.is_err());
    *shares.1.lock().unwrap() = Ok(None);
    assert!(!service.lend_everywhere(chat).await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_lent_013_nothing_is_lent_where_nobody_knows_whether_a_chat_is_shared() {
    let (bare, _names) = lending_everywhere(None).await;
    let lent = bare.fixture.service.lend_everywhere(&bare.chat).await;
    assert!(lent.unwrap().is_empty());
}
