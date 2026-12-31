use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::ports::{
    Asked, Asker, Change, ChangeProblem, Decides, DefinitionPolicyEvaluator, DefinitionStore, Done,
    Kept, Listed, Made, NewVersion, Page, PolicyUnavailable, Saved, StoreProblem,
};
use super::turns::TurnStore;
use crate::domain::{
    body_at, described, part, saying, text_digest, Agent, DefinitionId, Files, Kind, Look, Name,
    Owner, Part, Piece, Refusal, Runs, Says, SkillRef, Versions,
};

pub const MAX_DEFINITIONS: usize = 500;
pub const MAX_NOTE_CHARACTERS: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct By {
    pub who: String,
    pub request: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub pieces: Vec<Piece>,
    pub base: Option<u32>,
    pub says: Says,
    pub note: String,
    pub seen_latest: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub about: Listed,
    pub saved: Saved,
    pub description: String,
    pub runs: Option<Runs>,
    pub body_at: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRead {
    pub part: Part,
    pub bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileProblem {
    Version(ChangeProblem),
    NoSuchFile,
    NoSuchPlace,
}

pub struct Definitions {
    store: Arc<dyn DefinitionStore>,
    turns: Arc<dyn TurnStore>,
    policy: Arc<dyn DefinitionPolicyEvaluator>,
}

impl Definitions {
    pub fn new(
        store: Arc<dyn DefinitionStore>,
        turns: Arc<dyn TurnStore>,
        policy: Arc<dyn DefinitionPolicyEvaluator>,
    ) -> Arc<Self> {
        Arc::new(Self {
            store,
            turns,
            policy,
        })
    }

    pub(super) fn store(&self) -> &dyn DefinitionStore {
        self.store.as_ref()
    }

    pub(super) fn turn_store(&self) -> &dyn TurnStore {
        self.turns.as_ref()
    }

    pub async fn admits(&self, owner: &Owner, asker: &Asker) -> Result<bool, StoreProblem> {
        let decision = self.policy.may_use(owner, &asker.who, asker.admission);
        let decision = decision
            .map_err(|PolicyUnavailable| StoreProblem("the policy gave no answer".into()))?;
        self.store.decided(owner, asker, &decision).await?;
        Ok(decision.allowed)
    }

    pub async fn list(
        &self,
        owner: &Owner,
        kind: Kind,
        after: Option<&Name>,
        most: usize,
    ) -> Result<Page<Listed>, StoreProblem> {
        self.store.list(owner, kind, after, most).await
    }

    pub async fn read(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        version: Option<u32>,
    ) -> Result<Read, ChangeProblem> {
        let about = self.store.one(owner, id).await?;
        let about = about.ok_or(ChangeProblem::NotFound)?;
        let version = version.unwrap_or_else(|| about.versions.in_use());
        let saved = self.store.version(owner, id, version).await?;
        let saved = saved.ok_or(ChangeProblem::Refused(Refusal::NoSuchVersion))?;
        let damaged = |_| ChangeProblem::Unavailable("a kept agent or skill can't be read".into());
        let description = described(id, &saved.files).map_err(damaged)?;
        let runs = match id.kind {
            Kind::Agent => Some(Agent::of(&saved.files).map_err(damaged)?.runs()),
            Kind::Skill => None,
        };
        let main = saved.files.get(id.kind.file()).unwrap_or_default();
        Ok(Read {
            body_at: body_at(main),
            about,
            description,
            runs,
            saved,
        })
    }

    pub async fn read_file(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        version: u32,
        path: &str,
        from: usize,
        most_json_bytes: usize,
    ) -> Result<FileRead, FileProblem> {
        let stopped = FileProblem::Version;
        let saved = self.store.version(owner, id, version).await;
        let Some(saved) = saved.map_err(|why| stopped(why.into()))? else {
            let there = self.store.one(owner, id).await;
            let there = there.map_err(|why| stopped(why.into()))?.is_some();
            return Err(stopped(if there {
                ChangeProblem::Refused(Refusal::NoSuchVersion)
            } else {
                ChangeProblem::NotFound
            }));
        };
        let text = saved.files.get(path).ok_or(FileProblem::NoSuchFile)?;
        let part = part(text, from, most_json_bytes).ok_or(FileProblem::NoSuchPlace)?;
        Ok(FileRead {
            part,
            bytes: text.len(),
        })
    }

    pub async fn versions(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        before: Option<u32>,
        most: usize,
    ) -> Result<Page<Made>, ChangeProblem> {
        let page = self.store.versions(owner, id, before, most).await?;
        if page.rows.is_empty() && self.store.one(owner, id).await?.is_none() {
            return Err(ChangeProblem::NotFound);
        }
        Ok(page)
    }

    pub async fn save(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        by: &By,
        save: Save,
    ) -> Result<Done, ChangeProblem> {
        let Save {
            pieces,
            base,
            says,
            note,
            seen_latest,
        } = save;
        let before = match base {
            None => None,
            Some(version) => {
                let kept = self.store.version(owner, id, version).await?;
                Some(
                    kept.ok_or(ChangeProblem::Refused(Refusal::NoSuchVersion))?
                        .files,
                )
            }
        };
        let files = Files::joined(before.as_ref(), pieces);
        let files = files.and_then(|files| saying(id.kind, files, says));
        let files = files.map_err(ChangeProblem::Invalid)?;
        let digest = files.digest();
        let asked = said(&[&digest, &note, &seen_latest.to_string()]);
        let new = self.new_version(owner, id, files, note).await?;
        let decides = adding(new, seen_latest);
        self.store
            .change(owner, id, by, Asked::Save, asked, decides)
            .await
    }

    pub(super) async fn new_version(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        files: Files,
        note: String,
    ) -> Result<New, ChangeProblem> {
        let description = described(id, &files).map_err(ChangeProblem::Invalid)?;
        if id.kind == Kind::Agent {
            let agent = Agent::of(&files).map_err(ChangeProblem::Invalid)?;
            if !self.not_kept(owner, &agent.skills).await?.is_empty() {
                return Ok(Err(ChangeProblem::SkillNotFound));
            }
        }
        Ok(Ok(Box::new(NewVersion {
            description,
            digest: files.digest(),
            note,
            files,
        })))
    }

    pub async fn use_version(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        by: &By,
        version: u32,
        seen_in_use: u32,
    ) -> Result<Done, ChangeProblem> {
        let asked = said(&[&version.to_string(), &seen_in_use.to_string()]);
        let decides: Decides = Box::new(move |kept, _| {
            let kept = kept.ok_or(ChangeProblem::NotFound)?;
            let versions = kept.versions;
            let after = versions.used(version, seen_in_use);
            Ok(Change {
                after: after.map_err(ChangeProblem::Refused)?,
                look: kept.look.clone(),
                version,
                add: None,
            })
        });
        self.store
            .change(owner, id, by, Asked::Use, asked, decides)
            .await
    }

    pub async fn put_away(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        by: &By,
        archived: bool,
    ) -> Result<Done, ChangeProblem> {
        let asked = if archived {
            Asked::Archive
        } else {
            Asked::Restore
        };
        let decides: Decides = Box::new(move |kept, _| {
            let kept = kept.ok_or(ChangeProblem::NotFound)?;
            let versions = kept.versions;
            Ok(Change {
                after: versions.put_away(archived),
                look: kept.look.clone(),
                version: versions.in_use(),
                add: None,
            })
        });
        self.store
            .change(owner, id, by, asked, said(&[]), decides)
            .await
    }

    pub async fn set_look(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        by: &By,
        look: Look,
    ) -> Result<Done, ChangeProblem> {
        let asked = said(&[&look.written()]);
        let decides: Decides = Box::new(move |kept, _| {
            let versions = kept.ok_or(ChangeProblem::NotFound)?.versions;
            if versions.archived() {
                return Err(ChangeProblem::Refused(Refusal::Archived));
            }
            Ok(Change {
                after: versions,
                look: Some(look),
                version: versions.in_use(),
                add: None,
            })
        });
        self.store
            .change(owner, id, by, Asked::Look, asked, decides)
            .await
    }

    pub(super) async fn not_kept(
        &self,
        owner: &Owner,
        skills: &[SkillRef],
    ) -> Result<Vec<SkillRef>, StoreProblem> {
        let mut missing = Vec::new();
        for skill in skills {
            let id = DefinitionId {
                kind: Kind::Skill,
                name: skill.name.clone(),
            };
            let kept = self.store.one(owner, &id).await?;
            let there = kept.is_some_and(|kept| {
                skill
                    .version
                    .is_none_or(|version| kept.versions.has(version))
            });
            if !there {
                missing.push(skill.clone());
            }
        }
        Ok(missing)
    }
}

pub fn file_digests(files: &Files) -> impl Iterator<Item = (&str, usize, String)> {
    files
        .iter()
        .map(|(path, text)| (path, text.len(), text_digest(text)))
}

pub(super) type New = Result<Box<NewVersion>, ChangeProblem>;

pub(super) fn adding(new: New, seen_latest: u32) -> Decides {
    Box::new(move |kept: Option<&Kept>, count| {
        let new = new?;
        let Some(kept) = kept else {
            return began(seen_latest, count, new);
        };
        let versions = kept.versions;
        let look = kept.look.clone();
        let same = kept.latest_digest == new.digest;
        let after = match versions.added(seen_latest) {
            Ok(_) | Err(Refusal::Full) if same => {
                return Ok(Change {
                    after: versions,
                    look,
                    version: versions.latest(),
                    add: None,
                });
            }
            after => after.map_err(ChangeProblem::Refused)?,
        };
        Ok(Change {
            after,
            look,
            version: after.latest(),
            add: Some(new),
        })
    })
}

fn began(seen_latest: u32, count: usize, new: Box<NewVersion>) -> Result<Change, ChangeProblem> {
    if seen_latest != 0 {
        return Err(ChangeProblem::NotFound);
    }
    if count >= MAX_DEFINITIONS {
        return Err(ChangeProblem::TooManyDefinitions);
    }
    Ok(Change {
        after: Versions::first(),
        look: None,
        version: 1,
        add: Some(new),
    })
}

pub(super) fn said(parts: &[&str]) -> String {
    let digest = Sha256::digest(serde_json::json!(parts).to_string());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
