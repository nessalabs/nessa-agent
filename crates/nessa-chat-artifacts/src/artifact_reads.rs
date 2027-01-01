use crate::artifacts::ChatAgentSource;
use crate::publish_file::{PublishFileError, MAX_DOCUMENT_BYTES};
use crate::ChatArtifacts;
use nessa_agent_ports::agent_execution::sessions::{is_document, ArtifactId};
use nessa_chat_ports::{artifact_kind, ArtifactKind};
use std::cmp::Reverse;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactText {
    pub artifact: ArtifactId,
    pub version: u32,
    pub newest: u32,
    pub name: String,
    pub media_type: String,
    pub text: String,
}

#[derive(Debug)]
pub enum ReadArtifactError {
    Publish(PublishFileError),
    TooLarge,
    NotText,
}

impl ReadArtifactError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Publish(error) => error.code(),
            Self::TooLarge => "too_large",
            Self::NotText => "not_text",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRow {
    pub artifact: ArtifactId,
    pub name: String,
    pub media_type: String,
    pub newest: u32,
    pub recorded_at_ms: u64,
    pub open_threads: u32,
}

impl ArtifactRow {
    fn key(&self) -> (Reverse<u64>, String) {
        (Reverse(self.recorded_at_ms), self.artifact.to_string())
    }

    pub fn cursor(&self) -> String {
        format!("{}.{}", self.recorded_at_ms, self.artifact)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactsPage {
    pub rows: Vec<ArtifactRow>,
    pub next: Option<String>,
}

impl ArtifactsPage {
    pub const MAX_ROWS: usize = 256;
    pub const MAX_CURSOR_BYTES: usize = 21 + ArtifactId::TEXT_BYTES;

    pub fn read_cursor(cursor: &str) -> Option<(u64, ArtifactId)> {
        let (at, artifact) = cursor.split_once('.')?;
        if at.is_empty() || !at.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        Some((at.parse().ok()?, ArtifactId::read(artifact)?))
    }
}

impl ChatArtifacts {
    pub async fn agent_list_artifacts(
        &self,
        source: &ChatAgentSource,
        after: Option<(u64, ArtifactId)>,
    ) -> Result<ArtifactsPage, ReadArtifactError> {
        let publish = |error| ReadArtifactError::Publish(PublishFileError::of_port(error));
        if !self.facts().is_running(&source.conversation).await {
            return Err(ReadArtifactError::Publish(PublishFileError::LeaseEnded));
        }
        let linked = self.linked(&source.conversation).await.map_err(publish)?;
        let open = match self.artifact_store() {
            Some(store) => store
                .open_threads(source.conversation.clone())
                .await
                .map_err(|error| ReadArtifactError::Publish(PublishFileError::of_store(error)))?,
            None => Default::default(),
        };
        let mut rows: Vec<ArtifactRow> = linked
            .into_iter()
            .map(|linked| {
                let artifact = linked.artifact;
                ArtifactRow {
                    artifact: artifact.id,
                    name: artifact.name.as_str().to_owned(),
                    media_type: artifact.newest.file.media_type().as_str().to_owned(),
                    newest: artifact.newest.number,
                    recorded_at_ms: artifact.newest.recorded_at_ms,
                    open_threads: open.get(&artifact.id).copied().unwrap_or(0),
                }
            })
            .collect();
        rows.sort_by_key(ArtifactRow::key);
        if let Some((at, artifact)) = after {
            let cut = (Reverse(at), artifact.to_string());
            rows.retain(|row| row.key() > cut);
        }
        let next = (rows.len() > ArtifactsPage::MAX_ROWS)
            .then(|| rows[ArtifactsPage::MAX_ROWS - 1].cursor());
        rows.truncate(ArtifactsPage::MAX_ROWS);
        Ok(ArtifactsPage { rows, next })
    }

    pub async fn agent_read_artifact(
        &self,
        source: &ChatAgentSource,
        artifact: ArtifactId,
        version: Option<u32>,
    ) -> Result<ArtifactText, ReadArtifactError> {
        let publish = |error| ReadArtifactError::Publish(PublishFileError::of_port(error));
        if !self.facts().is_running(&source.conversation).await {
            return Err(ReadArtifactError::Publish(PublishFileError::LeaseEnded));
        }
        let listed = self
            .linked_artifact(&source.conversation, artifact)
            .await
            .map_err(publish)?;
        let asked = version.unwrap_or(listed.newest.number);
        let store = self.artifacts().map_err(publish)?;
        let target = if asked == listed.newest.number {
            listed.newest.clone()
        } else {
            store
                .version(artifact, asked)
                .await
                .map_err(|error| ReadArtifactError::Publish(PublishFileError::of_store(error)))?
                .ok_or(ReadArtifactError::Publish(PublishFileError::NotFound))?
        };
        let media = target.file.media_type();
        let is_investigation = artifact_kind(media.as_str()) == ArtifactKind::Investigation;
        if !is_document(media) && !is_investigation {
            return Err(ReadArtifactError::Publish(PublishFileError::NotADocument));
        }
        if target.file.size() > MAX_DOCUMENT_BYTES as u64 {
            return Err(ReadArtifactError::TooLarge);
        }
        let (read, bytes) = store
            .read(artifact, asked, 0, MAX_DOCUMENT_BYTES)
            .await
            .map_err(|error| ReadArtifactError::Publish(PublishFileError::of_store(error)))?;
        let text = String::from_utf8(bytes).map_err(|_| ReadArtifactError::NotText)?;
        Ok(ArtifactText {
            artifact,
            version: read.number,
            newest: listed.newest.number.max(read.number),
            name: listed.name.as_str().to_owned(),
            media_type: read.file.media_type().as_str().to_owned(),
            text,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use nessa_agent_domain::{
        agent_execution::{executions::ExecutionId, leases::LeaseId},
        common::value_objects::MediaType,
    };
    use nessa_agent_ports::agent_execution::{
        permissions::ActionContext,
        sessions::{ArtifactName, ArtifactSource, LeaseWrite},
    };
    use nessa_artifacts::{
        application::{
            ArtifactBytes, ArtifactOwner, ArtifactStore, ArtifactWrite, BytesError, ListedBlob,
            VersionAsk, VersionDraft, WriteTarget,
        },
        domain::{BlobName, WholeWriter},
        infrastructure::{MemoryBytes, MemoryRecords},
    };
    use nessa_auth_core::{OrganizationId, Owner, PrincipalId};
    use nessa_auth_ports::domain::AppNamespace;
    use nessa_chat_ports::{
        ChatAdmission, ChatArtifactAction, ChatCaller, ChatFacts, ChatFolder, ChatLibraryDecision,
        ChatOwner, ChatOwnersSteady, ChatPortError, LeaseWriteWork, WritingApp,
    };
    use nessa_conversation_core::ConversationId;
    use nessa_types::app_identity::ExtensionAppId;
    use std::any::Any;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio::sync::RwLock;

    struct CountingBytes {
        inner: MemoryBytes,
        reads: AtomicUsize,
    }

    impl CountingBytes {
        fn new() -> Self {
            Self {
                inner: MemoryBytes::default(),
                reads: AtomicUsize::new(0),
            }
        }

        fn reads(&self) -> usize {
            self.reads.load(Ordering::SeqCst)
        }
    }

    #[async_trait]
    impl ArtifactBytes for CountingBytes {
        async fn put(&self, blob: BlobName, bytes: Vec<u8>) -> Result<(), BytesError> {
            self.inner.put(blob, bytes).await
        }

        async fn read(
            &self,
            blob: BlobName,
            offset: u64,
            max_bytes: usize,
        ) -> Result<Vec<u8>, BytesError> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            self.inner.read(blob, offset, max_bytes).await
        }

        async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
            self.inner.remove(blob).await
        }

        async fn list(&self) -> Result<Vec<ListedBlob>, BytesError> {
            self.inner.list().await
        }
    }

    struct RunningFacts {
        admission: Arc<RwLock<()>>,
        owner_moves: Arc<RwLock<()>>,
    }

    impl RunningFacts {
        fn new() -> Self {
            Self {
                admission: Arc::new(RwLock::new(())),
                owner_moves: Arc::new(RwLock::new(())),
            }
        }
    }

    #[async_trait]
    impl ChatFacts for RunningFacts {
        async fn admit(&self) -> Result<ChatAdmission, ChatPortError> {
            Ok(ChatAdmission::new(
                self.admission.clone().read_owned().await,
            ))
        }

        async fn owners_steady(&self) -> ChatOwnersSteady {
            ChatOwnersSteady::new(self.owner_moves.clone().read_owned().await)
        }

        async fn retired(&self) {}

        fn is_retiring(&self) -> bool {
            false
        }

        fn now_ms(&self) -> u64 {
            1_000
        }

        fn notify_changed(&self, _conversation: &ConversationId) {}

        async fn is_running(&self, _conversation: &ConversationId) -> bool {
            true
        }

        async fn while_lease_writes(
            &self,
            _conversation: &ConversationId,
            _lease: &LeaseWrite,
            _work: LeaseWriteWork,
        ) -> Result<Box<dyn Any + Send>, ChatPortError> {
            Err(ChatPortError::LeaseEnded)
        }

        async fn folder(
            &self,
            _conversation: &ConversationId,
        ) -> Result<ChatFolder, ChatPortError> {
            Ok(ChatFolder::Missing)
        }

        async fn conversation_owner(
            &self,
            _conversation: &ConversationId,
        ) -> Result<Option<ChatOwner>, ChatPortError> {
            Ok(None)
        }

        async fn admit_chat(
            &self,
            _action: ChatArtifactAction,
            _conversation: &ConversationId,
            _caller: &ChatCaller,
            _use_answerer: bool,
        ) -> Result<ChatOwner, ChatPortError> {
            Err(ChatPortError::NotFound)
        }

        fn may_on_artifact(
            &self,
            _action: ChatArtifactAction,
            _caller: &ChatCaller,
            _caller_app: Option<&ExtensionAppId>,
            _owner: &Owner,
            _owner_app: Option<&ExtensionAppId>,
        ) -> Result<bool, ChatPortError> {
            Ok(true)
        }

        fn may_in_library(
            &self,
            _action: ChatArtifactAction,
            _caller: &ChatCaller,
            _owner: &Owner,
        ) -> Result<bool, ChatPortError> {
            Ok(true)
        }

        async fn library_conversations(
            &self,
            _caller: &ChatCaller,
            _conversations: Vec<ConversationId>,
        ) -> Result<HashMap<ConversationId, ChatLibraryDecision>, ChatPortError> {
            Ok(HashMap::new())
        }

        async fn project_owner(
            &self,
            _caller: &ChatCaller,
            _project_id: &str,
        ) -> Result<Option<Owner>, ChatPortError> {
            Ok(None)
        }

        async fn listed_projects(
            &self,
            _conversations: Vec<ConversationId>,
        ) -> Result<HashMap<ConversationId, String>, ChatPortError> {
            Ok(HashMap::new())
        }

        fn writing_app(&self, _caller: &ChatCaller) -> Result<Option<WritingApp>, ChatPortError> {
            Ok(None)
        }
    }

    fn test_source(conversation: ConversationId) -> ChatAgentSource {
        let org = OrganizationId::new("org-1").expect("org");
        let principal = PrincipalId::new("person-1").expect("principal");
        ChatAgentSource {
            caller: ChatCaller {
                organization_id: org,
                principal_id: principal.clone(),
                surface_id: "desktop".to_owned(),
                action_id: "read".to_owned(),
                person: None,
            },
            conversation,
            execution: ExecutionId::new("exec-1").expect("execution"),
            lease: LeaseId::new("lease-1").expect("lease"),
            asked_of: principal,
        }
    }

    fn test_owner() -> ArtifactOwner {
        ArtifactOwner {
            owner: Owner::person(
                OrganizationId::new("org-1").expect("org"),
                PrincipalId::new("person-1").expect("principal"),
            ),
            app: AppNamespace::DEFAULT,
        }
    }

    fn test_version_draft(media_type: &str) -> VersionDraft {
        VersionDraft {
            media_type: MediaType::parse(media_type).expect("media type"),
            source: ArtifactSource::Person,
            author: ActionContext::new("person-1", "desktop", "publish").expect("author"),
            contributors: Vec::new(),
            recorded_at_ms: 1_000,
        }
    }

    async fn setup() -> (
        ChatArtifacts,
        ArtifactStore,
        Arc<CountingBytes>,
        ConversationId,
    ) {
        let bytes = Arc::new(CountingBytes::new());
        let store = ArtifactStore::new(Arc::new(MemoryRecords::default()), bytes.clone());
        let artifacts = ChatArtifacts::new(Arc::new(RunningFacts::new()));
        artifacts.bind_artifacts(store.clone(), [7u8; 16]);
        let conversation =
            ConversationId::new("00000000-0000-4000-8000-000000000001").expect("conversation");
        (artifacts, store, bytes, conversation)
    }

    #[tokio::test]
    async fn agent_read_rejects_non_document_and_oversized_without_reading_blob_bytes() {
        let (artifacts, store, bytes, conversation) = setup().await;
        let source = test_source(conversation.clone());

        let image_id = ArtifactId::from_bytes([1u8; 16]);
        store
            .write(
                vec![0x89, b'P', b'N', b'G'],
                ArtifactWrite {
                    target: WriteTarget::Named {
                        conversation: conversation.clone(),
                        owner: test_owner(),
                        name: ArtifactName::new("photo.png").expect("name"),
                        fresh: image_id,
                        project: None,
                    },
                    ask: VersionAsk::Publish,
                    request: None,
                    version: test_version_draft("image/png"),
                },
            )
            .await
            .expect("write image");

        let err = artifacts
            .agent_read_artifact(&source, image_id, None)
            .await
            .expect_err("non-document rejected");
        assert_eq!(err.code(), "not_a_document");
        assert_eq!(bytes.reads(), 0);

        let large_id = ArtifactId::from_bytes([2u8; 16]);
        store
            .write(
                vec![b'a'; MAX_DOCUMENT_BYTES + 1],
                ArtifactWrite {
                    target: WriteTarget::Named {
                        conversation: conversation.clone(),
                        owner: test_owner(),
                        name: ArtifactName::new("huge.md").expect("name"),
                        fresh: large_id,
                        project: None,
                    },
                    ask: VersionAsk::Publish,
                    request: None,
                    version: test_version_draft("text/markdown"),
                },
            )
            .await
            .expect("write oversized doc");

        let err = artifacts
            .agent_read_artifact(&source, large_id, None)
            .await
            .expect_err("oversized rejected");
        assert_eq!(err.code(), "too_large");
        assert_eq!(bytes.reads(), 0);

        store
            .write(
                b"small v2".to_vec(),
                ArtifactWrite {
                    target: WriteTarget::Named {
                        conversation: conversation.clone(),
                        owner: test_owner(),
                        name: ArtifactName::new("huge.md").expect("name"),
                        fresh: large_id,
                        project: None,
                    },
                    ask: VersionAsk::Whole {
                        base: 1,
                        by: WholeWriter::Person,
                        replaced: None,
                    },
                    request: None,
                    version: test_version_draft("text/markdown"),
                },
            )
            .await
            .expect("write small v2");

        let err = artifacts
            .agent_read_artifact(&source, large_id, Some(1))
            .await
            .expect_err("older oversized version rejected");
        assert_eq!(err.code(), "too_large");
        assert_eq!(bytes.reads(), 0);

        let err = artifacts
            .agent_read_artifact(&source, large_id, Some(99))
            .await
            .expect_err("missing version rejected");
        assert_eq!(err.code(), "artifact_not_found");
        assert_eq!(bytes.reads(), 0);

        let read = artifacts
            .agent_read_artifact(&source, large_id, Some(2))
            .await
            .expect("small v2 readable");
        assert_eq!(read.text, "small v2");
        assert_eq!(read.version, 2);
        assert_eq!(bytes.reads(), 1);
    }
}
