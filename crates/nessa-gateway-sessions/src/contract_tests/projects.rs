use async_trait::async_trait;
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_contract_sessions::shapes::ChannelIcon;
use nessa_conversation::application::{
    ChannelListing, ConversationCaller, PlacedChannel, SeedChunk, SeedState,
};
use nessa_conversation::domain::{
    Channel, ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelPlace, ChannelRequest,
    ChannelResources, ChannelTwin, PlaceBox, TwinOf,
};
use nessa_product_values::shapes::ChannelErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};

use crate::projects::{FitIcon, FolderCopies, KeptProjects, MadeProjects, NotDone};
use crate::stand_ins::{offered_agent, OFFERED_MODEL};

#[async_trait]
pub trait ProjectsHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn kept(&self) -> &dyn KeptProjects;

    fn made(&self) -> &dyn MadeProjects;

    fn copies(&self) -> &dyn FolderCopies;

    fn put_box(&self, id: &str);

    fn put_icon(&self, project: &Channel, picture: &[u8]);
}

const BOX: &str = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
const OTHER_BOX: &str = "1b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";

fn refused<T>(code: Code) -> Result<T, NotDone> {
    Err(NotDone {
        code,
        applied: Applied::No,
    })
}

pub fn a_project(name: &str) -> ChannelRequest {
    ChannelRequest {
        name: ChannelName::new(name).expect("a name"),
        folder: None,
        defaults: ChannelDefaults {
            agent: offered_agent(),
            model: ConversationModelId::new(OFFERED_MODEL).expect("a model"),
            mode: ConversationApprovalMode::Ask,
        },
        notes: ChannelNotes::new("Read the notes first").expect("notes"),
        resources: ChannelResources::new(Vec::new()).expect("resources"),
        coordinator_on: true,
        twin_of: None,
        made_for: None,
    }
}

fn twin(id: &str) -> ChannelTwin {
    let channel = ChannelId::from_random([7; 10]);
    ChannelTwin::new(PlaceBox::new(id).expect("a box"), channel).expect("a twin")
}

fn as_made(placed: PlacedChannel) -> (Channel, ChannelPlace) {
    match placed {
        PlacedChannel::Made(project, place) => (*project, place),
        PlacedChannel::Default(_) => panic!("a made project was expected"),
    }
}

struct By<'a> {
    harness: &'a dyn ProjectsHarness,
    who: ConversationCaller,
}

impl<'a> By<'a> {
    fn new(harness: &'a dyn ProjectsHarness, principal: &str) -> Self {
        let who = harness.person(principal, "request");
        Self { harness, who }
    }

    fn owner(&self) -> Owner {
        self.harness.kept().whose(&self.who).expect("an owner")
    }

    async fn make(&self, request: &str, asked: ChannelRequest) -> Result<Channel, NotDone> {
        let request = request.to_owned();
        let made = self.harness.made();
        made.make(self.who.clone(), self.owner(), request, asked)
            .await
    }

    async fn a_project(&self, request: &str) -> Channel {
        self.make(request, a_project("Notes")).await.expect("makes")
    }

    async fn list(&self) -> ChannelListing {
        self.harness.kept().list(&self.who).await.expect("lists")
    }
}

pub async fn projects_contract(harness: &dyn ProjectsHarness) {
    a_project_is_made_once(harness).await;
    an_apps_request_is_its_own(harness).await;
    a_project_that_cannot_be_is_refused(harness).await;
    settings_are_changed_by_its_owner(harness).await;
    the_default_project_has_its_own_coordinator(harness).await;
    a_home_is_moved_from_the_version_that_was_read(harness).await;
    a_folder_is_copied_into_a_twin(harness).await;
    an_icon_is_found_in_the_folder(harness).await;
}

async fn a_project_is_made_once(harness: &dyn ProjectsHarness) {
    let keeper = By::new(harness, "keeper");
    let owner = keeper.owner();
    assert_eq!(
        owner,
        Owner::person(
            owner.organization().clone(),
            PrincipalId::new("keeper").expect("a principal")
        )
    );
    let made = harness.made();
    assert_eq!(
        made.made_before(&keeper.who, &owner, "first").await,
        Ok(false)
    );
    let project = keeper.a_project("first").await;
    assert_eq!(project.id(), &made.id(&keeper.who, &owner, "first"));
    assert_eq!(project.name().as_str(), "Notes");
    assert!(project.folder().made);
    assert!(project.coordinator_on());
    assert_eq!(
        made.made_before(&keeper.who, &owner, "first").await,
        Ok(true)
    );
    assert_eq!(made.place_of(&project).await, Ok(ChannelPlace::here()));

    let again = keeper.make("first", a_project("Notes")).await;
    assert_eq!(again.as_ref(), Ok(&project));
    let other = keeper.make("first", a_project("Other")).await;
    assert_eq!(other, refused(Code::ChannelRequestConflict));

    let second = keeper.a_project("second").await;
    let listing = keeper.list().await;
    assert_eq!(listing.channels, [project.clone(), second]);
    let default = listing.default.expect("a default project");
    assert!(default.coordinator.is_some());
    assert_eq!(default.place, ChannelPlace::here());
    assert!(By::new(harness, "passer").list().await.channels.is_empty());
}

async fn an_apps_request_is_its_own(harness: &dyn ProjectsHarness) {
    let person = By::new(harness, "with-an-app");
    let owner = person.owner();
    let app = harness.person("app:with-an-app:notes", "request");
    assert_eq!(harness.kept().whose(&app), Ok(owner.clone()));
    let made = harness.made();
    let by_the_person = person.a_project("same").await;
    assert_eq!(made.made_before(&app, &owner, "same").await, Ok(false));
    let make = || {
        made.make(
            app.clone(),
            owner.clone(),
            "same".into(),
            a_project("Notes"),
        )
    };
    let by_the_app = make().await.expect("makes");
    assert_ne!(by_the_app.id(), by_the_person.id());
    assert_eq!(by_the_app.id(), &made.id(&app, &owner, "same"));
    assert_eq!(made.made_before(&app, &owner, "same").await, Ok(true));
    assert_eq!(make().await, Ok(by_the_app));
}

async fn a_project_that_cannot_be_is_refused(harness: &dyn ProjectsHarness) {
    assert!(harness.made().offers(offered_agent()));
    let maker = By::new(harness, "wrong");
    let mut unknown_agent = a_project("Notes");
    unknown_agent.defaults.agent = nessa_types::agents::AgentId::parse("nobody").expect("a name");
    assert!(!harness.made().offers(unknown_agent.defaults.agent));
    let made = maker.make("unknown", unknown_agent).await;
    assert_eq!(made, refused(Code::InvalidRequest));
    let someone = By::new(harness, "someone").owner();
    let request = "for-another".to_owned();
    let made = harness.made();
    let made = made.make(maker.who.clone(), someone, request, a_project("Notes"));
    assert_eq!(made.await, refused(Code::Forbidden));
    assert!(maker.list().await.channels.is_empty());
}

async fn settings_are_changed_by_its_owner(harness: &dyn ProjectsHarness) {
    let keeper = By::new(harness, "setter");
    let stranger = By::new(harness, "passer");
    let project = keeper.a_project("settings").await;
    let id = project.id();
    let kept = harness.kept();
    let model = |name: &str| ConversationModelId::new(name).expect("a model");

    let forbidden = Code::Forbidden;
    let off = kept.set_coordinator(&stranger.who, id, false).await;
    assert_eq!(off, refused(forbidden));
    let changed = kept.set_defaults(&stranger.who, id, offered_agent(), model(OFFERED_MODEL));
    assert_eq!(changed.await, refused(forbidden));
    let moved = kept.set_home(&stranger.who, id, 0, None).await;
    assert_eq!(moved, refused(forbidden));

    for on in [false, false, true] {
        let set = kept.set_coordinator(&keeper.who, id, on).await;
        let (set, place) = as_made(set.expect("sets"));
        assert_eq!((set.coordinator_on(), place), (on, ChannelPlace::here()));
    }
    let set = kept.set_defaults(&keeper.who, id, offered_agent(), model(OFFERED_MODEL));
    let (set, _) = as_made(set.await.expect("sets"));
    assert_eq!(set.defaults(), project.defaults());
    let unknown = nessa_types::agents::AgentId::parse("nobody").expect("a name");
    let set = kept.set_defaults(&keeper.who, id, unknown, model(OFFERED_MODEL));
    assert_eq!(set.await, refused(Code::InvalidRequest));
    let default = ChannelId::default_channel();
    let set = kept.set_defaults(&keeper.who, &default, offered_agent(), model(OFFERED_MODEL));
    assert_eq!(set.await, refused(forbidden));
}

async fn the_default_project_has_its_own_coordinator(harness: &dyn ProjectsHarness) {
    let keeper = By::new(harness, "switcher");
    let default = ChannelId::default_channel();
    for on in [false, true] {
        let set = harness.kept().set_coordinator(&keeper.who, &default, on);
        let PlacedChannel::Default(set) = set.await.expect("sets") else {
            panic!("the default project was expected");
        };
        assert!(set
            .coordinator
            .is_some_and(|kept| kept.coordinator_on() == on));
        let listed = keeper.list().await.default.and_then(|it| it.coordinator);
        assert!(listed.is_some_and(|kept| kept.coordinator_on() == on));
        let other = By::new(harness, "passer").list().await.default;
        let other = other.and_then(|it| it.coordinator);
        assert!(other.is_some_and(|kept| kept.coordinator_on()));
    }
}

async fn a_home_is_moved_from_the_version_that_was_read(harness: &dyn ProjectsHarness) {
    let keeper = By::new(harness, "mover");
    let made = keeper.a_project("home").await;
    harness.put_box(BOX);
    for project in [made.id().clone(), ChannelId::default_channel()] {
        let to = |version, home| {
            harness
                .kept()
                .set_home(&keeper.who, &project, version, home)
        };
        let place = |placed: PlacedChannel| match placed {
            PlacedChannel::Made(_, place) => place,
            PlacedChannel::Default(default) => default.place,
        };
        let nowhere = to(0, Some(twin(OTHER_BOX))).await;
        assert_eq!(nowhere, refused(Code::BoxNotFound));
        let moved = to(0, Some(twin(BOX))).await;
        let moved = place(moved.expect("moves"));
        assert_eq!((moved.version(), moved.home_twin()), (1, Some(&twin(BOX))));
        let stale = to(0, None).await;
        assert_eq!(stale, refused(Code::PlaceChanged));
        let back = place(to(1, None).await.expect("moves back"));
        assert_eq!((back.version(), back.home()), (2, None));
        assert_eq!(back.twins(), [twin(BOX)]);
        let listing = keeper.list().await;
        let listed = match project.is_default() {
            true => listing.default.map(|default| default.place),
            false => listing.places.get(&project).cloned(),
        };
        assert_eq!(listed, Some(back));
    }
}

async fn a_folder_is_copied_into_a_twin(harness: &dyn ProjectsHarness) {
    let keeper = By::new(harness, "copier");
    let stranger = By::new(harness, "passer");
    let copies = harness.copies();
    let source = keeper.a_project("source").await;
    harness.put_icon(&source, b"any file");
    let forbidden = Code::Forbidden;
    let theirs = copies.pack(&stranger.who, source.id()).await;
    assert_eq!(theirs, refused(forbidden));
    let pack = copies.pack(&keeper.who, source.id()).await.expect("packs");
    assert!(pack.size > 0);

    let read =
        |digest: &str, offset| copies.read(&keeper.who, source.id(), digest.to_owned(), offset);
    let bytes = read(&pack.digest, 0).await.expect("reads");
    assert_eq!(bytes.len() as u64, pack.size);
    let rest = read(&pack.digest, 1).await.expect("reads");
    assert_eq!(rest, bytes[1..]);
    let past = read(&pack.digest, pack.size + 1).await;
    assert_eq!(past, refused(Code::InvalidRequest));
    let gone = format!("sha256:{}", "0".repeat(64));
    assert_eq!(read(&gone, 0).await, refused(Code::ChannelCopyGone));
    let no_digest = Code::InvalidRequest;
    assert_eq!(read("sha256:0", 0).await, refused(no_digest));
    let theirs = copies.read(&stranger.who, source.id(), pack.digest.clone(), 0);
    assert_eq!(theirs.await, refused(forbidden));

    let twin_of = TwinOf::new("gw_mac", source.id().clone()).expect("a root");
    let twin = ChannelRequest {
        twin_of: Some(twin_of),
        ..a_project("Twin")
    };
    let twin = keeper.make("twin", twin).await.expect("makes");
    let half = bytes.len() / 2;
    let part = |offset: usize, data: &[u8]| SeedChunk {
        digest: pack.digest.clone(),
        size: pack.size,
        offset: offset as u64,
        data: data.to_vec(),
    };
    let who = &keeper.who;
    let into = |id: &ChannelId, part| {
        let id = id.clone();
        async move { copies.seed(who, &id, part).await }
    };
    let no_twin = into(source.id(), part(0, &bytes)).await;
    assert_eq!(no_twin, refused(Code::InvalidRequest));
    let no_digest = SeedChunk {
        digest: "sha256:0".to_owned(),
        ..part(0, &bytes)
    };
    let no_digest = into(twin.id(), no_digest).await;
    assert_eq!(no_digest, refused(Code::InvalidRequest));
    let theirs = copies.seed(&stranger.who, twin.id(), part(0, &bytes)).await;
    assert_eq!(theirs, refused(forbidden));
    let received = half as u64;
    let receiving = Ok(SeedState::Receiving { received });
    assert_eq!(into(twin.id(), part(0, &bytes[..half])).await, receiving);
    assert_eq!(into(twin.id(), part(0, &bytes[..half])).await, receiving);
    let seeded = Ok(SeedState::Seeded);
    assert_eq!(into(twin.id(), part(half, &bytes[half..])).await, seeded);
    assert_eq!(into(twin.id(), part(0, &bytes)).await, seeded);
}

const PICTURE: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";

fn told(bytes: Vec<u8>) -> Option<ChannelIcon> {
    Some(ChannelIcon {
        media_type: "told".to_owned(),
        data: String::from_utf8(bytes).ok()?,
    })
}

async fn an_icon_is_found_in_the_folder(harness: &dyn ProjectsHarness) {
    let keeper = By::new(harness, "painter");
    let stranger = By::new(harness, "passer");
    let project = keeper.a_project("icon").await;
    let icon = |by: &ConversationCaller, fit: FitIcon| {
        let (by, id) = (by.clone(), project.id().clone());
        async move {
            let icon = harness.kept().icon(&by, &id, fit).await;
            icon.map(|icon| icon.map(|icon| icon.data))
        }
    };
    assert_eq!(icon(&keeper.who, told).await, Ok(None));
    harness.put_icon(&project, PICTURE);
    let picture = String::from_utf8(PICTURE.to_vec()).ok();
    assert_eq!(icon(&keeper.who, told).await, Ok(picture));
    assert_eq!(icon(&keeper.who, |_| None).await, Ok(None));
    let theirs = icon(&stranger.who, told).await;
    assert_eq!(theirs, refused(Code::Forbidden));
}
