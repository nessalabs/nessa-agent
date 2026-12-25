use super::copies::Copies;
use crate::domain::{AccountStanding, Id, KeptItem, SourceProblem, StoreProblem};
use std::collections::BTreeMap;

pub(super) const PAGE: usize = 200;

#[derive(Default)]
pub(super) struct Sides {
    pub change: Option<u64>,
    pub kept: Option<KeptItem>,
}

pub(super) struct SidesPage {
    pub sides: BTreeMap<String, Sides>,
    pub next: Option<String>,
}

fn last_of_full<T>(page: &[T], name: impl Fn(&T) -> &str) -> Option<String> {
    page.last()
        .filter(|_| page.len() >= PAGE)
        .map(name)
        .map(str::to_owned)
}

impl Copies {
    pub(super) async fn both_sides<E>(
        &self,
        standing: &AccountStanding,
        after: Option<&str>,
    ) -> Result<SidesPage, E>
    where
        E: From<SourceProblem> + From<StoreProblem>,
    {
        let (source, store) = (&self.ports.source, &self.ports.store);
        let person = standing.standing.owner.as_deref().unwrap_or_default();
        let owned = source.owned(person, after, PAGE).await?;
        let from = after.and_then(|after| Id::new(after).ok());
        let items = store.items(standing.account(), from.as_ref(), PAGE).await?;
        let through = [
            last_of_full(&owned, |one| one.artifact.as_str()),
            last_of_full(&items, |one| one.item.id.as_str()),
        ]
        .into_iter()
        .flatten()
        .min();
        let mut sides: BTreeMap<String, Sides> = BTreeMap::new();
        for one in owned {
            sides.entry(one.artifact).or_default().change = Some(one.change);
        }
        for kept in items {
            let artifact = kept.item.id.as_str().to_owned();
            sides.entry(artifact).or_default().kept = Some(kept);
        }
        sides.retain(|artifact, _| {
            through
                .as_deref()
                .is_none_or(|end| artifact.as_str() <= end)
        });
        Ok(SidesPage {
            sides,
            next: through,
        })
    }
}
