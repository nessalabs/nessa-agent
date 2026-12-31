use super::{refused, State};
use crate::application::{Keeping, KeptPage, PageKeep, RecordsError};
use crate::domain::Refusal;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;

impl State {
    fn kept_page(&self, keep: &PageKeep) -> Option<KeptPage> {
        let (version, _) = self
            .get(&keep.artifact)?
            .versions
            .iter()
            .find(|(version, _)| version.number == keep.version)?;
        Some(KeptPage {
            artifact: keep.artifact,
            version: keep.version,
            title: keep.title.clone(),
            file: version.file.clone(),
        })
    }

    pub(super) fn keep_page(&mut self, keep: PageKeep) -> Result<Keeping, RecordsError> {
        if self.kept_page(&keep).is_none() {
            return refused(Refusal::NotFound);
        }
        let mut persons = self
            .kept_pages
            .iter_mut()
            .filter(|kept| kept.person == keep.person);
        if let Some(kept) = persons.find(|kept| kept.artifact == keep.artifact) {
            *kept = keep;
            return Ok(Keeping::Kept);
        }
        if self.kept_pages(&keep.person).len() >= keep.most {
            return Ok(Keeping::Full);
        }
        self.kept_pages.push(keep);
        Ok(Keeping::Kept)
    }

    pub(super) fn drop_page(&mut self, person: &str, artifact: &ArtifactId) {
        self.kept_pages
            .retain(|kept| kept.person != person || &kept.artifact != artifact);
    }

    pub(super) fn kept_pages(&self, person: &str) -> Vec<KeptPage> {
        self.kept_pages
            .iter()
            .filter(|kept| kept.person == person)
            .filter_map(|kept| self.kept_page(kept))
            .collect()
    }
}
