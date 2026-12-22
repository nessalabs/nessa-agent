use super::{refused, State};
use crate::application::{
    FacetsBound, LibraryFacet, LibraryOrder, LibraryPlace, LibraryWalk, ListedArtifact, Marked,
    OpenedMark, RecordsError,
};
use crate::domain::{FoldedName, Refusal};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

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
            place: LibraryPlace {
                at: opened_at_ms.map_or(kept.recent_at_ms, |at| at.max(kept.recent_at_ms)),
                seq: kept.seq,
            },
        })
    }

    pub(super) fn walk(&self, walk: &LibraryWalk) -> Vec<ListedArtifact> {
        let mut rows: Vec<ListedArtifact> = self
            .artifacts
            .values()
            .filter_map(|(id, _)| self.listed(id, &walk.person))
            .filter(|row| match walk.order {
                LibraryOrder::Newest { below } => below.is_none_or(|seq| row.place.seq < seq),
                LibraryOrder::Recent { below } => below.is_none_or(|place| row.place < place),
            })
            .collect();
        rows.sort_by_key(|row| {
            std::cmp::Reverse(match walk.order {
                LibraryOrder::Newest { .. } => (0, row.place.seq),
                LibraryOrder::Recent { .. } => (row.place.at, row.place.seq),
            })
        });
        rows.truncate(walk.limit);
        rows
    }

    pub(super) fn facets(
        &self,
        name_holds: Option<&FoldedName>,
        bound: FacetsBound,
    ) -> Option<Vec<LibraryFacet>> {
        if self.artifacts.len() > bound.artifacts {
            return None;
        }
        let mut facets: Vec<LibraryFacet> = Vec::new();
        for (id, kept) in self.artifacts.values() {
            if name_holds.is_some_and(|holds| !FoldedName::of(kept.name.as_str()).holds(holds)) {
                continue;
            }
            let newest = kept.newest();
            let chats: Vec<Option<ConversationId>> = self
                .links
                .iter()
                .filter(|(artifact, _)| artifact == id)
                .map(|(_, link)| Some(link.conversation.clone()))
                .collect();
            for conversation in if chats.is_empty() { vec![None] } else { chats } {
                let facet = LibraryFacet {
                    owner: kept.owner.clone(),
                    conversation,
                    media_type: newest.file.media_type().as_str().to_owned(),
                    app: newest.source.app().cloned(),
                };
                if !facets.contains(&facet) {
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
