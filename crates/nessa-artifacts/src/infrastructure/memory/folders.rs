use super::{refused, Event, State};
use crate::application::{
    Arrange, ArrangeAsk, Arranged, AuditAction, Changed, Folder, FolderAction, FolderAuditEntry,
    FolderWalk, ListedFolder, RecordsError,
};
use crate::domain::{FolderId, Place, ProjectId, Refusal, MAX_RECEIPTS};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName},
};
use nessa_artifacts_core::{
    decide_folder_move, decide_name, decide_new_folder, decide_place, Arrangement, FolderSeen,
    NameFacts, PlaceFacts,
};
use nessa_auth_ports::domain::Owner;
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Clone)]
struct Answer {
    request: String,
    ask: Sha256Digest,
    arranged: Arranged,
}

#[derive(Clone, Default)]
pub(super) struct Folders {
    kept: BTreeMap<FolderId, ListedFolder>,
    audit: Vec<FolderAuditEntry>,
    receipts: HashMap<String, VecDeque<Answer>>,
}

impl Folders {
    pub(super) fn get(&self, id: FolderId) -> Option<&Folder> {
        self.kept.get(&id).map(|listed| &listed.folder)
    }

    pub(super) fn walk(&self, walk: &FolderWalk) -> Vec<ListedFolder> {
        let mut found: Vec<_> = self
            .kept
            .values()
            .filter(|listed| {
                walk.organization
                    .as_ref()
                    .is_none_or(|org| listed.folder.owner.organization() == org)
            })
            .filter(|listed| listed.seq > walk.after)
            .filter(|listed| walk.project.is_none() || listed.folder.project == walk.project)
            .cloned()
            .collect();
        found.sort_by_key(|listed| listed.seq);
        found.truncate(walk.limit);
        found
    }

    pub(super) fn audit(&self, id: FolderId) -> Vec<FolderAuditEntry> {
        self.audit
            .iter()
            .filter(|entry| entry.folder == id)
            .cloned()
            .collect()
    }

    pub(super) fn project_of(&self, place: &Place) -> Option<ProjectId> {
        match place {
            Place::Folder(id) => self.get(*id)?.project.clone(),
            Place::Project(project) => Some(project.clone()),
            Place::Top => None,
        }
    }

    fn inside_of(&self, owner: &Owner) -> HashMap<FolderId, Option<FolderId>> {
        self.kept
            .values()
            .filter(|listed| &listed.folder.owner == owner)
            .map(|listed| (listed.folder.id, listed.folder.place.folder()))
            .collect()
    }

    pub(super) fn seen(&self, owner: &Owner, place: &Place) -> FolderSeen {
        match place.folder().map(|id| self.get(id)) {
            None => FolderSeen::No,
            Some(None) => FolderSeen::Gone,
            Some(Some(folder)) if &folder.owner != owner => FolderSeen::OtherOwner,
            Some(Some(_)) => FolderSeen::There,
        }
    }

    fn keep(
        &mut self,
        (by, at_ms): (&ActionContext, u64),
        folder: &Folder,
        action: FolderAction,
        before: Option<String>,
        after: Option<String>,
    ) {
        self.audit.push(FolderAuditEntry {
            action,
            folder: folder.id,
            change: folder.change,
            by: by.clone(),
            at_ms,
            before,
            after,
        });
    }

    fn change(&mut self, id: FolderId, change: impl FnOnce(&mut Folder)) -> Option<Folder> {
        let folder = &mut self.kept.get_mut(&id)?.folder;
        change(folder);
        folder.change = folder.change.saturating_add(1);
        Some(folder.clone())
    }

    fn place(&mut self, by: (&ActionContext, u64), id: FolderId, place: &Place) -> Option<Folder> {
        let before = self.get(id)?.place.to_string();
        let project = self.project_of(place);
        let moved = self.change(id, |folder| {
            folder.place = place.clone();
            folder.project = project;
        })?;
        self.keep(
            by,
            &moved,
            FolderAction::Moved,
            Some(before),
            Some(place.to_string()),
        );
        let held: Vec<FolderId> = self
            .kept
            .values()
            .filter(|listed| listed.folder.place.folder() == Some(id))
            .map(|listed| listed.folder.id)
            .collect();
        for inside in held {
            self.follow(inside, &moved.project);
        }
        Some(moved)
    }

    fn follow(&mut self, id: FolderId, project: &Option<ProjectId>) {
        let mut next = vec![id];
        while let Some(at) = next.pop() {
            if let Some(listed) = self.kept.get_mut(&at) {
                listed.folder.project = project.clone();
            }
            next.extend(
                self.kept
                    .values()
                    .filter(|listed| listed.folder.place.folder() == Some(at))
                    .map(|listed| listed.folder.id),
            );
        }
    }
}

fn arranged(folder: Folder, applied: bool) -> Arranged {
    Arranged {
        item: folder.id.to_string(),
        name: folder.name,
        place: folder.place,
        change: folder.change,
        applied,
        emptied: Vec::new(),
    }
}

impl State {
    pub(super) fn arranged_with(&self, principal: &str, request: &str) -> bool {
        self.folders
            .receipts
            .get(principal)
            .is_some_and(|answers| answers.iter().any(|answer| answer.request == request))
    }

    pub(super) fn arranged_before(
        &self,
        ask: &ArrangeAsk,
    ) -> Result<Option<Arranged>, RecordsError> {
        let answers = self.folders.receipts.get(ask.by.principal_id());
        let before = answers
            .into_iter()
            .flatten()
            .find(|answer| answer.request == ask.by.request_id());
        match before {
            Some(before) if before.ask != ask.arrange.digest() => refused(Refusal::RequestConflict),
            before => Ok(before.map(|before| before.arranged.clone())),
        }
    }

    pub(super) fn arrange(&mut self, ask: &ArrangeAsk) -> Result<Arranged, RecordsError> {
        if let Some(before) = self.arranged_before(ask)? {
            return Ok(before);
        }
        if self.made_with(ask.by.principal_id(), ask.by.request_id()) {
            return refused(Refusal::RequestConflict);
        }
        let principal = ask.by.principal_id().to_owned();
        let digest = ask.arrange.digest();
        let answer = match &ask.arrange {
            Arrange::NewFolder {
                owner,
                name,
                place,
                fresh,
            } => self.make_folder(ask, owner, name, place, *fresh)?,
            Arrange::RenameFolder { id, expected, name } => {
                self.rename_folder(ask, *id, expected, name)?
            }
            Arrange::MoveFolder { id, place } => self.move_folder(ask, *id, place)?,
            Arrange::DeleteFolder { id } => self.delete_folder(ask, *id)?,
            Arrange::RenameArtifact {
                id,
                expected,
                name,
                same_kind,
            } => self.rename_artifact(ask, *id, expected, name, *same_kind)?,
            Arrange::MoveArtifact { id, place } => self.move_artifact(ask, *id, place)?,
        };
        let answers = self.folders.receipts.entry(principal).or_default();
        answers.push_back(Answer {
            request: ask.by.request_id().to_owned(),
            ask: digest,
            arranged: Arranged {
                emptied: Vec::new(),
                ..answer.clone()
            },
        });
        while answers.len() as u64 > MAX_RECEIPTS {
            answers.pop_front();
        }
        Ok(answer)
    }

    fn make_folder(
        &mut self,
        ask: &ArrangeAsk,
        owner: &Owner,
        name: &ArtifactName,
        place: &Place,
        fresh: FolderId,
    ) -> Result<Arranged, RecordsError> {
        if self.folders.seen(owner, place) == FolderSeen::OtherOwner {
            return refused(Refusal::OtherOwner);
        }
        let held = self.folders.inside_of(owner);
        if let Arrangement::Refused(refusal) = decide_new_folder(
            |id| held.get(&id).copied(),
            held.len() as u64,
            place.folder(),
        ) {
            return refused(refusal);
        }
        let made = Folder {
            id: fresh,
            owner: owner.clone(),
            name: name.clone(),
            place: place.clone(),
            project: self.folders.project_of(place),
            change: 1,
        };
        let after = format!("{place} {}", name.as_str());
        self.folders.keep(
            (&ask.by, ask.at_ms),
            &made,
            FolderAction::Made,
            None,
            Some(after),
        );
        self.folders.kept.insert(
            fresh,
            ListedFolder {
                seq: self.folders.audit.len() as u64,
                folder: made.clone(),
            },
        );
        Ok(arranged(made, true))
    }

    fn rename_folder(
        &mut self,
        ask: &ArrangeAsk,
        id: FolderId,
        expected: &ArtifactName,
        name: &ArtifactName,
    ) -> Result<Arranged, RecordsError> {
        let found = self.folders.get(id).cloned();
        let decision = decide_name(NameFacts {
            there: found.is_some(),
            as_read: found
                .as_ref()
                .is_some_and(|folder| &folder.name == expected),
            same_kind: true,
            same_name: found.as_ref().is_some_and(|folder| &folder.name == name),
        });
        match (decision, found) {
            (Arrangement::Refused(refusal), _) => refused(refusal),
            (_, None) => refused(Refusal::NotFound),
            (Arrangement::Unchanged, Some(folder)) => Ok(arranged(folder, false)),
            (Arrangement::Change, Some(folder)) => {
                let renamed = self
                    .folders
                    .change(id, |folder| folder.name = name.clone())
                    .ok_or(RecordsError::Refused(Refusal::NotFound))?;
                self.folders.keep(
                    (&ask.by, ask.at_ms),
                    &renamed,
                    FolderAction::Renamed,
                    Some(folder.name.as_str().to_owned()),
                    Some(name.as_str().to_owned()),
                );
                Ok(arranged(renamed, true))
            }
        }
    }

    fn move_folder(
        &mut self,
        ask: &ArrangeAsk,
        id: FolderId,
        place: &Place,
    ) -> Result<Arranged, RecordsError> {
        let Some(folder) = self.folders.get(id).cloned() else {
            return refused(Refusal::NotFound);
        };
        if self.folders.seen(&folder.owner, place) == FolderSeen::OtherOwner {
            return refused(Refusal::OtherOwner);
        }
        let held = self.folders.inside_of(&folder.owner);
        match decide_folder_move(
            |id| held.get(&id).copied(),
            held.keys().copied(),
            id,
            place.folder(),
            &folder.place == place,
        ) {
            Arrangement::Refused(refusal) => refused(refusal),
            Arrangement::Unchanged => Ok(arranged(folder, false)),
            Arrangement::Change => self
                .folders
                .place((&ask.by, ask.at_ms), id, place)
                .map(|moved| arranged(moved, true))
                .ok_or(RecordsError::Refused(Refusal::NotFound)),
        }
    }

    fn delete_folder(&mut self, ask: &ArrangeAsk, id: FolderId) -> Result<Arranged, RecordsError> {
        let Some(gone) = self.folders.get(id).cloned() else {
            return refused(Refusal::NotFound);
        };
        let inside: Vec<FolderId> = self
            .folders
            .kept
            .values()
            .filter(|listed| listed.folder.place.folder() == Some(id))
            .map(|listed| listed.folder.id)
            .collect();
        for folder in inside {
            self.folders
                .place((&ask.by, ask.at_ms), folder, &gone.place);
        }
        let held: Vec<ArtifactId> = self
            .artifacts
            .values()
            .filter(|(_, kept)| kept.place.folder() == Some(id))
            .map(|(artifact, _)| *artifact)
            .collect();
        let event = artifact_event(ask);
        let mut emptied = Vec::new();
        for artifact in held {
            emptied.push(self.place_artifact(artifact, &gone.place, &event)?);
        }
        self.folders.kept.remove(&id);
        let before = format!("{} {}", gone.place, gone.name.as_str());
        let gone = Folder {
            change: gone.change.saturating_add(1),
            ..gone
        };
        self.folders.keep(
            (&ask.by, ask.at_ms),
            &gone,
            FolderAction::Deleted,
            Some(before),
            None,
        );
        Ok(Arranged {
            emptied,
            ..arranged(gone, true)
        })
    }

    pub(super) fn leave_project(
        &mut self,
        project: &ProjectId,
        event: &Event<'_>,
    ) -> Result<(), RecordsError> {
        let at_top = Place::Project(project.clone());
        let folders: Vec<FolderId> = self
            .folders
            .kept
            .values()
            .filter(|listed| listed.folder.place == at_top)
            .map(|listed| listed.folder.id)
            .collect();
        for folder in folders {
            self.folders
                .place((event.by, event.at_ms), folder, &Place::Top);
        }
        let artifacts: Vec<ArtifactId> = self
            .artifacts
            .values()
            .filter(|(_, kept)| kept.place == at_top)
            .map(|(artifact, _)| *artifact)
            .collect();
        for artifact in artifacts {
            self.place_artifact(artifact, &Place::Top, event)?;
        }
        Ok(())
    }

    pub(super) fn place_artifact(
        &mut self,
        id: ArtifactId,
        place: &Place,
        event: &Event<'_>,
    ) -> Result<Changed, RecordsError> {
        let Some(kept) = self.get_mut(&id) else {
            return refused(Refusal::NotFound);
        };
        let before = std::mem::replace(&mut kept.place, place.clone());
        let changed = self.bump(&id)?;
        self.keep(
            event,
            AuditAction::Moved,
            changed,
            Some(before.to_string()),
            Some(place.to_string()),
        );
        Ok(changed)
    }

    fn arranged(&self, id: ArtifactId, applied: bool) -> Result<Arranged, RecordsError> {
        let Some(kept) = self.get(&id) else {
            return refused(Refusal::NotFound);
        };
        Ok(Arranged {
            item: id.to_string(),
            name: kept.name.clone(),
            place: kept.place.clone(),
            change: kept.change,
            applied,
            emptied: Vec::new(),
        })
    }

    fn move_artifact(
        &mut self,
        ask: &ArrangeAsk,
        id: ArtifactId,
        place: &Place,
    ) -> Result<Arranged, RecordsError> {
        let decision = decide_place(match self.get(&id) {
            Some(kept) => PlaceFacts {
                there: true,
                same_place: &kept.place == place,
                folder: self.folders.seen(&kept.owner.owner, place),
            },
            None => PlaceFacts {
                there: false,
                same_place: false,
                folder: FolderSeen::No,
            },
        });
        match decision {
            Arrangement::Refused(refusal) => refused(refusal),
            Arrangement::Unchanged => self.arranged(id, false),
            Arrangement::Change => {
                self.place_artifact(id, place, &artifact_event(ask))?;
                self.arranged(id, true)
            }
        }
    }

    fn rename_artifact(
        &mut self,
        ask: &ArrangeAsk,
        id: ArtifactId,
        expected: &ArtifactName,
        name: &ArtifactName,
        same_kind: bool,
    ) -> Result<Arranged, RecordsError> {
        let found = self.get(&id);
        let decision = decide_name(NameFacts {
            there: found.is_some(),
            as_read: found.is_some_and(|kept| &kept.name == expected),
            same_kind,
            same_name: found.is_some_and(|kept| &kept.name == name && kept.title().is_none()),
        });
        match decision {
            Arrangement::Refused(refusal) => refused(refusal),
            Arrangement::Unchanged => self.arranged(id, false),
            Arrangement::Change => {
                let Some(kept) = self.get_mut(&id) else {
                    return refused(Refusal::NotFound);
                };
                let before = std::mem::replace(&mut kept.name, name.clone());
                kept.renamed = true;
                let changed = self.bump(&id)?;
                self.keep(
                    &artifact_event(ask),
                    AuditAction::Renamed,
                    changed,
                    Some(before.as_str().to_owned()),
                    Some(name.as_str().to_owned()),
                );
                self.arranged(id, true)
            }
        }
    }
}

fn artifact_event(ask: &ArrangeAsk) -> Event<'_> {
    Event {
        conversation: None,
        chat_deleted: false,
        by: &ask.by,
        at_ms: ask.at_ms,
    }
}
