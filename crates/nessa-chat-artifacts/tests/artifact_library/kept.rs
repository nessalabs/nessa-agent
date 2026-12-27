use super::*;
use nessa_agent_ports::agent_execution::sessions::PublishedFile;
use nessa_artifacts::{
    domain::CommentText,
    infrastructure::{Faults, Gate, RecordsFault},
};
use nessa_conversation::application::SubmittedArtifact;

const PLAN: &[(&str, &str, &str)] = &[(ARTIFACT_A, "Plan.md", "text/markdown")];

fn plan() -> ArtifactId {
    artifact_id(ARTIFACT_A)
}

impl Library {
    async fn file(&self) -> PublishedFile {
        let versions = self.store.versions(plan()).await.unwrap();
        versions[0].file.clone()
    }

    async fn kept(&self) {
        let chat = self.chat(OWNER, "made").await;
        self.publish(&chat, PLAN).await;
        self.service
            .delete(chat, person(OWNER, "delete-chat"))
            .await
            .unwrap();
    }

    async fn link(
        &self,
        who: &str,
        request: &str,
        chat: &ConversationId,
    ) -> Result<bool, ChatPortError> {
        self.artifacts
            .link_artifact(chat_person(who, request), plan(), chat.clone())
            .await
    }

    async fn unlink(
        &self,
        who: &str,
        request: &str,
        chat: &ConversationId,
    ) -> Result<bool, ChatPortError> {
        self.artifacts
            .unlink_artifact(chat_person(who, request), plan(), chat.clone())
            .await
    }

    async fn remove(&self, who: &str, request: &str) -> Result<(), ChatPortError> {
        self.artifacts
            .delete_artifact(chat_person(who, request), plan())
            .await
    }

    async fn chats(&self, who: &str) -> Result<Vec<(ConversationId, bool)>, ChatPortError> {
        let page = self
            .artifacts
            .artifact_chats(&chat_person(who, "chats"), plan(), None)
            .await?;
        Ok(page
            .rows
            .into_iter()
            .map(|row| (row.link.conversation, row.made))
            .collect())
    }

    async fn comment(&self, who: &str, request: &str) -> Result<(), ChatPortError> {
        self.artifacts
            .write_artifact_comment(
                ArtifactReach::Artifact,
                chat_person(who, request),
                chat_person(who, request),
                plan(),
                CommentAsk::Thread {
                    version: 1,
                    anchor: None,
                    text: CommentText::new("clearer").unwrap(),
                },
            )
            .await
            .map(drop)
    }

    fn share(&self, chat: &ConversationId) {
        let mut shared = self.shared.with_reader.lock().unwrap();
        shared.push((chat.to_string(), None));
    }

    async fn ask_about(&self, who: &str, chat: &ConversationId, request: &str) {
        self.try_ask_about(who, chat, request).await.unwrap();
    }

    async fn try_ask_about(
        &self,
        who: &str,
        chat: &ConversationId,
        request: &str,
    ) -> Result<(), String> {
        self.service
            .submit(
                chat.clone(),
                person(who, request),
                request.to_owned(),
                SubmittedMessage {
                    text: "make it clearer".into(),
                    artifact: Some(SubmittedArtifact {
                        artifact: plan().to_string(),
                        version: 1,
                        quote: None,
                        comment: None,
                    }),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .map(drop)
            .map_err(|error| format!("{error:?}"))
    }
}

fn not_found<T: std::fmt::Debug>(answer: Result<T, ChatPortError>) {
    assert!(
        matches!(answer, Err(ChatPortError::ArtifactNotFound)),
        "{answer:?}"
    );
}

#[tokio::test]
async fn spec_artstore_011_kept_artifact_is_opened_after_chat_deleted() {
    let library = library(true);
    library.kept().await;
    let caller = chat_person(OWNER, "read");
    let file = library.file().await;
    let versions = |who| {
        let artifacts = library.artifacts.clone();
        async move {
            artifacts
                .artifact_versions(&ArtifactReach::Artifact, &chat_person(who, "read"), &plan())
                .await
        }
    };
    assert_eq!(versions(OWNER).await.unwrap().versions.len(), 1);
    let bytes = library
        .artifacts
        .read_artifact_file(&caller, plan(), &file, 1, 10)
        .await
        .unwrap();
    assert_eq!(bytes, b"ne");
    library.comment(OWNER, "comment").await.unwrap();
    let comments = library
        .artifacts
        .artifact_comments(ArtifactReach::Artifact, caller.clone(), plan(), None)
        .await
        .unwrap();
    assert_eq!(comments.threads.len(), 1);
    assert!(library
        .artifacts
        .artifact_opened(&caller, &ArtifactReach::Artifact, &plan())
        .await
        .unwrap());
    assert!(library.chats(OWNER).await.unwrap().is_empty());

    not_found(versions(READER).await);
    not_found(library.comment(READER, "theirs").await);
    not_found(library.chats(READER).await);
    let theirs = chat_person(READER, "read");
    not_found(
        library
            .artifacts
            .read_artifact_file(&theirs, plan(), &file, 0, 10)
            .await,
    );
}

#[tokio::test]
async fn spec_artstore_011_a_reader_of_a_linking_chat_reads_it_without_naming_that_chat() {
    let library = library(true);
    let made = library.chat(OWNER, "made").await;
    library.publish(&made, PLAN).await;
    library.share(&made);
    library.listed(&[&made]).await;
    let theirs = chat_person(READER, "read");
    let artifact = plan();
    let read = || {
        library
            .artifacts
            .artifact_versions(&ArtifactReach::Artifact, &theirs, &artifact)
    };
    assert_eq!(read().await.unwrap().versions.len(), 1);
    assert_eq!(library.chats(READER).await.unwrap(), [(made.clone(), true)]);
    not_found(library.comment(READER, "theirs").await);
    library.shared.with_reader.lock().unwrap().clear();
    not_found(read().await);

    library.share(&made);
    library.unlink(OWNER, "unlink", &made).await.unwrap();
    not_found(read().await);
}

#[tokio::test]
async fn spec_artstore_011_only_the_owner_links() {
    let library = library(true);
    let made = library.chat(OWNER, "made").await;
    let other = library.chat(OWNER, "other").await;
    let theirs = library.chat(READER, "theirs").await;
    library.publish(&made, PLAN).await;
    library.share(&made);
    library.listed(&[&made, &other]).await;

    not_found(library.link(READER, "take", &theirs).await);
    assert!(matches!(
        library.link(OWNER, "push", &theirs).await,
        Err(ChatPortError::NotFound)
    ));
    assert!(library.link(OWNER, "link", &other).await.unwrap());
    assert!(!library.link(OWNER, "again", &other).await.unwrap());
    assert_eq!(
        library.chats(OWNER).await.unwrap(),
        [(made.clone(), true), (other.clone(), false)]
    );

    assert!(matches!(
        library.unlink(READER, "remove", &made).await,
        Err(ChatPortError::NotFound)
    ));
    assert!(library.unlink(OWNER, "unlink", &other).await.unwrap());
    assert!(library.unlink(OWNER, "unlink", &other).await.unwrap());
    assert!(!library.unlink(OWNER, "unlink-2", &other).await.unwrap());
    assert_eq!(library.chats(OWNER).await.unwrap(), [(made, true)]);
}

#[tokio::test]
async fn spec_artstore_011_a_chats_owner_takes_anothers_artifact_out_of_it() {
    let library = library(true);
    let made = library.chat(OWNER, "made").await;
    let theirs = library.chat(READER, "theirs").await;
    library.publish(&made, PLAN).await;
    let by = ActionContext::new(OWNER, "panel", "link").unwrap();
    library
        .store
        .link(plan(), theirs.clone(), by, 8)
        .await
        .unwrap();
    assert!(library.unlink(READER, "unlink", &theirs).await.unwrap());
    assert_eq!(library.store.chats(plan()).await.unwrap().len(), 1);
    assert_eq!(library.names(OWNER, ask(10)).await, ["Plan.md"]);
}

#[tokio::test]
async fn spec_artstore_024_an_artifact_is_deleted_everywhere_and_only_by_its_owner() {
    let library = library(true);
    let made = library.chat(OWNER, "made").await;
    let other = library.chat(OWNER, "other").await;
    library.publish(&made, PLAN).await;
    library.share(&made);
    library.link(OWNER, "link", &other).await.unwrap();
    not_found(library.remove(READER, "delete").await);

    library.remove(OWNER, "delete").await.unwrap();
    for chat in [&made, &other] {
        assert!(library
            .store
            .in_chat(chat.clone())
            .await
            .unwrap()
            .is_empty());
    }
    library.remove(OWNER, "delete").await.unwrap();
    not_found(library.remove(OWNER, "delete-2").await);
    not_found(library.remove(READER, "delete").await);
    not_found(library.link(OWNER, "link-2", &other).await);
}

#[tokio::test]
async fn spec_artstore_026_asking_about_a_kept_artifact_links_it_to_that_chat() {
    let library = library(true);
    library.kept().await;
    let fresh = library.chat(OWNER, "fresh").await;
    let linked = || async { library.store.in_chat(fresh.clone()).await.unwrap().len() };
    library.ask_about(OWNER, &fresh, "asked").await;
    assert_eq!(linked().await, 1);
    library.unlink(OWNER, "unlink", &fresh).await.unwrap();
    library.ask_about(OWNER, &fresh, "asked").await;
    assert_eq!(linked().await, 0, "a message sent again links nothing");
    library.link(OWNER, "link", &fresh).await.unwrap();
    library.ask_about(OWNER, &fresh, "asked again").await;
    library.unlink(OWNER, "unlink-2", &fresh).await.unwrap();
    library.ask_about(OWNER, &fresh, "asked again").await;
    assert_eq!(linked().await, 0, "also when it had nothing to link");
}

#[tokio::test]
async fn spec_artstore_026_asking_about_anothers_artifact_links_nothing() {
    let library = library(true);
    library.kept().await;
    let theirs = library.chat(READER, "theirs").await;
    library.ask_about(READER, &theirs, "asked").await;
    assert!(library.store.in_chat(theirs).await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_artstore_013_erasing_an_owner_takes_artifacts_whose_chats_went_before() {
    let library = library(true);
    library.kept().await;
    let made = library.chat(READER, "made").await;
    library
        .publish(&made, &[(ARTIFACT_B, "Theirs.md", "text/markdown")])
        .await;
    library
        .service
        .delete_principal(&person(OWNER, "erase"))
        .await
        .unwrap();
    assert!(library.store.artifact(plan()).await.unwrap().is_none());
    assert_eq!(library.names(READER, ask(10)).await, ["Theirs.md"]);
}

#[tokio::test]
async fn spec_artstore_011_a_policy_that_cannot_answer_is_unavailable_and_not_missing() {
    let library = library(true);
    let made = library.chat(OWNER, "made").await;
    library.publish(&made, PLAN).await;
    library.shared.down.store(true, Ordering::SeqCst);
    let answer = library
        .artifacts
        .artifact_versions(
            &ArtifactReach::Artifact,
            &chat_person(READER, "read"),
            &plan(),
        )
        .await;
    assert!(matches!(answer, Err(ChatPortError::Unavailable)));
}

impl Library {
    async fn holds_owners<T>(
        &self,
        faults: &Faults<RecordsFault>,
        change: impl std::future::Future<Output = Result<T, ChatPortError>>,
    ) -> T {
        let mut change = Box::pin(change);
        let mut asked = 0;
        loop {
            let gate = Gate::default();
            faults.next(RecordsFault::Slow(gate.clone()));
            tokio::select! {
                done = &mut change => {
                    assert!(asked > 1, "the store was asked {asked} times");
                    let _ = tokio::join!(self.store.artifact(plan()), async { gate.open() });
                    return done.unwrap_or_else(|error| panic!("{error:?}"));
                }
                () = gate.reached() => {}
            }
            asked += 1;
            let moving = self.service.test_owner_moves_moving();
            let moved = tokio::time::timeout(std::time::Duration::from_millis(20), moving).await;
            assert!(moved.is_err(), "an owner moved before step {asked}");
            gate.open();
        }
    }
}

#[tokio::test]
async fn spec_artstore_012_no_owner_moves_during_a_change_by_the_artifacts_id() {
    let (library, faults) = faulty_library();
    let made = library.chat(OWNER, "made").await;
    let theirs = library.chat(READER, "theirs").await;
    library.publish(&made, PLAN).await;
    let by = ActionContext::new(OWNER, "panel", "link").unwrap();
    library
        .store
        .link(plan(), theirs.clone(), by, 8)
        .await
        .unwrap();
    library
        .holds_owners(&faults, library.comment(OWNER, "comment"))
        .await;
    library
        .holds_owners(&faults, library.unlink(READER, "unlink", &theirs))
        .await;
    library
        .holds_owners(&faults, library.link(OWNER, "link-2", &made))
        .await;
    library
        .holds_owners(&faults, library.remove(OWNER, "delete"))
        .await;
}

#[tokio::test]
async fn spec_artstore_026_a_message_waits_for_a_store_that_cannot_answer() {
    let (library, faults) = faulty_library();
    library.kept().await;
    let fresh = library.chat(OWNER, "fresh").await;
    faults.next(RecordsFault::Offline);
    let refused = library.try_ask_about(OWNER, &fresh, "asked").await;
    assert!(refused.unwrap_err().contains("Unavailable"));
    library.ask_about(OWNER, &fresh, "asked").await;
    let linked = library.store.in_chat(fresh).await.unwrap();
    assert_eq!(linked.len(), 1);
}
