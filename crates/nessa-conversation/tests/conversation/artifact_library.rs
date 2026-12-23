use super::*;
use crate::application::{
    ArtifactListingIndex, ArtifactListingStore, ConversationDependencies, ConversationLimits,
    ProviderSessionErasers, RequestedConversation, SubmissionMode, SubmittedMessage,
};
use crate::conversation_test_support::{
    only, AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit, Provider,
    ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use crate::infrastructure::{
    CedarConversationAccessPolicy, LocalArtifactListing, LocalConversationStore,
};
use nessa_auth::application::group_admin::{GroupClosure, GroupClosureReader};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::resource_shares::{ShareRole, ShareRow, ShareRows, SharedResource};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_sdk::infrastructure::session_storage::{RecordStorage, RuntimeMessageCommitClock};
use nessa_types::app_identity::ExtensionAppId;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const OWNER: &str = "person";
const READER: &str = "kai";

struct NoTeams;

impl GroupClosureReader for NoTeams {
    fn closure(&self, _: &OrganizationId, _: &PrincipalId) -> Result<GroupClosure, AccessError> {
        Ok(GroupClosure {
            revision: 1,
            groups: Vec::new(),
        })
    }
}

#[derive(Default)]
struct Shared {
    with_reader: Mutex<Vec<(String, Option<u64>)>>,
}

impl ShareRows for Shared {
    fn reaching(
        &self,
        _: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        Ok(self
            .with_reader
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, _)| id.as_str() == resource.id)
            .map(|(_, ends_at_ms)| ShareRow {
                subject: nessa_auth::domain::OwnerRef::Person(PrincipalId::new(READER).unwrap()),
                role: ShareRole::Read,
                ends_at_ms: *ends_at_ms,
            })
            .collect())
    }
}

struct Library {
    service: ConversationService,
    store: Arc<LocalArtifactListing>,
    file: std::path::PathBuf,
    shared: Arc<Shared>,
    _directory: tempfile::TempDir,
}

fn person(who: &str, action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(who).unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
        person: None,
    }
}

fn library(bound: bool) -> Library {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    let shared = Arc::new(Shared::default());
    let policy: Arc<dyn crate::application::ConversationAccessPolicyEvaluator> = Arc::new(
        CedarConversationAccessPolicy::new()
            .unwrap()
            .with_groups(Arc::new(NoTeams))
            .with_shares(shared.clone()),
    );
    let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(policy.clone()),
    );
    let service = ConversationService::new(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents: only(Arc::new(Provider::new(
                Arc::new(ProviderFactory::default()),
            ))),
            storage: storage.clone(),
            metadata: metadata.clone(),
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: metadata.clone(),
            listing: metadata.clone(),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
    )
    .unwrap();
    let file = root.join("listing.sqlite3");
    let store = Arc::new(LocalArtifactListing::open(&file).unwrap());
    if bound {
        service.bind_artifact_listing(ArtifactListingIndex::new(store.clone(), Box::new(|| false)));
    }
    Library {
        service,
        store,
        file,
        shared,
        _directory: directory,
    }
}

impl Library {
    async fn chat(&self, who: &str, request: &str) -> ConversationId {
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        self.service
            .create(
                id.clone(),
                person(who, request),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        self.service
            .submit(
                id.clone(),
                person(who, &format!("{request}-say")),
                "say".to_owned(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "hello".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        id
    }

    async fn publish(&self, chat: &ConversationId, heads: &[(&str, &str, &str)]) {
        self.publish_from(chat, None, heads).await;
    }

    async fn publish_from(
        &self,
        chat: &ConversationId,
        app: Option<&str>,
        heads: &[(&str, &str, &str)],
    ) {
        let token = self.store.owe(&chat.to_string()).await.unwrap();
        let heads = heads
            .iter()
            .map(|(artifact, name, media_type)| ListedArtifact {
                artifact: (*artifact).to_owned(),
                name: (*name).to_owned(),
                name_folded: name.to_lowercase(),
                media_type: (*media_type).to_owned(),
                size: 3,
                version: 1,
                digest: format!("sha256:{}", artifact.repeat(64).get(..64).unwrap()),
                recorded_at_ms: 7,
                actor: match app {
                    Some(_) => crate::application::ListedActor::Person,
                    None => crate::application::ListedActor::Agent,
                },
                app: app.map(|app| ExtensionAppId::new(app).unwrap()),
                turn: None,
            })
            .collect();
        self.store
            .replace(&chat.to_string(), heads, token)
            .await
            .unwrap();
    }

    async fn page(&self, who: &str, ask: LibraryAsk) -> Result<LibraryPage, ConversationError> {
        self.service
            .artifact_library(&person(who, "library"), ask)
            .await
    }

    async fn names(&self, who: &str, ask: LibraryAsk) -> Vec<String> {
        self.page(who, ask)
            .await
            .unwrap()
            .rows
            .into_iter()
            .map(|row| row.artifact.name)
            .collect()
    }

    async fn listed(&self, chats: &[&ConversationId]) {
        let ids: Vec<ConversationId> = chats.iter().map(|chat| (*chat).clone()).collect();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let rows = self
                    .service
                    .inner
                    .listing
                    .listed(&ids, false, &crate::application::Reader::Owner)
                    .await
                    .unwrap();
                if rows.len() == ids.len() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("every chat has a summary");
    }
}

fn ask(limit: usize) -> LibraryAsk {
    LibraryAsk {
        limit,
        ..LibraryAsk::default()
    }
}

#[tokio::test]
async fn spec_library_005_a_page_lists_own_and_shared_artifacts_and_nothing_else() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    let theirs = library.chat(READER, "theirs").await;
    let unshared = library.chat(OWNER, "unshared").await;
    library.listed(&[&own, &theirs, &unshared]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library
        .publish(&theirs, &[("b", "Deck.html", "text/html")])
        .await;
    library
        .publish(&unshared, &[("c", "Secret.md", "text/markdown")])
        .await;

    let page = library.page(READER, ask(10)).await.unwrap();
    assert_eq!(
        page.rows
            .iter()
            .map(|row| (row.artifact.name.as_str(), row.reach))
            .collect::<Vec<_>>(),
        [("Deck.html", LibraryReach::Own)],
        "nothing of a chat that is not shared is paged"
    );
    assert!(page.whole);

    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((own.to_string(), None));
    let page = library.page(READER, ask(10)).await.unwrap();
    assert_eq!(
        page.rows
            .iter()
            .map(|row| (row.artifact.name.as_str(), row.reach, row.kind))
            .collect::<Vec<_>>(),
        [
            (
                "Deck.html",
                LibraryReach::Own,
                crate::application::ArtifactKind::Page
            ),
            (
                "Plan.md",
                LibraryReach::Share,
                crate::application::ArtifactKind::Document
            ),
        ]
    );
    assert_eq!(page.next, None);
    assert_eq!(
        library.names(OWNER, ask(10)).await,
        ["Secret.md", "Plan.md"],
        "the owner lists their own chats only"
    );

    library.shared.with_reader.lock().unwrap().clear();
    assert_eq!(
        library.names(READER, ask(10)).await,
        ["Deck.html"],
        "a stopped share stops the next page giving its chat's rows"
    );
}

#[tokio::test]
async fn spec_library_005_an_expired_share_admits_nothing() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((own.to_string(), Some(1)));
    assert!(library.names(READER, ask(10)).await.is_empty());
}

#[tokio::test]
async fn spec_library_005_pages_follow_the_cursor_and_filters_narrow_them() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                ("a", "Plan.md", "text/markdown"),
                ("b", "Deck.html", "text/html"),
                ("c", "Shot.png", "image/png"),
            ],
        )
        .await;
    let first = library.page(OWNER, ask(2)).await.unwrap();
    assert_eq!(
        first
            .rows
            .iter()
            .map(|row| row.artifact.name.as_str())
            .collect::<Vec<_>>(),
        ["Shot.png", "Deck.html"]
    );
    let next = first.next.expect("a full page names where the next starts");
    let second = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: first.incarnation.clone(),
                    seq: next.seq,
                    at: None,
                }),
                ..ask(2)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        second
            .rows
            .iter()
            .map(|row| row.artifact.name.as_str())
            .collect::<Vec<_>>(),
        ["Plan.md"]
    );
    assert_eq!(second.next, None);

    assert_eq!(
        library
            .names(
                OWNER,
                LibraryAsk {
                    kind: Some(crate::application::ArtifactKind::Image),
                    ..ask(10)
                }
            )
            .await,
        ["Shot.png"]
    );
    assert_eq!(
        library
            .names(
                OWNER,
                LibraryAsk {
                    query: Some("PLA".into()),
                    ..ask(10)
                }
            )
            .await,
        ["Plan.md"],
        "the query is case folded"
    );
    assert!(library
        .names(
            OWNER,
            LibraryAsk {
                reach: Some(LibraryReach::Share),
                ..ask(10)
            }
        )
        .await
        .is_empty());
    assert_eq!(
        library
            .names(
                OWNER,
                LibraryAsk {
                    channel: Some(ChannelId::new(ChannelId::DEFAULT).unwrap()),
                    ..ask(10)
                }
            )
            .await
            .len(),
        3,
        "a chat placed in no channel is in the default channel"
    );
    assert!(library
        .names(
            OWNER,
            LibraryAsk {
                channel: Some(ChannelId::new("ch_aaaaaaaaaa").unwrap()),
                ..ask(10)
            }
        )
        .await
        .is_empty());
}

#[tokio::test]
async fn spec_library_011_a_first_page_names_the_kinds_every_filter_but_kind_keeps() {
    use crate::application::ArtifactKind;
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                ("a", "Plan.md", "text/markdown"),
                ("b", "Deck.html", "text/html"),
                ("c", "Shot.png", "image/png"),
                ("d", "Plan.png", "image/png"),
            ],
        )
        .await;

    let first = library.page(OWNER, ask(1)).await.unwrap();
    assert_eq!(first.rows.len(), 1, "a full page still counts every kind");
    assert_eq!(
        first.kinds,
        Some(vec![
            ArtifactKind::Document,
            ArtifactKind::Page,
            ArtifactKind::Image
        ]),
        "in ArtifactKind order, each once"
    );

    let images = library
        .page(
            OWNER,
            LibraryAsk {
                kind: Some(ArtifactKind::Image),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(images.rows.len(), 2);
    assert_eq!(
        images.kinds, first.kinds,
        "the kind filter narrows the rows, never the kinds offered"
    );

    let planned = library
        .page(
            OWNER,
            LibraryAsk {
                query: Some("plan".into()),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        planned.kinds,
        Some(vec![ArtifactKind::Document, ArtifactKind::Image]),
        "every other filter narrows the kinds"
    );
    assert_eq!(
        library
            .page(
                OWNER,
                LibraryAsk {
                    reach: Some(LibraryReach::Share),
                    ..ask(10)
                },
            )
            .await
            .unwrap()
            .kinds,
        Some(vec![]),
        "nothing shared names no kind"
    );

    let next = first.next.expect("more rows remain");
    let second = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: first.incarnation.clone(),
                    seq: next.seq,
                    at: None,
                }),
                ..ask(1)
            },
        )
        .await
        .unwrap();
    assert_eq!(second.kinds, None, "only a first page names kinds");
    let two = library.page(OWNER, ask(2)).await.unwrap();
    assert_eq!(
        second.rows[0].artifact.name, two.rows[1].artifact.name,
        "counting kinds past a full page leaves its next where the page ended"
    );
}

#[tokio::test]
async fn spec_plugin_010_library_filters_by_app() {
    use crate::application::ArtifactKind;
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    let study = library.chat(OWNER, "study").await;
    let notes = library.chat(OWNER, "notes").await;
    let theirs = library.chat(READER, "theirs").await;
    library.listed(&[&own, &study, &notes, &theirs]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library
        .publish_from(
            &study,
            Some("student-workspace"),
            &[
                ("b", "Sheet.md", "text/markdown"),
                ("c", "Chart.png", "image/png"),
            ],
        )
        .await;
    library
        .publish_from(&notes, Some("notes"), &[("d", "Note.html", "text/html")])
        .await;
    library
        .publish_from(
            &theirs,
            Some("hidden-app"),
            &[("e", "Secret.md", "text/markdown")],
        )
        .await;
    let app = |id: &str| ExtensionAppId::new(id).unwrap();

    let first = library.page(OWNER, ask(10)).await.unwrap();
    assert_eq!(
        first.apps,
        Some(vec![app("notes"), app("student-workspace")]),
        "the apps of every readable artifact, in id order; an unreadable chat names none"
    );
    let study_rows: Vec<_> = first
        .rows
        .iter()
        .filter(|row| row.artifact.app == Some(app("student-workspace")))
        .map(|row| row.artifact.name.clone())
        .collect();
    assert_eq!(study_rows, vec!["Chart.png", "Sheet.md"]);

    let by_app = library
        .page(
            OWNER,
            LibraryAsk {
                app: Some(app("student-workspace")),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        by_app
            .rows
            .iter()
            .map(|row| row.artifact.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Chart.png", "Sheet.md"]
    );
    assert_eq!(
        by_app.apps, first.apps,
        "the app filter narrows the rows, never the apps offered"
    );
    assert_eq!(
        by_app.kinds,
        Some(vec![ArtifactKind::Document, ArtifactKind::Image]),
        "the app filter narrows the kinds"
    );

    let images = library
        .page(
            OWNER,
            LibraryAsk {
                kind: Some(ArtifactKind::Image),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(
        images.apps,
        Some(vec![app("student-workspace")]),
        "every other filter narrows the apps"
    );

    let none = library
        .page(
            OWNER,
            LibraryAsk {
                app: Some(app("hidden-app")),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert!(
        none.rows.is_empty(),
        "an app filter reaches no chat the caller cannot read"
    );

    let later = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: first.incarnation.clone(),
                    seq: i64::MAX,
                    at: None,
                }),
                ..ask(10)
            },
        )
        .await
        .unwrap();
    assert_eq!(later.apps, None, "only a first page names apps");
}

#[tokio::test]
async fn spec_plugin_010_library_apps_past_their_bound_are_absent() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    let heads = |count: usize| -> Vec<ListedArtifact> {
        (0..count)
            .map(|at| ListedArtifact {
                artifact: format!("{at:032x}"),
                name: format!("Sheet {at}.md"),
                name_folded: format!("sheet {at}.md"),
                media_type: "text/markdown".to_owned(),
                size: 3,
                version: 1,
                digest: format!("sha256:{at:064x}"),
                recorded_at_ms: 7,
                actor: crate::application::ListedActor::Person,
                app: Some(ExtensionAppId::new(format!("app-{at}")).unwrap()),
                turn: None,
            })
            .collect()
    };
    for (count, named) in [(LIBRARY_APPS, true), (LIBRARY_APPS + 1, false)] {
        let token = library.store.owe(&own.to_string()).await.unwrap();
        library
            .store
            .replace(&own.to_string(), heads(count), token)
            .await
            .unwrap();
        let page = library.page(OWNER, ask(1)).await.unwrap();
        assert_eq!(
            page.apps.map(|apps| apps.len()),
            named.then_some(count),
            "{count} apps"
        );
        assert!(page.kinds.is_some(), "the kinds are named either way");
    }
}

#[tokio::test]
async fn spec_library_011_kinds_stay_whole_past_the_read_bound_of_rows() {
    use crate::application::ArtifactKind;
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    let names: Vec<(String, String)> = (0..LIBRARY_SCAN_BUDGET + 10)
        .map(|index| (format!("{index:032x}"), format!("note-{index}.md")))
        .collect();
    let shot = "f".repeat(32);
    let mut heads: Vec<(&str, &str, &str)> = names
        .iter()
        .map(|(artifact, name)| (artifact.as_str(), name.as_str(), "text/markdown"))
        .collect();
    heads.push((shot.as_str(), "shot.png", "image/png"));
    library.publish(&own, &heads).await;
    let first = library.page(OWNER, ask(1)).await.unwrap();
    assert_eq!(
        first.kinds,
        Some(vec![ArtifactKind::Document, ArtifactKind::Image]),
        "kinds are counted per chat, not by walking every row"
    );
}

#[tokio::test]
async fn spec_library_011_kinds_at_the_chat_limit_answer_within_the_page_budget() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library.others(LIBRARY_KINDS_CHATS - 1);
    let started = std::time::Instant::now();
    let first = library.page(OWNER, ask(50)).await.unwrap();
    assert!(
        started.elapsed() < PAGE_BUDGET,
        "a first page admitting {LIBRARY_KINDS_CHATS} chats for kinds took {:?}",
        started.elapsed()
    );
    assert_eq!(
        first.kinds,
        Some(vec![crate::application::ArtifactKind::Document]),
        "chats the caller may not read name no kind"
    );
    library.others(1);
    assert_eq!(
        library.page(OWNER, ask(50)).await.unwrap().kinds,
        None,
        "past the chat limit no kinds are named"
    );
}

#[tokio::test]
async fn spec_library_006_a_cursor_from_another_listing_file_is_refused() {
    let library = library(true);
    let refused = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(LibraryCursor {
                    incarnation: "0".repeat(32),
                    seq: 1,
                    at: None,
                }),
                ..ask(10)
            },
        )
        .await;
    assert!(matches!(refused, Err(ConversationError::InvalidInput)));
    let empty = library
        .page(
            OWNER,
            LibraryAsk {
                query: Some(String::new()),
                ..ask(10)
            },
        )
        .await;
    assert!(matches!(empty, Err(ConversationError::InvalidInput)));
    assert!(matches!(
        library.page(OWNER, ask(0)).await,
        Err(ConversationError::InvalidInput)
    ));
}

#[tokio::test]
async fn spec_library_006_whole_is_false_only_while_a_chat_the_caller_reads_is_owed() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    let theirs = library.chat(READER, "theirs").await;
    library.listed(&[&own, &theirs]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library.store.owe(&theirs.to_string()).await.unwrap();
    assert!(
        library.page(OWNER, ask(10)).await.unwrap().whole,
        "a chat the caller may not read being owed says nothing to them"
    );
    assert!(!library.page(READER, ask(10)).await.unwrap().whole);
    library.store.owe(&own.to_string()).await.unwrap();
    let page = library.page(OWNER, ask(10)).await.unwrap();
    assert!(!page.whole);
    assert_eq!(page.rows.len(), 1, "rows already listed are still given");
}

#[tokio::test]
async fn spec_library_006_a_gateway_with_no_listing_answers_the_method_unavailable() {
    let library = library(false);
    assert!(matches!(
        library.page(OWNER, ask(10)).await,
        Err(ConversationError::MethodUnavailable)
    ));
}

#[tokio::test]
async fn spec_library_011_kinds_past_the_artifact_limit_are_absent_even_when_nothing_matches() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[("a", "Plan.md", "text/markdown")])
        .await;
    library.rows_in_one_chat(LIBRARY_KINDS_ARTIFACTS - 1);
    let mut nothing = ask(50);
    nothing.query = Some("no-such-name".into());
    assert_eq!(
        library.page(OWNER, ask(50)).await.unwrap().kinds,
        Some(vec![crate::application::ArtifactKind::Document]),
        "at the artifact limit kinds are still named"
    );
    library.rows_in_one_chat(1);
    assert_eq!(
        library.page(OWNER, nothing).await.unwrap().kinds,
        None,
        "past the artifact limit no kinds are named, whatever the query matches"
    );
}

const OTHER_CHATS: usize = 5_000;

const PAGE_BUDGET: Duration = Duration::from_secs(5);

impl Library {
    fn rows_in_one_chat(&self, count: usize) {
        let mut connection = nessa_local_database::rusqlite::Connection::open(&self.file).unwrap();
        let transaction = connection.transaction().unwrap();
        let last: i64 = transaction
            .query_row("SELECT last_seq FROM listing_identity", [], |row| {
                row.get(0)
            })
            .unwrap();
        let conversation = uuid::Uuid::new_v4().to_string();
        for index in 0..count {
            transaction
                .execute(
                    "INSERT INTO artifact_listing (conversation, artifact, name, name_folded, \
                     media_type, size, version, digest, recorded_at_ms, actor_kind, turn, seq, \
                     recent_ms) \
                     VALUES (?1, ?2, 'theirs.md', 'theirs.md', 'text/markdown', 3, 1, ?3, 7, \
                     'agent', NULL, ?4, 7)",
                    nessa_local_database::rusqlite::params![
                        conversation,
                        format!("{index:032x}"),
                        format!("sha256:{}", "b".repeat(64)),
                        last + 1 + index as i64
                    ],
                )
                .unwrap();
        }
        transaction
            .execute(
                "UPDATE listing_identity SET last_seq = ?1",
                [last + count as i64],
            )
            .unwrap();
        transaction.commit().unwrap();
    }

    fn others(&self, count: usize) {
        let mut connection = nessa_local_database::rusqlite::Connection::open(&self.file).unwrap();
        let transaction = connection.transaction().unwrap();
        let last: i64 = transaction
            .query_row("SELECT last_seq FROM listing_identity", [], |row| {
                row.get(0)
            })
            .unwrap();
        for index in 0..count {
            let conversation = uuid::Uuid::new_v4().to_string();
            let seq = last + 1 + index as i64;
            transaction
                .execute(
                    "INSERT INTO artifact_listing (conversation, artifact, name, name_folded, \
                     media_type, size, version, digest, recorded_at_ms, actor_kind, turn, seq, \
                     recent_ms) \
                     VALUES (?1, ?2, 'theirs.md', 'theirs.md', 'text/markdown', 3, 1, ?3, 7, \
                     'agent', NULL, ?4, 7)",
                    nessa_local_database::rusqlite::params![
                        conversation,
                        format!("{index:032x}"),
                        format!("sha256:{}", "b".repeat(64)),
                        seq
                    ],
                )
                .unwrap();
            transaction
                .execute(
                    "INSERT INTO artifact_owed (conversation, token) VALUES (?1, ?2)",
                    nessa_local_database::rusqlite::params![conversation, seq],
                )
                .unwrap();
        }
        transaction
            .execute(
                "UPDATE listing_identity SET last_seq = ?1, last_token = ?1",
                [last + count as i64],
            )
            .unwrap();
        transaction.commit().unwrap();
    }
}

#[tokio::test]
async fn spec_library_007_a_page_does_bounded_work_over_five_thousand_chats_it_may_not_read() {
    let library = library(true);
    let mut chats = Vec::new();
    for index in 0..20 {
        chats.push(library.chat(OWNER, &format!("own-{index}")).await);
    }
    library.listed(&chats.iter().collect::<Vec<_>>()).await;
    for (index, chat) in chats.iter().enumerate() {
        let artifact = format!("{index:032x}");
        library
            .publish(chat, &[(artifact.as_str(), "mine.md", "text/markdown")])
            .await;
    }
    library.others(OTHER_CHATS);

    let mut walked = Vec::new();
    let mut cursor = None;
    let mut pages = 0;
    loop {
        let started = std::time::Instant::now();
        let page = library
            .page(
                OWNER,
                LibraryAsk {
                    cursor: cursor.clone(),
                    ..ask(50)
                },
            )
            .await
            .unwrap();
        assert!(
            started.elapsed() < PAGE_BUDGET,
            "a page over {OTHER_CHATS} unreadable chats took {:?}",
            started.elapsed()
        );
        if pages == 0 {
            assert_eq!(
                page.kinds, None,
                "a first page the scan budget cut names no kinds rather than a part of them"
            );
        }
        pages += 1;
        walked.extend(page.rows.into_iter().map(|row| row.conversation));
        match page.next {
            Some(next) => {
                cursor = Some(LibraryCursor {
                    incarnation: page.incarnation,
                    seq: next.seq,
                    at: None,
                })
            }
            None => break,
        }
    }
    assert!(
        pages >= 2,
        "the scan budget ends a page before it reads every row"
    );
    let mut expected: Vec<ConversationId> = chats.into_iter().rev().collect();
    let mut seen = walked.clone();
    seen.sort_by_key(ToString::to_string);
    seen.dedup();
    assert_eq!(seen.len(), walked.len(), "no row is given twice");
    assert_eq!(
        walked,
        std::mem::take(&mut expected),
        "every own row, newest first"
    );
}

#[tokio::test]
async fn spec_library_006_owed_chats_the_caller_may_not_read_say_nothing_until_too_many_to_admit() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    let nothing = || LibraryAsk {
        query: Some("matches no row".into()),
        ..ask(10)
    };
    library.others(100);
    assert!(
        library.page(OWNER, nothing()).await.unwrap().whole,
        "chats the owner may not read being owed say nothing"
    );
    library.others(LIBRARY_SCAN_BUDGET);
    assert!(
        !library.page(OWNER, nothing()).await.unwrap().whole,
        "a page does not admit more owed chats than its scan budget to say whole"
    );
}

#[test]
fn spec_library_005_every_policy_that_permits_artifact_read_names_its_reach() {
    let mut permitting: Vec<&str> = crate::infrastructure::CONVERSATION_POLICIES
        .iter()
        .flat_map(|source| source.split("@id(\"").skip(1))
        .filter(|policy| {
            policy.contains("permit")
                && policy.contains("Action::\"artifact.read\"")
                && policy.contains("principal is NessaConversation::Person")
        })
        .map(|policy| policy.split('"').next().unwrap())
        .collect();
    permitting.sort_unstable();
    assert_eq!(
        permitting,
        [
            APP_ARTIFACT_READS[0],
            APP_ARTIFACT_READS[1],
            OWNER_ARTIFACT_READ,
            SHARE_READ
        ],
        "a new person permit of artifact.read needs its Library reach in library_reach"
    );
}

#[tokio::test]
async fn spec_library_005_a_name_query_matches_the_folded_name_whatever_its_characters() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                ("a", "Q3_Plan.md", "text/markdown"),
                ("b", "Q3-Plan.md", "text/markdown"),
                ("c", "100%.md", "text/markdown"),
                ("d", "ΟΔΟΣ.md", "text/markdown"),
            ],
        )
        .await;
    let found = |query: &str| LibraryAsk {
        query: Some(query.into()),
        ..ask(10)
    };
    assert_eq!(library.names(OWNER, found("q3_")).await, ["Q3_Plan.md"]);
    assert_eq!(library.names(OWNER, found("%")).await, ["100%.md"]);
    assert_eq!(
        library.names(OWNER, found("plan")).await,
        ["Q3-Plan.md", "Q3_Plan.md"]
    );
    assert_eq!(
        library.names(OWNER, found("οσ")).await,
        ["ΟΔΟΣ.md"],
        "a final sigma folds as any sigma"
    );
}

#[tokio::test]
async fn spec_library_007_a_query_that_matches_nothing_still_reads_a_bounded_page() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library.others(OTHER_CHATS);
    let mut cursor = None;
    let mut pages = 0;
    loop {
        let page = library
            .page(
                OWNER,
                LibraryAsk {
                    cursor: cursor.clone(),
                    query: Some("matches no row".into()),
                    ..ask(50)
                },
            )
            .await
            .unwrap();
        assert!(page.rows.is_empty());
        pages += 1;
        match page.next {
            Some(next) => {
                cursor = Some(LibraryCursor {
                    incarnation: page.incarnation,
                    seq: next.seq,
                    at: None,
                })
            }
            None => break,
        }
    }
    assert_eq!(
        pages,
        OTHER_CHATS.div_ceil(LIBRARY_SCAN_BUDGET),
        "each page reads at most the scan budget of rows, and the last names no next"
    );
}

fn recent(limit: usize) -> LibraryAsk {
    LibraryAsk {
        sort: LibrarySort::Recent,
        limit,
        ..LibraryAsk::default()
    }
}

impl Library {
    async fn open(
        &self,
        who: &str,
        chat: &ConversationId,
        artifact: &str,
    ) -> Result<bool, ConversationError> {
        self.service
            .artifact_opened(
                &person(who, "open"),
                chat,
                &nessa_sdk::application::agent_execution::sessions::ArtifactId::parse(artifact)
                    .unwrap(),
            )
            .await
    }
}

const ARTIFACT_A: &str = "a0000000000040008000000000000001";
const ARTIFACT_B: &str = "a0000000000040008000000000000002";

#[tokio::test]
async fn spec_library_008_an_open_puts_the_artifact_first_in_the_openers_recents() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                (ARTIFACT_A, "Plan.md", "text/markdown"),
                (ARTIFACT_B, "Deck.html", "text/html"),
            ],
        )
        .await;
    assert_eq!(
        library.names(OWNER, recent(10)).await,
        ["Deck.html", "Plan.md"]
    );
    assert!(library.open(OWNER, &own, ARTIFACT_A).await.unwrap());
    assert!(
        !library.open(OWNER, &own, ARTIFACT_A).await.unwrap(),
        "a second open within a minute writes nothing"
    );
    let page = library.page(OWNER, recent(10)).await.unwrap();
    assert_eq!(
        page.rows
            .iter()
            .map(|row| (row.artifact.name.as_str(), row.opened_at_ms))
            .collect::<Vec<_>>(),
        [("Plan.md", Some(1_700_000_000_123)), ("Deck.html", None)]
    );
    assert_eq!(
        library.names(OWNER, ask(10)).await,
        ["Deck.html", "Plan.md"],
        "the newest order is unchanged by an open"
    );
}

#[tokio::test]
async fn spec_library_008_only_a_reader_of_the_chat_marks_it_and_a_revoked_share_shows_nothing() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(&own, &[(ARTIFACT_A, "Plan.md", "text/markdown")])
        .await;
    assert!(
        matches!(
            library.open(READER, &own, ARTIFACT_A).await,
            Err(ConversationError::NotFound)
        ),
        "no share, no mark"
    );
    library
        .shared
        .with_reader
        .lock()
        .unwrap()
        .push((own.to_string(), None));
    assert!(library.open(READER, &own, ARTIFACT_A).await.unwrap());
    let page = library.page(READER, recent(10)).await.unwrap();
    assert_eq!(page.rows[0].opened_at_ms, Some(1_700_000_000_123));
    assert_eq!(
        library.page(OWNER, recent(10)).await.unwrap().rows[0].opened_at_ms,
        None,
        "the reader's mark is theirs alone"
    );
    library.shared.with_reader.lock().unwrap().clear();
    assert!(
        library
            .page(READER, recent(10))
            .await
            .unwrap()
            .rows
            .is_empty(),
        "after the revoke neither the row nor the mark is shown"
    );
}

#[tokio::test]
async fn spec_library_010_a_recent_cursor_carries_its_place_and_a_mismatched_one_is_refused() {
    let library = library(true);
    let own = library.chat(OWNER, "own").await;
    library.listed(&[&own]).await;
    library
        .publish(
            &own,
            &[
                (ARTIFACT_A, "Plan.md", "text/markdown"),
                (ARTIFACT_B, "Deck.html", "text/html"),
            ],
        )
        .await;
    library.open(OWNER, &own, ARTIFACT_A).await.unwrap();
    let first = library.page(OWNER, recent(1)).await.unwrap();
    assert_eq!(first.rows[0].artifact.name, "Plan.md");
    let next = first.next.expect("a second row remains");
    assert_eq!(next.at, 1_700_000_000_123);
    let cursor = |at| LibraryCursor {
        incarnation: first.incarnation.clone(),
        seq: next.seq,
        at,
    };
    let second = library
        .page(
            OWNER,
            LibraryAsk {
                cursor: Some(cursor(Some(next.at))),
                ..recent(1)
            },
        )
        .await
        .unwrap();
    assert_eq!(second.rows[0].artifact.name, "Deck.html");
    assert_eq!(second.next, None);
    for refused in [
        LibraryAsk {
            cursor: Some(cursor(None)),
            ..recent(1)
        },
        LibraryAsk {
            cursor: Some(cursor(Some(next.at))),
            ..ask(1)
        },
    ] {
        assert!(matches!(
            library.page(OWNER, refused).await,
            Err(ConversationError::InvalidInput)
        ));
    }
}

#[tokio::test]
async fn spec_library_010_a_gateway_with_no_listing_marks_nothing() {
    let library = library(false);
    let own = library.chat(OWNER, "own").await;
    assert!(matches!(
        library.open(OWNER, &own, ARTIFACT_A).await,
        Err(ConversationError::MethodUnavailable)
    ));
}
