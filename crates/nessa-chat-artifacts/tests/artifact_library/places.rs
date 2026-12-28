use super::*;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_artifacts::{
    application::{Arranged, Artifact, WriteRequest},
    domain::{FolderId, Place, ProjectId},
};
use nessa_auth_ports::domain::OwnerRef;
use nessa_chat_artifacts::{AppArtifactSave, LibraryChange, NewArtifact};
use nessa_conversation::application::AccessDenial;
use nessa_conversation::domain::{
    Channel, ChannelDefaults, ChannelName, ChannelNotes, ChannelRequest, ChannelResources,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};

const APP: &str = "app:person:notes";

type Answer = Result<Arranged, ChatPortError>;

fn org() -> OrganizationId {
    OrganizationId::new("org").unwrap()
}

fn teams() -> Owner {
    Owner::new(org(), OwnerRef::Group(team()))
}

fn persons(who: &str) -> Owner {
    Owner::person(org(), PrincipalId::new(who).unwrap())
}

fn called(name: &str) -> ArtifactName {
    ArtifactName::new(name).unwrap()
}

fn top_of(project: &Channel) -> Place {
    Place::Project(ProjectId::new(project.id().as_str()).unwrap())
}

impl Library {
    async fn project(&self, owner: Owner, name: &str, made_for: Option<&str>) -> Channel {
        self.service
            .create_channel(
                person(OWNER, name),
                owner,
                name.to_owned(),
                ChannelRequest {
                    name: ChannelName::new(name).unwrap(),
                    folder: None,
                    defaults: ChannelDefaults {
                        agent: AgentId::CLAUDE,
                        model: ConversationModelId::new("claude-default").unwrap(),
                        mode: ConversationApprovalMode::Ask,
                    },
                    notes: ChannelNotes::new("").unwrap(),
                    resources: ChannelResources::new(Vec::new()).unwrap(),
                    coordinator_on: false,
                    twin_of: None,
                    made_for: made_for.map(|app| PrincipalId::new(app).unwrap()),
                },
            )
            .await
            .unwrap()
    }

    async fn change(&self, who: &str, request: &str, change: LibraryChange) -> Answer {
        self.artifacts
            .change_library(chat_person(who, request), change)
            .await
    }

    async fn folder(&self, who: &str, name: &str, place: Place) -> FolderId {
        let change = LibraryChange::NewFolder {
            name: called(name),
            place,
        };
        let made = self.change(who, &format!("make {name}"), change).await;
        FolderId::parse(&made.unwrap().item).unwrap()
    }

    async fn make(&self, who: &str, name: &str, place: Place) -> Result<Artifact, ChatPortError> {
        self.artifacts
            .create_artifact(
                chat_person(who, &format!("make {name}")),
                called(name),
                place,
            )
            .await
    }

    async fn folder_names(&self, who: &str, channel: Option<&ChannelId>) -> Vec<String> {
        let page = self
            .artifacts
            .library_folders(
                &chat_person(who, "folders"),
                channel.map(ChannelId::as_str),
                0,
                50,
            )
            .await
            .unwrap();
        assert_eq!(page.next, None);
        page.folders
            .into_iter()
            .map(|folder| folder.name.as_str().to_owned())
            .collect()
    }

    async fn place_of(&self, id: ArtifactId) -> Place {
        self.store.artifact(id).await.unwrap().unwrap().place
    }
}

fn in_channel(channel: &Channel) -> LibraryAsk {
    LibraryAsk {
        channel: Some(channel.id().as_str().to_owned()),
        ..ask(10)
    }
}

fn in_folder(folder: FolderId) -> LibraryAsk {
    LibraryAsk {
        folder: Some(folder),
        ..ask(10)
    }
}

#[tokio::test]
async fn spec_folder_009_a_new_artifact_needs_no_chat_and_is_made_once() {
    let library = library(true);
    let drafts = library.folder(OWNER, "Drafts", Place::Top).await;
    let made = library
        .make(OWNER, "Trip.md", Place::Folder(drafts))
        .await
        .unwrap();
    assert_eq!(made.owner.owner, persons(OWNER));
    assert_eq!(made.made_in, None);
    let (_, _, bytes) = library
        .artifacts
        .readable_artifact_version(&chat_person(OWNER, "read"), made.id, 1)
        .await
        .unwrap();
    assert_eq!(bytes, b"\n");
    assert_eq!(library.names(OWNER, in_folder(drafts)).await, ["Trip.md"]);

    library
        .change(OWNER, "delete", LibraryChange::DeleteFolder { id: drafts })
        .await
        .unwrap();
    let again = library.make(OWNER, "Trip.md", Place::Folder(drafts)).await;
    assert_eq!(again.unwrap().id, made.id);
    let other = library
        .artifacts
        .create_artifact(
            chat_person(OWNER, "make Trip.md"),
            called("Other.md"),
            Place::Top,
        )
        .await;
    assert!(matches!(other, Err(ChatPortError::IdempotencyConflict)));
    assert!(matches!(
        library.make(OWNER, "Late.md", Place::Folder(drafts)).await,
        Err(ChatPortError::LibraryFolderNotFound)
    ));
    assert!(matches!(
        library.make(OWNER, "Trip.html", Place::Top).await,
        Err(ChatPortError::InvalidInput)
    ));
    assert_eq!(library.names(OWNER, ask(10)).await, ["Trip.md"]);
}

#[tokio::test]
async fn spec_folder_009_what_is_made_in_a_teams_project_is_the_teams() {
    let library = library(true);
    let project = library.project(teams(), "trips", None).await;
    let made = library
        .make(MATE, "Trip.md", top_of(&project))
        .await
        .unwrap();
    assert_eq!(made.owner.owner, teams());
    let maps = library.folder(MATE, "Maps", top_of(&project)).await;
    library
        .change(
            OWNER,
            "file it",
            LibraryChange::MoveArtifact {
                id: made.id,
                place: Place::Folder(maps),
            },
        )
        .await
        .unwrap();
    let page = library.page(OWNER, in_channel(&project)).await.unwrap();
    let row = &page.rows[0];
    assert_eq!(row.reach, LibraryReach::Group);
    assert_eq!(row.place, Some(Place::Folder(maps)));
    assert_eq!(row.channel.as_deref(), Some(project.id().as_str()));
    let channel = || Some(project.id());
    assert_eq!(library.folder_names(OWNER, channel()).await, ["Maps"]);
    assert!(library.folder_names(READER, channel()).await.is_empty());
    assert!(matches!(
        library.make(READER, "Trip.md", top_of(&project)).await,
        Err(ChatPortError::ProjectNotFound)
    ));
    let again = library.make(MATE, "Trip.md", top_of(&project)).await;
    assert_eq!(again.unwrap().id, made.id);
    library.shared.mate_left.store(true, Ordering::SeqCst);
    assert!(matches!(
        library.make(MATE, "Trip.md", top_of(&project)).await,
        Err(ChatPortError::ArtifactNotFound)
    ));
}

#[tokio::test]
async fn spec_folder_006_a_stranger_reaches_no_folder_and_nothing_mixes_owners() {
    let library = library(true);
    let mine = library.folder(OWNER, "Mine", Place::Top).await;
    let plan = library.make(OWNER, "Plan.md", Place::Top).await.unwrap().id;
    let theirs = library.make(READER, "Theirs.md", Place::Top).await;
    let theirs = theirs.unwrap().id;
    for (request, change) in [
        (
            "rename",
            LibraryChange::RenameFolder {
                id: mine,
                expected: called("Mine"),
                name: called("Taken"),
            },
        ),
        (
            "move",
            LibraryChange::MoveFolder {
                id: mine,
                place: Place::Top,
            },
        ),
        ("delete", LibraryChange::DeleteFolder { id: mine }),
        (
            "inside",
            LibraryChange::NewFolder {
                name: called("Inside"),
                place: Place::Folder(mine),
            },
        ),
        (
            "into",
            LibraryChange::MoveArtifact {
                id: theirs,
                place: Place::Folder(mine),
            },
        ),
    ] {
        assert_eq!(
            library.change(READER, request, change).await,
            Err(ChatPortError::LibraryFolderNotFound),
            "{request}"
        );
    }
    for (request, change) in [
        (
            "rename plan",
            LibraryChange::RenameArtifact {
                id: plan,
                expected: called("Plan.md"),
                name: called("Taken.md"),
            },
        ),
        (
            "move plan",
            LibraryChange::MoveArtifact {
                id: plan,
                place: Place::Top,
            },
        ),
    ] {
        assert!(matches!(
            library.change(READER, request, change).await,
            Err(ChatPortError::ArtifactNotFound)
        ));
    }
    assert!(library.folder_names(READER, None).await.is_empty());
    assert_eq!(library.folder_names(OWNER, None).await, ["Mine"]);

    let project = library.project(teams(), "trips", None).await;
    let ours = library.folder(OWNER, "Ours", top_of(&project)).await;
    let into_ours = LibraryChange::MoveArtifact {
        id: plan,
        place: Place::Folder(ours),
    };
    assert_eq!(
        library.change(OWNER, "mix", into_ours).await,
        Err(ChatPortError::LibraryOtherOwner)
    );
}

#[tokio::test]
async fn spec_folder_005_a_new_name_keeps_the_type_and_what_was_read() {
    let library = library(true);
    let plan = library.make(OWNER, "Plan.md", Place::Top).await.unwrap();
    let rename = |name: &str, seen: &str| LibraryChange::RenameArtifact {
        id: plan.id,
        expected: called(seen),
        name: called(name),
    };
    assert_eq!(
        library
            .change(OWNER, "type", rename("Plan.html", "Plan.md"))
            .await,
        Err(ChatPortError::LibraryKindChanged)
    );
    let renamed = library.change(OWNER, "name", rename("Trip.markdown", "Plan.md"));
    let renamed = renamed.await.unwrap();
    assert_eq!(
        (renamed.name.as_str(), renamed.change),
        ("Trip.markdown", 2)
    );
    assert!(matches!(
        library
            .change(OWNER, "late", rename("Late.md", "Plan.md"))
            .await,
        Err(ChatPortError::StaleVersion)
    ));
    let again = library.change(OWNER, "name", rename("Trip.markdown", "Plan.md"));
    assert_eq!(again.await.unwrap().change, 2);
}

#[tokio::test]
async fn spec_folder_004_a_deletion_asked_again_gets_its_first_answer() {
    let library = library(true);
    let trips = library.folder(OWNER, "Trips", Place::Top).await;
    let delete = || library.change(OWNER, "delete", LibraryChange::DeleteFolder { id: trips });
    let first = delete().await.unwrap();
    assert!(first.applied);
    assert_eq!(delete().await.unwrap(), first);
    assert_eq!(
        library
            .change(OWNER, "other", LibraryChange::DeleteFolder { id: trips })
            .await,
        Err(ChatPortError::LibraryFolderNotFound)
    );
}

#[tokio::test]
async fn spec_folder_004_a_deletion_asked_again_while_it_is_made_gets_its_answer() {
    let (library, faults) = faulty_library();
    let trips = library.folder(OWNER, "Trips", Place::Top).await;
    let delete = || library.change(OWNER, "delete", LibraryChange::DeleteFolder { id: trips });
    let gate = Gate::default();
    faults.next(RecordsFault::SlowAnswer(gate.clone()));
    let (again, first) = tokio::join!(delete(), async {
        gate.reached().await;
        let first = delete().await;
        gate.open();
        first
    });
    let first = first.unwrap();
    assert!(first.applied);
    assert_eq!(again.unwrap(), first);
}

#[tokio::test]
async fn spec_folder_007_an_artifact_stays_in_its_project_until_the_project_is_gone() {
    let library = library(true);
    let project = library.project(persons(OWNER), "trips", Some(APP)).await;
    let chat = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    library
        .service
        .create(
            chat.clone(),
            person(OWNER, "chat"),
            RequestedConversation {
                channel: Some(project.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    library
        .service
        .save_for_app(
            chat.clone(),
            person(OWNER, "save"),
            AppArtifactSave {
                app: ExtensionAppId::new("notes").unwrap(),
                person: PrincipalId::new(OWNER).unwrap(),
                name: "Plan.md".into(),
                media_type: "text/markdown".into(),
                content: b"plan".to_vec(),
            },
        )
        .await
        .unwrap();
    library
        .service
        .delete(chat, person(OWNER, "delete"))
        .await
        .unwrap();
    let page = library.page(OWNER, in_channel(&project)).await.unwrap();
    let row = &page.rows[0];
    let plan = row.artifact.id;
    assert_eq!(row.place, Some(top_of(&project)));
    assert_eq!(page.kinds.as_deref(), Some(&[row.kind][..]));
    let general = LibraryAsk {
        channel: Some(ChannelId::DEFAULT.to_owned()),
        ..ask(10)
    };
    assert!(library.names(OWNER, general.clone()).await.is_empty());

    library
        .service
        .delete_app_project(
            person(OWNER, "uninstall"),
            project.id(),
            &PrincipalId::new(APP).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(library.place_of(plan).await, Place::Top);
    assert_eq!(library.names(OWNER, general).await, ["Plan.md"]);
}

#[tokio::test]
async fn spec_folder_007_a_shared_artifact_shows_its_chats_project_and_no_place() {
    let library = library(true);
    let chat = library.chat(OWNER, "chat").await;
    library
        .publish(&chat, &[(ARTIFACT_A, "Plan.md", "text/markdown")])
        .await;
    library.listed(&[&chat]).await;
    let mine = library.folder(OWNER, "Mine", Place::Top).await;
    let into = LibraryChange::MoveArtifact {
        id: artifact_id(ARTIFACT_A),
        place: Place::Folder(mine),
    };
    library.change(OWNER, "file it", into).await.unwrap();
    let shared = (chat.to_string(), None);
    library.shared.with_reader.lock().unwrap().push(shared);
    let page = library.page(READER, ask(10)).await.unwrap();
    assert_eq!(page.rows[0].place, None);
    assert_eq!(page.rows[0].channel, None);
    assert!(library.names(READER, in_folder(mine)).await.is_empty());
    assert_eq!(library.names(OWNER, in_folder(mine)).await, ["Plan.md"]);
}

#[tokio::test]
async fn spec_folder_006_the_policy_is_asked_wherever_something_is_made() {
    let library = library(true);
    let folder = library.folder(OWNER, "Mine", Place::Top).await;
    let project = library.project(persons(OWNER), "Trips", None).await;
    let plan = library.make(OWNER, "Plan.md", Place::Top).await.unwrap().id;
    let shared = library.project(teams(), "Shared", None).await;
    let places = [
        (persons(OWNER), Place::Top),
        (persons(OWNER), top_of(&project)),
        (persons(OWNER), Place::Folder(folder)),
        (teams(), top_of(&shared)),
    ];
    for denial in [AccessDenial::NotPermitted, AccessDenial::Unavailable] {
        let unsure = denial == AccessDenial::Unavailable;
        for (at, (owner, place)) in places.iter().enumerate() {
            *library.shared.no_library.lock().unwrap() =
                Some((denial.clone(), vec![owner.clone()]));
            let made = library.make(OWNER, "New.md", place.clone()).await;
            let change = LibraryChange::NewFolder {
                name: called("New"),
                place: place.clone(),
            };
            let folder = library.change(OWNER, &format!("new {at}"), change).await;
            let change = LibraryChange::MoveArtifact {
                id: plan,
                place: place.clone(),
            };
            let moved = library.change(OWNER, &format!("move {at}"), change).await;
            for refused in [made.map(drop), folder.map(drop), moved.map(drop)] {
                match refused {
                    Err(ChatPortError::Unavailable) => assert!(unsure, "{place:?}"),
                    Err(
                        ChatPortError::LibraryFolderNotFound
                        | ChatPortError::LibraryFolderLoop
                        | ChatPortError::LibraryFull
                        | ChatPortError::LibraryOtherOwner
                        | ChatPortError::LibraryKindChanged,
                    ) => assert!(!unsure, "{place:?}"),
                    other => panic!("{place:?} {other:?}"),
                }
            }
        }
    }
    *library.shared.no_library.lock().unwrap() = None;
    assert_eq!(library.folder_names(OWNER, None).await, ["Mine"]);
    assert_eq!(library.place_of(plan).await, Place::Top);
}

#[tokio::test]
async fn spec_folder_009_a_file_made_outside_a_chat_follows_the_same_rules() {
    let library = library(true);
    let project = library.project(teams(), "trips", None).await;
    let make = |who: &'static str, request: &'static str, place: Place| {
        let new = NewArtifact {
            name: called("Trip.html"),
            media_type: MediaType::parse("text/html").unwrap(),
            bytes: b"<p>trip</p>".to_vec(),
            place,
        };
        let once = WriteRequest::new(request.to_owned(), request.as_bytes()).unwrap();
        library
            .artifacts
            .make_artifact(chat_person(who, request), once, new)
    };
    assert!(matches!(
        make(READER, "one", top_of(&project)).await,
        Err(ChatPortError::ProjectNotFound)
    ));
    let made = make(MATE, "one", top_of(&project)).await.unwrap();
    let again = make(MATE, "one", top_of(&project)).await.unwrap();
    assert_eq!(again.id, made.id);
    let held = library.store.artifact(made.id).await.unwrap().unwrap();
    assert_eq!((held.owner.owner, held.place), (teams(), top_of(&project)));
    let mine = library.folder(MATE, "Mine", Place::Top).await;
    assert!(matches!(
        make(OWNER, "two", Place::Folder(mine)).await,
        Err(ChatPortError::LibraryFolderNotFound)
    ));
    let filed = make(MATE, "two", Place::Folder(mine)).await.unwrap();
    assert_eq!(library.place_of(filed.id).await, Place::Folder(mine));
    let gone = LibraryChange::DeleteFolder { id: mine };
    library.change(MATE, "drop it", gone).await.unwrap();
    let again = make(MATE, "two", Place::Folder(mine)).await.unwrap();
    assert_eq!(again.id, filed.id);
    library.shared.mate_left.store(true, Ordering::SeqCst);
    let again = make(MATE, "one", top_of(&project)).await.unwrap();
    assert_eq!(again.id, made.id);
    assert!(matches!(
        make(MATE, "three", top_of(&project)).await,
        Err(ChatPortError::ProjectNotFound)
    ));
}

#[tokio::test]
async fn spec_folder_006_folders_page_past_what_the_reader_may_not_see() {
    let library = library(true);
    for at in 0..300 {
        library
            .folder(READER, &format!("theirs {at}"), Place::Top)
            .await;
    }
    for name in ["One", "Two", "Three"] {
        library.folder(OWNER, name, Place::Top).await;
    }
    let mut names = Vec::new();
    let mut after = 0;
    loop {
        let page = library
            .artifacts
            .library_folders(&chat_person(OWNER, "folders"), None, after, 2)
            .await
            .unwrap();
        assert!(page.folders.len() <= 2);
        names.extend(page.folders.into_iter().map(|folder| folder.name));
        match page.next {
            Some(next) => after = next,
            None => break,
        }
    }
    assert_eq!(names, [called("One"), called("Two"), called("Three")]);
}
