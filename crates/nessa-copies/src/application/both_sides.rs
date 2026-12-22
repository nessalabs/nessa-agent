use super::follower::Copies;
use crate::domain::{AccountStanding, Item, SourceProblem, StoreProblem};
use std::collections::BTreeMap;

pub(super) const PAGE: usize = 200;

#[derive(Default)]
pub(super) struct Sides {
    pub change: Option<u64>,
    pub item: Option<Item>,
}

pub(super) struct SidesPage {
    pub sides: BTreeMap<String, Sides>,
    pub next: Option<String>,
}

fn last_of_full<T>(page: &[T], name: impl Fn(&T) -> &String) -> Option<String> {
    page.last()
        .filter(|_| page.len() >= PAGE)
        .map(name)
        .cloned()
}

impl Copies {
    pub(super) async fn both_sides<E>(
        &self,
        standing: &AccountStanding,
        after: Option<&str>,
        last: Option<&str>,
    ) -> Result<SidesPage, E>
    where
        E: From<SourceProblem> + From<StoreProblem>,
    {
        let (source, store) = (&self.ports.source, &self.ports.store);
        let owned = source.owned(&standing.person, after, PAGE).await?;
        let items = store.items(&standing.account, after, PAGE).await?;
        let through = [
            last_of_full(&owned, |one| &one.artifact),
            last_of_full(&items, |one| &one.artifact),
        ]
        .into_iter()
        .flatten()
        .min();
        let mut sides: BTreeMap<String, Sides> = BTreeMap::new();
        for one in owned {
            sides.entry(one.artifact).or_default().change = Some(one.change);
        }
        for item in items {
            let side = sides.entry(item.artifact.clone()).or_default();
            side.item = Some(item);
        }
        let is_wanted = |artifact: &str| {
            through.as_deref().is_none_or(|through| artifact <= through)
                && last.is_none_or(|last| artifact <= last)
        };
        sides.retain(|artifact, _| is_wanted(artifact));
        let next = through.filter(|through| last.is_none_or(|last| through.as_str() < last));
        Ok(SidesPage { sides, next })
    }
}
