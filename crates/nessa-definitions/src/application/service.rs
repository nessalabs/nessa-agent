use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::ports::{
    Asked, Asker, Change, ChangeProblem, Decides, DefinitionPolicyEvaluator, DefinitionStore, Done,
    Kept, Listed, Made, NewVersion, Page, PolicyUnavailable, Saved, StoreProblem,
};
use super::turns::TurnStore;
use crate::domain::{described, Agent, DefinitionId, Files, Kind, Name, Owner, Refusal, Versions};

pub const MAX_DEFINITIONS: usize = 500;
pub const MAX_NOTE_CHARACTERS: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct By {
    pub who: String,
    pub request: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub files: Files,
    pub note: String,
    pub seen_latest: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub about: Listed,
    pub saved: Saved,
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
        Ok(Read { about, saved })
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
        let description = described(id, &save.files).map_err(ChangeProblem::Invalid)?;
        let skills_there = match id.kind {
            Kind::Agent => self.its_skills_exist(owner, &save.files).await?,
            Kind::Skill => true,
        };
        let Save {
            files,
            note,
            seen_latest,
        } = save;
        let digest = files.digest();
        let asked = said(&[&digest, &note, &seen_latest.to_string()]);
        let new = Box::new(NewVersion {
            description,
            digest,
            note,
            files,
        });
        let decides: Decides = Box::new(move |kept: Option<&Kept>, count| {
            if !skills_there {
                return Err(ChangeProblem::SkillNotFound);
            }
            let Some(kept) = kept else {
                return began(seen_latest, count, new);
            };
            let versions = kept.versions;
            let same = kept.latest_digest == new.digest;
            let after = match versions.added(seen_latest) {
                Ok(_) | Err(Refusal::Full) if same => {
                    return Ok(Change {
                        after: versions,
                        version: versions.latest(),
                        add: None,
                    });
                }
                after => after.map_err(ChangeProblem::Refused)?,
            };
            Ok(Change {
                after,
                version: after.latest(),
                add: Some(new),
            })
        });
        self.store
            .change(owner, id, by, Asked::Save, asked, decides)
            .await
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
            let versions = kept.ok_or(ChangeProblem::NotFound)?.versions;
            let after = versions.used(version, seen_in_use);
            Ok(Change {
                after: after.map_err(ChangeProblem::Refused)?,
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
            let versions = kept.ok_or(ChangeProblem::NotFound)?.versions;
            Ok(Change {
                after: versions.put_away(archived),
                version: versions.in_use(),
                add: None,
            })
        });
        self.store
            .change(owner, id, by, asked, said(&[]), decides)
            .await
    }

    async fn its_skills_exist(&self, owner: &Owner, files: &Files) -> Result<bool, ChangeProblem> {
        let agent = Agent::of(files).map_err(ChangeProblem::Invalid)?;
        for skill in agent.skills {
            let id = DefinitionId {
                kind: Kind::Skill,
                name: skill.name,
            };
            let kept = self.store.one(owner, &id).await?;
            let there = kept.is_some_and(|kept| {
                skill
                    .version
                    .is_none_or(|version| kept.versions.has(version))
            });
            if !there {
                return Ok(false);
            }
        }
        Ok(true)
    }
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
        version: 1,
        add: Some(new),
    })
}

fn said(parts: &[&str]) -> String {
    let digest = Sha256::digest(serde_json::json!(parts).to_string());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
