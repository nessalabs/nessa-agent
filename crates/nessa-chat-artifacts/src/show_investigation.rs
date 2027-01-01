use crate::artifacts::{write_request, ChatAgentSource};
use crate::investigation::{
    Broken, EvidenceKind, Found, Given, Investigation, LookedUp, MAX_INVESTIGATION_BYTES,
};
use crate::publish_file::{fresh_id, PublishFileError, MAX_DOCUMENT_BYTES};
use crate::ChatArtifacts;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_artifacts::{
    application::{
        Artifact, ArtifactWrite, RequestScope, VersionAsk, VersionDraft, WriteTarget, WritingChat,
        Written,
    },
    domain::{investigation::search, WholeWriter},
};
use nessa_chat_ports::{
    artifact_kind, ArtifactKind, ChatFolder, ChatPortError, FolderFileRefusal,
    INVESTIGATION_MEDIA_TYPE, INVESTIGATION_SUFFIX,
};
use std::collections::BTreeMap;
use std::time::Duration;

pub const MAX_FILES_LOOKED_UP: usize = 16;
pub const INVESTIGATION_READ: Duration = Duration::from_secs(2 * 60);

#[derive(Clone, Debug)]
pub enum InvestigationTarget {
    Start { name: String },
    Update { artifact: ArtifactId },
}

#[derive(Debug)]
pub enum InvestigationError {
    Broken(Broken),
    LookUp { error: PublishFileError, at: String },
    NotAnInvestigation,
    NameTaken(ArtifactId),
    Publish(PublishFileError),
}

impl InvestigationError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Broken(broken) => broken.code,
            Self::LookUp { error, .. } | Self::Publish(error) => error.code(),
            Self::NotAnInvestigation => "not_an_investigation",
            Self::NameTaken(_) => "name_taken",
        }
    }

    pub fn at(&self) -> Option<&str> {
        match self {
            Self::Broken(Broken { at, .. }) | Self::LookUp { at, .. } => Some(at),
            _ => None,
        }
    }

    pub fn taken_by(&self) -> Option<ArtifactId> {
        match self {
            Self::NameTaken(artifact) => Some(*artifact),
            _ => None,
        }
    }
}

impl From<PublishFileError> for InvestigationError {
    fn from(error: PublishFileError) -> Self {
        Self::Publish(error)
    }
}

impl From<ChatPortError> for InvestigationError {
    fn from(error: ChatPortError) -> Self {
        Self::Publish(PublishFileError::of_port(error))
    }
}

impl From<Broken> for InvestigationError {
    fn from(broken: Broken) -> Self {
        Self::Broken(broken)
    }
}

enum Place {
    New(ArtifactName),
    Over(Box<Artifact>),
}

fn broken(code: &'static str, at: &str) -> InvestigationError {
    InvestigationError::Broken(Broken {
        code,
        at: at.to_owned(),
    })
}

fn is_gone(error: &PublishFileError) -> bool {
    matches!(
        error,
        PublishFileError::Elsewhere
            | PublishFileError::NoFolder
            | PublishFileError::Folder(FolderFileRefusal::NotFound)
    )
}

fn named(name: &str) -> Result<ArtifactName, InvestigationError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(broken("empty_text", "name"));
    }
    ArtifactName::new(format!("{name}{INVESTIGATION_SUFFIX}"))
        .map_err(|_| InvestigationError::Publish(PublishFileError::InvalidName))
}

impl ChatArtifacts {
    pub async fn show_investigation(
        &self,
        source: ChatAgentSource,
        target: InvestigationTarget,
        given: Given,
        asked: &serde_json::Value,
    ) -> Result<Written, InvestigationError> {
        if !self.facts().is_running(&source.conversation).await {
            return Err(PublishFileError::LeaseEnded.into());
        }
        let author = Self::agent_actor(&source)?;
        let request = write_request(
            &source.caller.action_id,
            &serde_json::json!(["investigation", asked]),
        )?;
        let store = self.artifacts()?;
        let _slot = self.lock_publish(&source.conversation).await;
        let answered = store
            .answered(
                RequestScope::Chat(source.conversation.clone()),
                author.clone(),
                request.clone(),
            )
            .await
            .map_err(PublishFileError::of_store)?;
        if let Some(written) = answered {
            return Ok(written);
        }
        let folder = match self.facts().folder(&source.conversation).await? {
            ChatFolder::Folder(folder) => Some(folder),
            ChatFolder::Elsewhere | ChatFolder::Missing => None,
        };
        let (place, kept) = match target {
            InvestigationTarget::Start { name } => {
                let name = named(&name)?;
                self.name_is_free(&source, &name).await?;
                let question = given
                    .question
                    .clone()
                    .ok_or_else(|| broken("question_needed", "question"))?;
                (Place::New(name), Investigation::asked(question))
            }
            InvestigationTarget::Update { artifact } => {
                let listed = self.linked_artifact(&source.conversation, artifact).await?;
                let kept = self.kept_investigation(&listed).await?;
                (Place::Over(Box::new(listed)), kept)
            }
        };
        let mut next = kept.with(given, folder.as_deref())?;
        self.look_up(&source, &mut next).await?;
        let content = serde_json::to_vec(&next).map_err(|_| PublishFileError::Unavailable)?;
        if content.len() > MAX_INVESTIGATION_BYTES {
            return Err(broken("investigation_too_large", "claims"));
        }
        let fresh = fresh_id().ok_or(PublishFileError::Unavailable)?;
        let project = self.project_of_chat(&source.conversation).await?;
        let conversation = source.conversation.clone();
        let version = VersionDraft {
            media_type: MediaType::parse(INVESTIGATION_MEDIA_TYPE)
                .map_err(|_| PublishFileError::Unavailable)?,
            source: Self::agent_source(&source),
            author,
            contributors: Vec::new(),
            recorded_at_ms: self.facts().now_ms(),
        };
        let written = self
            .write_under_lease(&source, content, move |owner| {
                let (target, ask) = match place {
                    Place::Over(listed) => (
                        WriteTarget::Artifact {
                            id: listed.id,
                            chat: Some(WritingChat {
                                conversation,
                                owner: owner.owner,
                            }),
                        },
                        VersionAsk::Whole {
                            base: listed.newest.number,
                            by: WholeWriter::Agent,
                            replaced: None,
                        },
                    ),
                    Place::New(name) => (
                        WriteTarget::Named {
                            conversation,
                            owner,
                            name,
                            fresh,
                            project,
                        },
                        VersionAsk::Publish,
                    ),
                };
                ArtifactWrite {
                    target,
                    ask,
                    request: Some(request),
                    version,
                }
            })
            .await?;
        Ok(written)
    }

    async fn name_is_free(
        &self,
        source: &ChatAgentSource,
        name: &ArtifactName,
    ) -> Result<(), InvestigationError> {
        let linked = self.linked(&source.conversation).await?;
        match linked.iter().find(|entry| &entry.artifact.name == name) {
            Some(taken) => Err(InvestigationError::NameTaken(taken.artifact.id)),
            None => Ok(()),
        }
    }

    async fn kept_investigation(
        &self,
        listed: &Artifact,
    ) -> Result<Investigation, InvestigationError> {
        let kind = artifact_kind(listed.newest.file.media_type().as_str());
        if kind != ArtifactKind::Investigation {
            return Err(InvestigationError::NotAnInvestigation);
        }
        let bytes = self.document_bytes(listed.id, listed.newest.number).await?;
        Investigation::read(&bytes).ok_or(InvestigationError::NotAnInvestigation)
    }

    async fn look_up(
        &self,
        source: &ChatAgentSource,
        next: &mut Investigation,
    ) -> Result<(), InvestigationError> {
        let mut waiting: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        for (index, (at, evidence)) in next.evidence().enumerate() {
            if let (true, Some(path)) = (evidence.is_waiting(), &evidence.path) {
                waiting.entry(path.clone()).or_default().push((index, at));
            }
        }
        if waiting.is_empty() {
            return Ok(());
        }
        if waiting.len() > MAX_FILES_LOOKED_UP {
            return Err(broken("too_many_files", "claims"));
        }
        let _room = self
            .reading_room()
            .ok_or(InvestigationError::Publish(PublishFileError::Busy))?;
        let mut evidence: Vec<_> = next.evidence_mut().collect();
        let reading = async {
            for (path, places) in waiting {
                let read = self.read_folder_file(source, &path, MAX_DOCUMENT_BYTES);
                let bytes = match read.await {
                    Ok(bytes) => bytes,
                    Err(PublishFileError::Folder(FolderFileRefusal::Empty)) => Vec::new(),
                    Err(error) => {
                        let gone = is_gone(&error);
                        let lost = places
                            .into_iter()
                            .find(|(index, _)| !gone || !evidence[*index].keep_what_was_found());
                        match lost {
                            Some((_, at)) => return Err(InvestigationError::LookUp { error, at }),
                            None => continue,
                        }
                    }
                };
                if bytes.contains(&0) {
                    let at = places.first().map_or("", |(_, at)| at);
                    return Err(broken("not_text", at));
                }
                let asked: Vec<String> = places
                    .iter()
                    .map(|(index, _)| evidence[*index].text.clone())
                    .collect();
                let searched = tokio::task::spawn_blocking(move || {
                    let text = String::from_utf8_lossy(&bytes);
                    asked
                        .iter()
                        .map(|words| search(&text, words))
                        .collect::<Vec<_>>()
                })
                .await
                .map_err(|_| PublishFileError::Unavailable)?;
                for ((index, at), searched) in places.into_iter().zip(searched) {
                    let found = searched.found.map(Found::from);
                    match (evidence[index].kind, &found) {
                        (EvidenceKind::Quote, None) => {
                            if evidence[index].keep_what_was_found() {
                                continue;
                            }
                            return Err(broken("quote_not_found", &at));
                        }
                        (EvidenceKind::Absent, Some(found)) => {
                            let at = format!("{at} (line {} of {path})", found.line);
                            return Err(broken("not_absent", &at));
                        }
                        _ => {}
                    }
                    evidence[index].settle(LookedUp {
                        lines: searched.lines,
                        found,
                    });
                }
            }
            Ok(())
        };
        nessa_timer::clock::timeout(INVESTIGATION_READ, reading)
            .await
            .map_err(|_| PublishFileError::TimedOut)?
    }
}
