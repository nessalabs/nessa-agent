use super::{refused, State};
use crate::application::{
    named_with, FacetsBound, LibraryFacet, LibraryOrder, LibraryPlace, LibraryWalk, ListedArtifact,
    Marked, OpenedMark, RecordsError,
};
use crate::domain::{FoldedName, Refusal};
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::ConversationId;
use std::collections::{HashMap, HashSet};

impl State {
    fn listed(&self, id: &ArtifactId, person: &str) -> Option<ListedArtifact> {
        let kept = self.get(id)?;
        let newest = kept.newest();
        let opened_at_ms = self.opened.get(&(person.to_owned(), *id)).copied();
        let mut links: Vec<_> = self
            .links
            .iter()
            .filter(|(artifact, _)| artifact == id)
            .map(|(_, link)| link)
            .collect();
        links.sort_by_key(|link| (link.linked_at_ms, link.conversation.to_string()));
        Some(ListedArtifact {
            id: *id,
            owner: kept.owner.clone(),
            name: kept.name.clone(),
            title: kept.title().cloned(),
            made_in: kept.made_in.clone(),
            chats: links
                .into_iter()
                .map(|link| link.conversation.clone())
                .collect(),
            change: kept.change,
            version: newest.number,
            file: newest.file.clone(),
            source: newest.source.clone(),
            recorded_at_ms: newest.recorded_at_ms,
            opened_at_ms,
            at: self.place(id, person)?,
            project: self.folders.project_of(&kept.place),
            place: kept.place.clone(),
        })
    }

    fn place(&self, id: &ArtifactId, person: &str) -> Option<LibraryPlace> {
        let kept = self.get(id)?;
        let opened = self.opened.get(&(person.to_owned(), *id)).copied();
        Some(LibraryPlace {
            at: opened.map_or(kept.recent_at_ms, |at| at.max(kept.recent_at_ms)),
            seq: kept.seq,
        })
    }

    pub(super) fn walk(&self, walk: &LibraryWalk) -> Vec<ListedArtifact> {
        let mut places: Vec<(LibraryPlace, ArtifactId)> = self
            .artifacts
            .values()
            .filter(|(_, kept)| {
                walk.organization
                    .as_ref()
                    .is_none_or(|org| kept.owner.owner.organization() == org)
            })
            .filter_map(|(id, _)| Some((self.place(id, &walk.person)?, *id)))
            .filter(|(place, _)| match walk.order {
                LibraryOrder::Newest { below } => below.is_none_or(|seq| place.seq < seq),
                LibraryOrder::Recent { below } => below.is_none_or(|below| *place < below),
            })
            .collect();
        places.sort_by_key(|(place, _)| {
            std::cmp::Reverse(match walk.order {
                LibraryOrder::Newest { .. } => (0, place.seq),
                LibraryOrder::Recent { .. } => (place.at, place.seq),
            })
        });
        places
            .into_iter()
            .take(walk.limit)
            .filter_map(|(_, id)| self.listed(&id, &walk.person))
            .collect()
    }

    pub(super) fn facets(
        &self,
        organization: Option<&OrganizationId>,
        name_holds: Option<&FoldedName>,
        bound: FacetsBound,
    ) -> Option<Vec<LibraryFacet>> {
        let count = self
            .artifacts
            .values()
            .filter(|(_, kept)| {
                organization.is_none_or(|org| kept.owner.owner.organization() == org)
            })
            .count();
        if count > bound.artifacts {
            return None;
        }
        let mut links: HashMap<ArtifactId, Vec<Option<ConversationId>>> = HashMap::new();
        for (artifact, link) in &self.links {
            let chats = links.entry(*artifact).or_default();
            chats.push(Some(link.conversation.clone()));
        }
        let mut met = HashSet::new();
        let mut facets: Vec<LibraryFacet> = Vec::new();
        for (id, kept) in self.artifacts.values() {
            if organization.is_some_and(|org| kept.owner.owner.organization() != org) {
                continue;
            }
            if name_holds.is_some_and(|holds| !named_with(&kept.name, kept.title(), holds)) {
                continue;
            }
            let newest = kept.newest();
            let chats = links.remove(id).unwrap_or_else(|| vec![None]);
            for conversation in chats {
                let facet = LibraryFacet {
                    owner: kept.owner.clone(),
                    conversation,
                    media_type: newest.file.media_type().as_str().to_owned(),
                    app: newest.source.app().cloned(),
                    folder: kept.place.folder(),
                    project: self.folders.project_of(&kept.place),
                };
                if met.insert(facet.clone()) {
                    facets.push(facet);
                }
            }
        }
        (facets.len() <= bound.facets).then_some(facets)
    }

    pub(super) fn mark_opened(&mut self, mark: &OpenedMark) -> Result<Marked, RecordsError> {
        if self.get(&mark.artifact).is_none() {
            return refused(Refusal::NotFound);
        }
        let key = (mark.person.clone(), mark.artifact);
        if self
            .opened
            .get(&key)
            .is_some_and(|at| mark.at_ms < at.saturating_add(mark.forward_ms))
        {
            return Ok(Marked::Kept);
        }
        self.opened.insert(key, mark.at_ms);
        Ok(Marked::Written)
    }
}
