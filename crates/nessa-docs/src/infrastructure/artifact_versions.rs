use crate::application::{DocVersions, NewVersion, NewestVersion, VersionRefusal, VersionsLeft};
use crate::domain::{Author, AuthorKind, DocId, NoRoom, ThreadId};
use async_trait::async_trait;
use nessa_artifacts::application::{
    Artifact, ArtifactStore, ArtifactStoreError, ArtifactWrite, RecordsError, VersionAsk,
    VersionDraft, WriteRequest, WriteTarget,
};
use nessa_artifacts::domain::{CommentAuthor, CommentId, Refusal, WholeWriter};
use nessa_docs_core::admission::is_live_document;
use nessa_docs_core::version_ledger::VersionBy;
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::application::agent_execution::sessions::{
    ArtifactId, ArtifactReplacement, ArtifactSource,
};
use nessa_sdk::domain::agent_execution::{executions::ExecutionId, leases::LeaseId};

#[derive(Clone)]
pub struct ArtifactVersions {
    store: ArtifactStore,
}

impl ArtifactVersions {
    pub fn new(store: ArtifactStore) -> Self {
        Self { store }
    }

    async fn artifact(&self, doc: &DocId) -> Result<Artifact, VersionRefusal> {
        let artifact = self.store.artifact(artifact_id(doc)?).await;
        let artifact = artifact.map_err(|error| refused(doc, error))?;
        let artifact = artifact.ok_or(VersionRefusal::Gone)?;
        if !is_live_document(artifact.newest.file.media_type().as_str()) {
            return Err(VersionRefusal::NotADocument);
        }
        Ok(artifact)
    }

    async fn ask(
        &self,
        doc: &DocId,
        version: &NewVersion,
        author: &Author,
    ) -> Result<VersionAsk, VersionRefusal> {
        Ok(match version.by {
            VersionBy::Typing => VersionAsk::Whole {
                base: version.base,
                by: WholeWriter::Person,
                replaced: None,
            },
            VersionBy::Edit => VersionAsk::Patch {
                from: version.base,
                comment: version
                    .thread
                    .as_ref()
                    .and_then(comment)
                    .map(CommentId::as_artifact_id),
            },
            VersionBy::Replacement => {
                let before = self.newest(doc).await?.text;
                let new = version.text.as_bytes();
                VersionAsk::Whole {
                    base: version.base,
                    by: match author.kind {
                        AuthorKind::Agent { .. } => WholeWriter::Agent,
                        AuthorKind::Person | AuthorKind::Outside => WholeWriter::Person,
                    },
                    replaced: Some(ArtifactReplacement::between(before.as_bytes(), new)),
                }
            }
        })
    }
}

fn comment(thread: &ThreadId) -> Option<CommentId> {
    CommentId::parse(thread.as_str()).ok()
}

fn artifact_id(doc: &DocId) -> Result<ArtifactId, VersionRefusal> {
    ArtifactId::parse(doc.as_str()).map_err(|_| VersionRefusal::Gone)
}

fn refused(doc: &DocId, error: ArtifactStoreError) -> VersionRefusal {
    let refusal = match &error {
        ArtifactStoreError::NotFound => VersionRefusal::Gone,
        ArtifactStoreError::Records(RecordsError::Refused(refusal)) => match refusal {
            Refusal::NotFound => VersionRefusal::Gone,
            Refusal::Stale | Refusal::Moved => VersionRefusal::MovedOn,
            Refusal::NotADocument | Refusal::ReplaceRequired => VersionRefusal::NotADocument,
            Refusal::VersionCap => VersionRefusal::NoRoom(NoRoom::Versions),
            Refusal::Quota | Refusal::OwnerFull => VersionRefusal::NoRoom(NoRoom::Storage),
            Refusal::ChatGone
            | Refusal::CommentGone
            | Refusal::RequestConflict
            | Refusal::LinksFull
            | Refusal::FolderGone
            | Refusal::FolderLoop
            | Refusal::FoldersFull
            | Refusal::OtherOwner
            | Refusal::KindChanged => VersionRefusal::Unavailable,
        },
        ArtifactStoreError::Size
        | ArtifactStoreError::Records(_)
        | ArtifactStoreError::Bytes(_) => VersionRefusal::Unavailable,
    };
    if refusal == VersionRefusal::Unavailable {
        tracing::warn!(%doc, %error, "the artifact store did not take or give a version");
    }
    refusal
}

fn unreadable<E: std::fmt::Display>(doc: &DocId) -> impl FnOnce(E) -> VersionRefusal + '_ {
    move |error| {
        tracing::error!(%doc, %error, "a live document's author cannot be recorded");
        VersionRefusal::Unavailable
    }
}

fn source(doc: &DocId, author: &Author) -> Result<ArtifactSource, VersionRefusal> {
    let AuthorKind::Agent { lease, turn } = &author.kind else {
        return Ok(match CommentAuthor::app_on(&author.surface) {
            Some(app) => ArtifactSource::App { app },
            None => ArtifactSource::Person,
        });
    };
    let turn = turn.as_deref().map(ExecutionId::new).transpose();
    Ok(ArtifactSource::Lease {
        lease: LeaseId::new(lease.as_str()).map_err(unreadable(doc))?,
        turn: turn.map_err(unreadable(doc))?,
    })
}

#[async_trait]
impl DocVersions for ArtifactVersions {
    async fn newest(&self, doc: &DocId) -> Result<NewestVersion, VersionRefusal> {
        let Artifact { id, newest, .. } = self.artifact(doc).await?;
        let size = usize::try_from(newest.file.size()).map_err(|_| VersionRefusal::NotADocument)?;
        let read = self.store.read(id, newest.number, 0, size).await;
        let (_, bytes) = read.map_err(|error| refused(doc, error))?;
        if bytes.len() != size {
            tracing::error!(%doc, version = newest.number, "a version's bytes are cut short");
            return Err(VersionRefusal::Unavailable);
        }
        Ok(NewestVersion {
            version: newest.number,
            text: String::from_utf8(bytes).map_err(|_| VersionRefusal::NotADocument)?,
        })
    }

    async fn left(&self, doc: &DocId) -> Result<VersionsLeft, VersionRefusal> {
        let left = self.store.room_left(artifact_id(doc)?, None).await;
        let left = left.map_err(|error| refused(doc, error))?;
        let left = left.ok_or(VersionRefusal::Gone)?;
        Ok(VersionsLeft {
            versions: left.versions,
            bytes: left.bytes,
        })
    }

    async fn has_thread(&self, doc: &DocId, thread: &ThreadId) -> Result<bool, VersionRefusal> {
        let Some(thread) = comment(thread) else {
            return Ok(false);
        };
        let held = self.store.holds_thread(artifact_id(doc)?, thread).await;
        held.map_err(|error| refused(doc, error))
    }

    async fn record(&self, doc: &DocId, version: NewVersion) -> Result<u32, VersionRefusal> {
        let Artifact { id, newest, .. } = self.artifact(doc).await?;
        let request = format!("live-doc/{}", version.seq);
        let content = version.text.as_ref();
        let latest = |found: fn(&Author) -> bool| version.contributors.iter().rfind(|a| found(a));
        let author = match version.by {
            VersionBy::Typing => latest(|author| author.kind == AuthorKind::Person),
            VersionBy::Edit | VersionBy::Replacement => None,
        };
        let Some(author) = author.or(version.contributors.last()) else {
            tracing::error!(%doc, seq = version.seq, "a version of a live document has no author");
            return Err(VersionRefusal::Unavailable);
        };
        let actor = |author: &Author| {
            ActionContext::new(author.person.as_str(), author.surface.as_str(), &*request)
                .map_err(unreadable(doc))
        };
        let write = ArtifactWrite {
            target: WriteTarget::Artifact { id, chat: None },
            ask: self.ask(doc, &version, author).await?,
            request: WriteRequest::new(request.as_str(), content.as_bytes()),
            version: VersionDraft {
                media_type: newest.file.media_type().clone(),
                source: source(doc, author)?,
                author: actor(author)?,
                contributors: version
                    .contributors
                    .iter()
                    .map(actor)
                    .collect::<Result<_, _>>()?,
                recorded_at_ms: version.at_ms,
            },
        };
        let written = self.store.write(content.into(), write).await;
        Ok(written.map_err(|error| refused(doc, error))?.version)
    }
}
