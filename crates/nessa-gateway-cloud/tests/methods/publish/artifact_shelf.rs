use super::*;
use nessa_agent_ports::agent_execution::sessions::ArtifactName;
use nessa_artifacts::{application::ArtifactStore, domain::FolderId};
use nessa_builders::{
    application::{Added, Caller as Builder, Filed, Filing, Made, Place, Shelf},
    domain::{digest_of, BuildersProblem, NewFile, PagesProblem},
};
use nessa_cloud_contract::{PageReach, PageRole};
use nessa_docs::{
    application::{AccessAsk, DocMerge, DocPorts, LiveDocs, Piece},
    domain::{Author, AuthorKind, Caller as Typist, DocId, PersonId},
    infrastructure::{ArtifactVersions, YrsMerge},
    stand_ins::{MemoryAccess, MemoryDocLog},
};
use nessa_docs_core::edits::Splice;
use nessa_timer::SystemWallClock;

use crate::nessa_cloud::builders::{ArtifactShelf, BuildersGate};
use crate::nessa_cloud::publish::PublishingAccounts;
use crate::nessa_cloud::seat::{knows_accounts, Seat};
use crate::{PageBuilding, SignedInBuilding};
use futures_util::FutureExt;
use nessa_builders::infrastructure::stand_in::{StandInService, StandInWire};
use nessa_chat_artifacts::{ChatArtifacts, LibraryChange};
use nessa_cloud_client::{stand_in::ACCOUNT_HEADER, CloudRequest, SignedCalls, Target};
use nessa_conversation::application::{
    ChannelsWiring, ConversationCaller, ConversationLimits, ConversationService, ConversationWiring,
};
use nessa_conversation::domain::{
    ChannelDefaults, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
};
use nessa_conversation_stores::conversation_test_support::fixture_with_wiring as chats;
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};

struct Here {
    publishing: Publishing,
    ledger: Arc<SqliteLedger>,
    pages: Arc<Pages>,
    shelf: Arc<ArtifactShelf>,
    conversations: Arc<ConversationService>,
    artifacts: Arc<ChatArtifacts>,
    store: ArtifactStore,
    docs: Arc<LiveDocs>,
    typists: MemoryAccess,
    page: String,
    _folder: tempfile::TempDir,
}

fn person(name: &str) -> Builder {
    Builder {
        organization_id: "organization".into(),
        principal_id: name.into(),
        credential_id: "desktop".into(),
    }
}

fn app(html: &str) -> NewFile {
    NewFile {
        name: "trip.html".into(),
        media_type: "text/html",
        digest: digest_of(html.as_bytes()),
        bytes: html.as_bytes().to_vec(),
    }
}

fn calling(who: &str, request: &str) -> ConversationCaller {
    let who = person(who);
    ConversationCaller {
        organization_id: OrganizationId::new(&who.organization_id).unwrap(),
        principal_id: nessa_auth_ports::domain::PrincipalId::new(&who.principal_id).unwrap(),
        surface_id: who.credential_id,
        action_id: request.into(),
        person: None,
    }
}

impl Here {
    async fn new() -> Self {
        let publishing = Publishing::new().await;
        let page = publishing.published().await["summary"]["pageId"]
            .as_str()
            .unwrap()
            .to_owned();
        publishing.cloud.invite_as(&page, PageRole::Build);
        let folder = tempfile::tempdir().unwrap();
        let private = folder.path().join("pages");
        nessa_local_storage::create_directory(&private).unwrap();
        let ledger = Arc::new(SqliteLedger::open(&private.join("pages.sqlite3")).unwrap());
        let pages = Arc::new(Pages::new(World {
            accounts: publishing.signed.clone(),
            artifacts: Arc::new(Held::default()),
            shared: Arc::new(AppsStay),
            ledger: ledger.clone(),
            audit: publishing.audit.clone(),
        }));
        let store = ArtifactStore::new(
            Arc::new(nessa_artifacts::infrastructure::MemoryRecords::default()),
            Arc::new(nessa_artifacts::infrastructure::MemoryBytes::default()),
        );
        let typists = MemoryAccess::default();
        let docs = Arc::new(LiveDocs::new(DocPorts {
            merge: Arc::new(YrsMerge),
            log: Arc::new(MemoryDocLog::default()),
            versions: Arc::new(ArtifactVersions::new(store.clone())),
            access: Arc::new(typists.clone()),
            clock: Arc::new(SystemWallClock),
            document_bytes: 1 << 20,
        }));
        let built_artifacts = Arc::new(std::sync::Mutex::new(None));
        let artifacts_sink = built_artifacts.clone();
        let docs_for_wiring = docs.clone();
        let store_for_wiring = store.clone();
        let (conversations, ..) = chats(
            ConversationLimits::default(),
            ConversationWiring {
                channels: Some(ChannelsWiring {
                    store: Arc::new(
                        LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap(),
                    ),
                    folders: Arc::new(LocalChannelFolders::new(&private, None).unwrap()),
                }),
                chat_parts: Some(nessa_conversation::application::ChatPartsWiring::new(
                    move |facts| {
                        let artifacts = Arc::new(nessa_chat_artifacts::ChatArtifacts::new(facts));
                        artifacts.bind_live_docs(docs_for_wiring);
                        artifacts.bind_artifacts(store_for_wiring, [0xaa; 16]);
                        *artifacts_sink.lock().unwrap() = Some(artifacts.clone());
                        artifacts
                    },
                )),
                ..ConversationWiring::default()
            },
        );
        let artifacts = built_artifacts.lock().unwrap().take().unwrap();
        let conversations = Arc::new(conversations);
        let shelf = Arc::new(ArtifactShelf::new(
            artifacts.clone(),
            pages.clone(),
            Arc::new(|| 7),
        ));
        Self {
            publishing,
            ledger,
            pages,
            shelf,
            conversations,
            artifacts,
            store,
            docs,
            typists,
            page,
            _folder: folder,
        }
    }

    async fn type_at_start(&self, artifact: &str, text: &str) {
        let (doc, person) = (DocId::new(artifact), PersonId::new("bo"));
        self.typists.allow(&doc, &person, Some(AccessAsk::Write));
        let typist = Typist {
            author: Author {
                kind: AuthorKind::Person,
                person,
                surface: "desktop".into(),
            },
            organization: nessa_auth_ports::domain::OrganizationId::new("organization").unwrap(),
            app: nessa_auth_ports::domain::AppNamespace::DEFAULT,
        };
        let joined = self.docs.join(&doc, typist, None).await.unwrap();
        let mut copy = YrsMerge.open(joined.live.writer).unwrap();
        copy.merge(&joined.change).unwrap();
        let typed = Splice {
            at: 0,
            delete: 0,
            insert: text.into(),
        };
        let change = copy.splice(&[typed]).unwrap().unwrap();
        let piece = Piece {
            at: 0,
            data: &change,
            more: false,
        };
        self.docs.change(&joined.live, piece).await.unwrap();
    }

    async fn take(&self, who: &str, request: &str, html: &str) -> Result<Made, BuildersProblem> {
        self.shelf
            .make_for(
                &person(who),
                request,
                &self.page,
                PageReach::Public,
                app(html),
            )
            .await
    }

    async fn made(&self, request: &str, html: &str) -> Filed {
        match self.take("ana", request, html).await.unwrap() {
            Made::Filed(filed) => filed,
            there => panic!("{there:?}"),
        }
    }

    async fn bytes(&self, filed: &Filed) -> Vec<u8> {
        let id = ArtifactId::read(&filed.artifact).unwrap();
        self.store.read(id, filed.version, 0, 100).await.unwrap().1
    }

    async fn linked(&self) -> Option<String> {
        self.shelf
            .artifact_of(&person("ana"), &self.page)
            .await
            .unwrap()
    }

    async fn change(&self, who: &str, request: &str, change: LibraryChange) -> String {
        let caller = calling(who, request);
        let done = self
            .artifacts
            .change_library(nessa_chat_ports::ChatCaller::from(&caller), change)
            .await;
        done.unwrap().item
    }

    async fn project(&self, who: &str, name: &str) -> String {
        let caller = calling(who, name);
        let asked = ChannelRequest {
            name: ChannelName::new(name).unwrap(),
            folder: None,
            defaults: ChannelDefaults {
                agent: nessa_types::agents::AgentId::CLAUDE,
                model: ConversationModelId::new("test").unwrap(),
                mode: ConversationApprovalMode::Auto,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
            coordinator_on: false,
            twin_of: None,
            made_for: None,
        };
        let owner = caller.owner();
        let made = self
            .conversations
            .create_channel(caller, owner, name.into(), asked)
            .await;
        made.unwrap().id().to_string()
    }

    async fn folder(&self, who: &str, name: &str) -> String {
        let change = LibraryChange::NewFolder {
            name: ArtifactName::new(name).unwrap(),
            place: nessa_artifacts::domain::Place::Top,
        };
        self.change(who, name, change).await
    }

    async fn everything(&self, who: &str) -> usize {
        let writer = person(who);
        let owner = nessa_auth_ports::domain::Owner::person(
            OrganizationId::new(&writer.organization_id).unwrap(),
            nessa_auth_ports::domain::PrincipalId::new(&writer.principal_id).unwrap(),
        );
        self.store.owned(owner, None, 100).await.unwrap().len()
    }
}

#[tokio::test]
async fn spec_pagebuild_022_the_first_version_is_the_persons_own_artifact() {
    let here = Here::new().await;
    assert_eq!(here.linked().await, None);
    let made = here.made("take-1", "<p>one</p>").await;
    assert_eq!(made.version, 1);
    assert_eq!(here.bytes(&made).await, b"<p>one</p>");
    assert_eq!(here.linked().await, Some(made.artifact.clone()));
    let kept = here
        .store
        .artifact(ArtifactId::read(&made.artifact).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.name.as_str(), "trip.html");
    assert_eq!(kept.made_in, None);
    assert_eq!(here.everything("ana").await, 1);
    let record = here.ledger.page("user_1", &here.page).await.unwrap();
    assert_eq!(record.unwrap().reach, PageReach::Public);

    let versions = here.shelf.versions(&person("ana"), &made.artifact).await;
    assert_eq!(versions.unwrap()[0].digest, digest_of(b"<p>one</p>"));
    let anothers = here.shelf.versions(&person("kai"), &made.artifact).await;
    assert_eq!(anothers.err(), Some(BuildersProblem::ArtifactNotFound));
}

#[tokio::test]
async fn spec_pagebuild_022_a_repeat_finds_what_it_made() {
    let here = Here::new().await;
    let made = here.made("take-1", "<p>one</p>").await;
    assert_eq!(here.made("take-1", "<p>later</p>").await, made);
    let filed = |request: &'static str| {
        let here = &here;
        async move {
            let filing = Filing::Page(&here.page);
            here.shelf
                .filed(&person("ana"), request, filing)
                .await
                .unwrap()
        }
    };
    assert_eq!(filed("take-1").await, Some(made.clone()));
    assert_eq!(filed("take-2").await, None);
    assert_eq!(
        here.take("ana", "take-2", "<p>two</p>").await.unwrap(),
        Made::AlreadyThere {
            artifact: made.artifact
        }
    );
    assert_eq!(here.everything("ana").await, 1);
}

#[tokio::test]
async fn spec_pagebuild_022_a_stop_before_the_page_is_linked() {
    let here = Here::new().await;
    *here.publishing.signed.0.lock().unwrap() = Err(AccountProblem::Unavailable);
    assert!(here.take("ana", "take-1", "<p>one</p>").await.is_err());
    assert_eq!(here.everything("ana").await, 0);
    *here.publishing.signed.0.lock().unwrap() = Ok(Session {
        account: Account {
            id: "user_1".into(),
            username: Some("saurav".into()),
            needs_username: false,
            badge: true,
        },
        pages: here.publishing.cloud.clone(),
        builders: Arc::new(JustMe::new("user_1")),
    });
    for _ in 0..4 {
        here.publishing
            .cloud
            .next(Operation::Live, Fault::NeverSent);
    }
    assert!(here.take("ana", "take-1", "<p>one</p>").await.is_err());
    assert_eq!(
        (here.everything("ana").await, here.linked().await),
        (1, None)
    );

    let there = here.take("ana", "take-2", "<p>two</p>").await.unwrap();
    let Made::AlreadyThere { artifact } = there else {
        panic!("{there:?}");
    };
    assert_eq!(here.linked().await, Some(artifact.clone()));
    let made = here.made("take-1", "<p>one</p>").await;
    assert_eq!((made.artifact, made.version), (artifact, 1));
    assert_eq!(here.everything("ana").await, 1);
}

#[tokio::test]
async fn spec_pagebuild_022_an_artifact_that_got_a_page_of_its_own_is_left_alone() {
    let here = Here::new().await;
    for _ in 0..4 {
        here.publishing
            .cloud
            .next(Operation::Live, Fault::NeverSent);
    }
    assert!(here.take("ana", "take-1", "<p>one</p>").await.is_err());
    let owner = nessa_auth_ports::domain::Owner::person(
        OrganizationId::new("organization").unwrap(),
        nessa_auth_ports::domain::PrincipalId::new("ana").unwrap(),
    );
    let first = here.store.owned(owner, None, 100).await.unwrap()[0].id;
    let page = nessa_publish::domain::PageRecord {
        page: format!("pg_{}", "9".repeat(32)),
        artifact: first.to_string(),
        owner: "ana".into(),
        kind: nessa_cloud_contract::PageKind::App,
        reach: PageReach::Public,
        name: None,
        was_public: true,
        moving: None,
        chosen_by: "publish-1".into(),
        role: PageRole::Owner,
    };
    here.ledger.save_page("user_1", &page).await.unwrap();

    let made = here.made("take-1", "<p>one</p>").await;
    assert_ne!(made.artifact, first.to_string());
    assert_eq!(here.linked().await, Some(made.artifact.clone()));
    assert_eq!(here.made("take-1", "<p>one</p>").await, made);
    assert_eq!(here.everything("ana").await, 2);
}

#[tokio::test]
async fn spec_pagebuild_022_who_may_not_edit_changes_nothing() {
    let here = Here::new().await;
    let made = here.made("take-1", "<p>one</p>").await;
    let seen = |who: &'static str, request: &'static str, access: PageReach| {
        let (shelf, page, artifact) =
            (here.shelf.clone(), here.page.clone(), made.artifact.clone());
        async move {
            shelf
                .seen(&person(who), request, &page, &artifact, access)
                .await
        }
    };
    let mode = || async {
        let record = here.ledger.page("user_1", &here.page).await.unwrap();
        record.unwrap().reach
    };
    seen("ana", "take-2", PageReach::Private).await.unwrap();
    assert_eq!(
        seen("kai", "take-3", PageReach::Public).await,
        Err(BuildersProblem::ArtifactNotFound)
    );
    assert_eq!(mode().await, PageReach::Private);
    seen("ana", "take-4", PageReach::Public).await.unwrap();
    assert_eq!(mode().await, PageReach::Public);
}

#[tokio::test]
async fn spec_pagebuild_022_two_people_at_once_leave_one_artifact() {
    let here = Here::new().await;
    let (ana, kai) = tokio::join!(
        here.take("ana", "take-a", "<p>one</p>"),
        here.take("kai", "take-k", "<p>one</p>"),
    );
    let linked = here.linked().await.unwrap();
    let mut mine = 0;
    for made in [ana.unwrap(), kai.unwrap()] {
        match made {
            Made::Filed(filed) => {
                mine += 1;
                assert_eq!(filed.artifact, linked);
            }
            Made::AlreadyThere { artifact } => assert_eq!(artifact, linked),
        }
    }
    assert_eq!(mine, 1);
    assert_eq!(
        here.everything("ana").await + here.everything("kai").await,
        1
    );
}

#[tokio::test]
async fn spec_pagebuild_022_a_deleted_artifact_is_made_again() {
    let here = Here::new().await;
    let made = here.made("take-1", "<p>one</p>").await;
    let by = nessa_agent_ports::agent_execution::permissions::ActionContext::new(
        "ana", "desktop", "delete",
    )
    .unwrap();
    let id = ArtifactId::read(&made.artifact).unwrap();
    here.store.delete(id, by, 8).await.unwrap();
    assert_eq!(here.linked().await, None);
    let again = here.made("take-2", "<p>one</p>").await;
    assert_ne!(again.artifact, made.artifact);
    assert_eq!(here.linked().await, Some(again.artifact));
}

#[tokio::test]
async fn spec_pagebuild_022_the_next_version_goes_over_the_newest() {
    let here = Here::new().await;
    let made = here.made("take-1", "<p>one</p>").await;
    let add = |who: &'static str, request: &'static str, over: u32, html: &'static str| {
        let shelf = here.shelf.clone();
        let artifact = made.artifact.clone();
        async move {
            shelf
                .add(&person(who), request, &artifact, over, app(html))
                .await
        }
    };
    let two = Filed {
        artifact: made.artifact.clone(),
        version: 2,
    };
    let added = add("ana", "take-2", 1, "<p>two</p>").await;
    assert_eq!(added, Ok(Added::Filed(two.clone())));
    assert_eq!(here.bytes(&two).await, b"<p>two</p>");
    let again = add("ana", "take-2", 1, "<p>two</p>").await;
    assert_eq!(again, Ok(Added::Filed(two.clone())));
    let filing = Filing::Page(&here.page);
    let found = here.shelf.filed(&person("ana"), "take-2", filing).await;
    assert_eq!(found.unwrap(), Some(two));
    let late = add("ana", "take-3", 1, "<p>three</p>").await;
    assert_eq!(late, Ok(Added::Stale { newest: 2 }));
    let stranger = add("kai", "take-4", 2, "<p>three</p>").await;
    assert_eq!(stranger, Err(BuildersProblem::ArtifactNotFound));
    let versions = here.shelf.versions(&person("ana"), &made.artifact).await;
    let numbers: Vec<u32> = versions
        .unwrap()
        .iter()
        .map(|version| version.number)
        .collect();
    assert_eq!(numbers, [2, 1]);
}

fn note(text: &str) -> NewFile {
    NewFile {
        name: "trip.md".into(),
        media_type: "text/markdown",
        digest: digest_of(text.as_bytes()),
        bytes: text.as_bytes().to_vec(),
    }
}

#[tokio::test]
async fn spec_pagebuild_022_a_document_is_added_to_under_the_people_typing() {
    let here = Here::new().await;
    let shelf = here.shelf.clone();
    let taken = shelf
        .make_for(
            &person("ana"),
            "take-1",
            &here.page,
            PageReach::Public,
            note("one\n"),
        )
        .await;
    let Ok(Made::Filed(made)) = taken else {
        panic!("{taken:?}");
    };
    let (docs, doc) = (&here.docs, DocId::new(made.artifact.clone()));
    let add = |request: &'static str, over: u32, text: &'static str| {
        let (shelf, artifact) = (shelf.clone(), made.artifact.clone());
        async move {
            shelf
                .add(&person("ana"), request, &artifact, over, note(text))
                .await
        }
    };
    let at = |version| Filed {
        artifact: made.artifact.clone(),
        version,
    };
    assert_eq!(docs.text(&doc).await.unwrap(), "one\n");
    let two = add("take-2", 1, "two\n").await;
    assert_eq!(two, Ok(Added::Filed(at(2))));
    assert_eq!(docs.text(&doc).await.unwrap(), "two\n");
    assert_eq!(here.bytes(&at(2)).await, b"two\n");
    assert_eq!(add("take-2", 1, "two\n").await, two);
    let filing = Filing::Page(&here.page);
    let found = shelf.filed(&person("ana"), "take-2", filing).await;
    assert_eq!(found, Ok(Some(at(2))));

    here.type_at_start(&made.artifact, "typed ").await;
    let late = add("take-3", 2, "three\n").await;
    assert_eq!(late, Ok(Added::Stale { newest: 3 }));
    assert_eq!(here.bytes(&at(3)).await, b"typed two\n");
    assert_eq!(docs.text(&doc).await.unwrap(), "typed two\n");
    let four = add("take-4", 3, "three\n").await;
    assert_eq!(four, Ok(Added::Filed(at(4))));
    assert_eq!(docs.text(&doc).await.unwrap(), "three\n");
}

#[tokio::test]
async fn spec_pagebuild_022_a_copy_is_made_once_and_has_no_page() {
    let here = Here::new().await;
    let ana = person("ana");
    let place = Place::default();
    let found = here.shelf.filed(&ana, "copy-1", Filing::New).await;
    assert_eq!(found.unwrap(), None);
    let copy = here.shelf.make(&ana, "copy-1", &place, app("<p>one</p>"));
    let copy = copy.await.unwrap();
    let again = here.shelf.make(&ana, "copy-1", &place, app("<p>two</p>"));
    assert_eq!(again.await.unwrap(), copy);
    let found = here.shelf.filed(&ana, "copy-1", Filing::New).await;
    assert_eq!(found.unwrap(), Some(copy.clone()));
    let anothers = here
        .shelf
        .filed(&person("kai"), "copy-1", Filing::New)
        .await;
    assert_eq!(anothers.unwrap(), None);
    assert_eq!(here.bytes(&copy).await, b"<p>one</p>");
    assert_eq!(
        (here.everything("ana").await, here.linked().await),
        (1, None)
    );
}

#[tokio::test]
async fn spec_pagebuild_012_a_copy_is_made_in_the_folder_that_was_chosen_or_not_at_all() {
    let here = Here::new().await;
    let ana = person("ana");
    let mine = here.folder("ana", "Trips").await;
    let theirs = here.folder("kai", "Private").await;
    let gone = here.folder("ana", "Old").await;
    let id = FolderId::parse(&gone).unwrap();
    here.change("ana", "drop", LibraryChange::DeleteFolder { id })
        .await;
    let in_folder = |id: &str| Place {
        folder: Some(id.into()),
        project: None,
    };
    let in_project = |id: &str| Place {
        folder: None,
        project: Some(id.into()),
    };
    let refused = [
        (in_folder(&theirs), false),
        (in_folder(&gone), false),
        (in_folder("not an id"), false),
        (in_project("ch_aaaaaaaaaa"), true),
        (in_project(&here.project("kai", "Kais").await), true),
        (in_project("not an id"), true),
    ];
    for (at, (place, project)) in refused.iter().enumerate() {
        let request = format!("copy-{at}");
        let answer = here.shelf.make(&ana, &request, place, app("<p>one</p>"));
        let project = *project;
        assert_eq!(
            answer.await.err(),
            Some(BuildersProblem::PlaceNotFound { project })
        );
        let found = here.shelf.filed(&ana, &request, Filing::New).await;
        assert_eq!(found.unwrap(), None);
    }
    assert_eq!(here.everything("ana").await, 0);
    let place = in_folder(&mine);
    let copy = here.shelf.make(&ana, "copy", &place, app("<p>one</p>"));
    let copy = copy.await.unwrap();
    let id = FolderId::parse(&mine).unwrap();
    let held = ArtifactId::read(&copy.artifact).unwrap();
    let held = here.store.artifact(held).await.unwrap().unwrap();
    assert_eq!(held.place, nessa_artifacts::domain::Place::Folder(id));
    assert_eq!(here.bytes(&copy).await, b"<p>one</p>");
    let again = here.shelf.make(&ana, "copy", &place, app("<p>one</p>"));
    assert_eq!(again.await.unwrap(), copy);
    here.change("ana", "drop too", LibraryChange::DeleteFolder { id })
        .await;
    let found = here.shelf.filed(&ana, "copy", Filing::New).await;
    assert_eq!(found.unwrap(), Some(copy));
    let project = here.project("ana", "Trips").await;
    let place = in_project(&project);
    let copy = here
        .shelf
        .make(&ana, "in a project", &place, app("<p>two</p>"));
    let held = ArtifactId::read(&copy.await.unwrap().artifact).unwrap();
    let held = here.store.artifact(held).await.unwrap().unwrap();
    assert_eq!(held.place.project().unwrap().as_str(), project);
    let empty = here
        .shelf
        .make(&ana, "empty", &Place::default(), app(""))
        .await;
    assert_eq!(empty.err(), Some(BuildersProblem::NotOneFile));
    assert_eq!(here.everything("ana").await, 2);
}

#[tokio::test]
async fn spec_pagebuild_022_a_gateway_without_a_store_says_so() {
    let here = Here::new().await;
    let (conversations, ..) = chats(
        ConversationLimits::default(),
        nessa_conversation::application::ConversationWiring::default(),
    );
    let shelf = ArtifactShelf::new(
        Arc::new(ChatArtifacts::new(conversations.facts())),
        here.publishing.pages.clone(),
        Arc::new(|| 7),
    );
    let made = shelf
        .make(
            &person("ana"),
            "copy-1",
            &Place::default(),
            app("<p>one</p>"),
        )
        .await;
    assert_eq!(made.err(), Some(BuildersProblem::StorageUnavailable));
}

#[tokio::test]
async fn spec_pagebuild_023_a_colleagues_page_is_not_opened_to_others() {
    let here = Here::new().await;
    let may = |who: &'static str| {
        let (shelf, page) = (here.shelf.clone(), here.page.clone());
        async move { shelf.may_open_up(&person(who), &page).await }
    };
    assert_eq!(may("kai").await, Ok(()));
    let made = here.made("take-1", "<p>one</p>").await;
    let refused = Err(BuildersProblem::ArtifactNotFound);
    assert_eq!(
        (may("ana").await, may("kai").await),
        (Ok(()), refused.clone())
    );
    let by = nessa_agent_ports::agent_execution::permissions::ActionContext::new(
        "ana", "desktop", "delete",
    )
    .unwrap();
    let id = ArtifactId::read(&made.artifact).unwrap();
    here.store.delete(id, by, 8).await.unwrap();
    assert_eq!(
        (may("ana").await, may("kai").await),
        (refused.clone(), refused)
    );
    assert_eq!(
        here.take("kai", "take-2", "<p>two</p>").await.err(),
        Some(BuildersProblem::ArtifactNotFound)
    );
    assert_eq!(here.everything("kai").await, 0);
    here.made("take-2", "<p>two</p>").await;
    assert_eq!(may("ana").await, Ok(()));
}

#[tokio::test]
async fn spec_pagebuild_024_a_page_is_filed_for_the_person_who_asked() {
    let here = Here::new().await;
    let request = here
        .pages
        .signed_in_as(here.publishing.signed.session().await);
    let shelf = ArtifactShelf::new(here.artifacts.clone(), Arc::new(request), Arc::new(|| 7));
    *here.publishing.signed.0.lock().unwrap() = Ok(Session {
        account: Account {
            id: "user_2".into(),
            username: None,
            needs_username: false,
            badge: true,
        },
        pages: here.publishing.cloud.clone(),
        builders: Arc::new(JustMe::new("user_2")),
    });
    let made = shelf
        .make_for(
            &person("ana"),
            "take-1",
            &here.page,
            PageReach::Public,
            app("<p>one</p>"),
        )
        .await;
    let Ok(Made::Filed(made)) = made else {
        panic!("{made:?}");
    };
    let record = |account: &'static str| here.ledger.page(account, &here.page);
    assert_eq!(
        record("user_1").await.unwrap().unwrap().artifact,
        made.artifact
    );
    assert_eq!(record("user_2").await.unwrap(), None);
    assert_eq!(here.linked().await, None);
}

type OnAnswer = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
struct Served {
    service: Arc<StandInService>,
    on_answer: Arc<std::sync::Mutex<Option<OnAnswer>>>,
}

async fn cloud_answers(
    axum::extract::State(served): axum::extract::State<Served>,
    asked: axum::extract::Request,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let is_change = asked.method() == "POST";
    let path = asked.uri().path().to_owned();
    let after = asked.uri().query();
    let after = after.and_then(|query| query.strip_prefix("after="));
    let query: Vec<_> = after.map(|after| ("after", after)).into_iter().collect();
    let parts: Vec<_> = path.strip_prefix("/_api/v1/").unwrap().split('/').collect();
    let target = Target::with_query(&parts, &query).unwrap();
    let who = asked.headers()[ACCOUNT_HEADER].to_str().unwrap().to_owned();
    let body = axum::body::to_bytes(asked.into_body(), 1 << 20)
        .await
        .unwrap();
    let request = if is_change {
        let body: Value = serde_json::from_slice(&body).unwrap();
        CloudRequest::post(target, &body).unwrap()
    } else {
        CloudRequest::get(target)
    };
    let wire = StandInWire::new(served.service.as_account(&who));
    let answer = wire.send(&request).await;
    if path.contains("/files/") || path.ends_with("/remove") {
        if let Some(on_answer) = served.on_answer.lock().unwrap().take() {
            on_answer();
        }
    }
    match answer {
        Ok(body) => body.into_response(),
        Err(_) => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

struct Together {
    here: Here,
    building: SignedInBuilding,
    served: Served,
    page: String,
    seat: Arc<Seat>,
    _gateway: super::super::page_builders::Gateway,
}

impl Together {
    async fn new(who: &str) -> Self {
        let here = Here::new().await;
        let service = StandInService::new();
        let kind = nessa_cloud_contract::PageKind::App;
        let page = service.add_page("trip-dana", kind, ("user_dana", "Dana"));
        service.join(&page, "user_maya", "Maya", PageRole::Build);
        let bytes = b"<p>dana</p>".to_vec();
        let content = StandInService::plain_content(kind, &bytes);
        let release = service
            .start_release(&page, "user_dana", "one", content, vec![bytes])
            .unwrap();
        service.switch(&page, "user_dana", 1, &release).unwrap();
        let served = Served {
            service: service.clone(),
            on_answer: Arc::default(),
        };
        let pages = axum::Router::new().fallback(cloud_answers);
        let seat = Seat::at(knows_accounts().merge(pages.with_state(served.clone())));
        seat.signs_in(who).await;
        let accounts = seat.accounts();
        let gateway = super::super::page_builders::Gateway::of(&service, "user_1").await;
        let building = SignedInBuilding {
            accounts: Arc::new(PublishingAccounts::new(
                accounts,
                Arc::new(BuildersGate::default()),
            )),
            pages: here.pages.clone(),
            builders: gateway.builders.clone(),
            conversations: here.artifacts.clone(),
            now: Arc::new(|| 7),
        };
        Self {
            here,
            building,
            served,
            page,
            seat: Arc::new(seat),
            _gateway: gateway,
        }
    }

    async fn filed_for(&self, account: &str) -> Option<String> {
        let record = self.here.ledger.page(account, &self.page).await.unwrap();
        record.map(|record| record.artifact)
    }

    fn ravi_signs_in_at_the_answer(&self) -> tokio::sync::watch::Receiver<bool> {
        let (switched, has_switched) = tokio::sync::watch::channel(false);
        let (switched, seat) = (Arc::new(switched), self.seat.clone());
        let switches: OnAnswer = Arc::new(move || {
            let (switched, next) = (switched.clone(), seat.clone());
            let mut switching = Box::pin(async move {
                next.signed_in.ends().await;
                next.signs_in("user_ravi").await;
                switched.send_replace(true);
            });
            assert!(switching.as_mut().now_or_never().is_none());
            assert!(seat.signed_in.is_ending());
            tokio::spawn(switching);
        });
        *self.served.on_answer.lock().unwrap() = Some(switches);
        has_switched
    }
}

#[tokio::test]
async fn spec_pagebuild_024_every_part_uses_the_sign_in_that_was_opened() {
    let together = Together::new("user_maya").await;
    let (ana, page) = (person("ana"), &together.page);

    let request = together.building.for_one_sign_in().await;
    let taken = request
        .builders
        .take_in(&ana, "take-1", page, PageReach::Public, None)
        .await
        .unwrap();
    let artifact = taken.filed.artifact;
    assert_eq!(
        together.filed_for("user_maya").await,
        Some(artifact.clone())
    );
    assert_eq!(together.filed_for("user_1").await, None);
    let seen = request.views.view(&ana, page).await.unwrap();
    assert_eq!(seen.summary.artifact_id, Some(artifact.clone()));

    together
        .here
        .shelf
        .add(&ana, "edit-1", &artifact, 1, app("<p>maya</p>"))
        .await
        .unwrap();
    let draft = nessa_builders::application::DraftAsk {
        page: page.clone(),
        artifact,
        version: 2,
        replaces: None,
    };
    let no_file_to_publish = request
        .builders
        .publish_draft(&ana, "draft-1", &draft)
        .await;
    assert_eq!(
        no_file_to_publish.err(),
        Some(BuildersProblem::ArtifactNotFound),
        "the page is found for the sign-in that was opened"
    );
}

#[tokio::test]
async fn spec_pagebuild_024_someone_else_signs_in_during_the_download() {
    let together = Together::new("user_maya").await;
    let has_switched = together.ravi_signs_in_at_the_answer();
    let (ana, page) = (person("ana"), &together.page);
    let request = together.building.for_one_sign_in().await;
    let taken = request
        .builders
        .take_in(&ana, "take-1", page, PageReach::Public, None)
        .await;
    let lost = Some(PagesProblem::Unavailable.into());
    assert_eq!(taken.err(), lost);
    has_switched.clone().wait_for(|done| *done).await.unwrap();
    let again = request
        .builders
        .take_in(&ana, "take-1", page, PageReach::Public, None)
        .await;
    assert_eq!(again.err(), Some(PagesProblem::NotConnected.into()));
    assert_eq!(together.filed_for("user_ravi").await, None);
    assert_eq!(together.filed_for("user_maya").await, None);
    let sent = together.seat.service.sent();
    let of_pages = |asked: &&nessa_cloud_client::stand_in::Asked| asked.target.contains("/pages/");
    assert!(sent
        .iter()
        .filter(of_pages)
        .all(|asked| asked.account == "user_maya"));
}

#[tokio::test]
async fn spec_pagebuild_024_someone_else_signs_in_during_a_removal() {
    let together = Together::new("user_dana").await;
    let has_switched = together.ravi_signs_in_at_the_answer();
    let (ana, page) = (person("ana"), &together.page);
    let service = &together.served.service;
    let kai = service.join(page, "user_kai", "Kai", PageRole::Build);
    let request = together.building.for_one_sign_in().await;
    let removed = request
        .builders
        .remove_person(&ana, "remove-1", page, &kai, 1);
    removed.await.unwrap();
    has_switched.clone().wait_for(|done| *done).await.unwrap();
}

#[tokio::test]
async fn make_for_cleans_up_unlinked_artifact_when_link_fails() {
    let here = Here::new().await;
    here.publishing.cloud.next(
        Operation::Live,
        Fault::Refused(nessa_cloud_contract::Refusal::NotFound {
            message: "gone".into(),
        }),
    );
    let failed = here.take("ana", "take-fail", "<p>orphan</p>").await;
    assert_eq!(failed.err(), Some(BuildersProblem::PageNotFound));
    assert_eq!(here.everything("ana").await, 0);
}
