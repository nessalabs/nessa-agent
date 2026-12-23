use nessa_builders_core::{decide_release, has_release, merging, Known, ReleaseDecision};
use nessa_cloud_contract::{Member, PageRecord as Page, PageStanding, ReleaseSummary};

use super::people::member_of;
use super::service::{PageBuilders, MOST_PAGES};
use super::{Caller, ReleaseRecord, TakenRecord, VersionHere};
use crate::domain::{BuildersProblem, PagesProblem, Published};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingHere {
    pub artifact: Option<String>,
    pub newest: Option<u32>,
    pub has_live: bool,
    pub published: bool,
    pub merging: Option<u32>,
    pub live: Option<Published>,
    pub you: Option<String>,
}

pub(super) fn of_page(problem: PagesProblem) -> BuildersProblem {
    match problem {
        PagesProblem::NotFound => BuildersProblem::PageNotFound,
        PagesProblem::ReleaseGone => BuildersProblem::ReleaseNotFound,
        other => BuildersProblem::Pages(other),
    }
}

fn known(taken: &[TakenRecord]) -> Vec<Known<&str>> {
    taken
        .iter()
        .map(|record| Known {
            digest: record.digest.as_str(),
            taken: true,
        })
        .collect()
}

pub(super) fn waiting(versions: &[VersionHere], taken: &[TakenRecord]) -> Option<u32> {
    let [newest, before, ..] = versions else {
        return None;
    };
    let merges = taken.iter().find_map(|record| {
        (record.digest == newest.digest && record.over == before.number)
            .then_some(record.merges)
            .flatten()
    });
    merging(
        &newest.digest,
        merges.map(|version| (&newest.digest, version)),
    )
}

pub(super) fn has(
    versions: &[VersionHere],
    records: &[ReleaseRecord],
    taken: &[TakenRecord],
    release: Option<&str>,
) -> bool {
    let digest = records
        .iter()
        .find(|record| Some(record.release.as_str()) == release)
        .map(|record| record.digest.as_str());
    has_release(
        versions.iter().map(|version| version.digest.as_str()),
        digest.as_ref(),
        &known(taken),
    )
}

impl PageBuilders {
    async fn every_release(&self, page: &str) -> Result<Vec<ReleaseSummary>, BuildersProblem> {
        let mut found = Vec::new();
        let mut after: Option<String> = None;
        for _ in 0..MOST_PAGES {
            let listed = self
                .parts
                .pages
                .releases(page, after.as_deref())
                .await
                .map_err(of_page)?;
            found.extend(listed.items);
            if listed.next.is_none() {
                return Ok(found);
            }
            after = listed.next;
        }
        Err(BuildersProblem::Pages(PagesProblem::Malformed))
    }

    pub(super) async fn live_release(
        &self,
        page: &Page,
    ) -> Result<Option<String>, BuildersProblem> {
        match &page.standing {
            PageStanding::Unpublished => Ok(None),
            PageStanding::Live { release, .. } => Ok(Some(release.clone())),
            PageStanding::TakenDown { .. } => Ok(self
                .every_release(&page.page)
                .await?
                .into_iter()
                .filter_map(|release| Some((release.last_live_at_ms?, release.release)))
                .max_by_key(|(at, _)| *at)
                .map(|(_, release)| release)),
        }
    }

    pub(super) async fn was_live(
        &self,
        page: &str,
        version: &VersionHere,
        records: &[ReleaseRecord],
    ) -> Result<bool, BuildersProblem> {
        let same: Vec<&ReleaseRecord> = records
            .iter()
            .filter(|record| record.digest == version.digest)
            .collect();
        if same.is_empty() || same.iter().any(|record| record.was_live) {
            return Ok(!same.is_empty());
        }
        Ok(self.every_release(page).await?.iter().any(|release| {
            release.last_live_at_ms.is_some()
                && same.iter().any(|record| record.release == release.release)
        }))
    }

    async fn seen_live(
        &self,
        page: &str,
        records: &[ReleaseRecord],
        live: Option<&str>,
    ) -> Result<(), BuildersProblem> {
        let unseen = records
            .iter()
            .find(|record| Some(record.release.as_str()) == live && !record.was_live);
        if let Some(record) = unseen {
            let record = ReleaseRecord {
                was_live: true,
                ..record.clone()
            };
            self.parts.records.keep(page, &record).await?;
        }
        Ok(())
    }

    pub async fn standing(
        &self,
        caller: &Caller,
        page_id: &str,
    ) -> Result<StandingHere, BuildersProblem> {
        let page = self.parts.pages.page(page_id).await.map_err(of_page)?;
        let live = self.live_release(&page).await?;
        let everyone = self.everyone(page_id).await.unwrap_or_default();
        let account = self.parts.pages.account().await;
        let you = member_of(&everyone, account.as_deref()).map(|member| member.member.clone());
        let live_here = match &live {
            Some(live) => Some(self.published_by(&page, live, &everyone).await),
            None => None,
        };
        let records = self.parts.records.of(page_id).await?;
        self.seen_live(page_id, &records, live.as_deref()).await?;
        let Some(artifact) = self.parts.shelf.artifact_of(caller, page_id).await? else {
            return Ok(StandingHere {
                artifact: None,
                newest: None,
                has_live: false,
                published: false,
                merging: None,
                live: live_here,
                you,
            });
        };
        let versions = self.parts.shelf.versions(caller, &artifact).await?;
        let newest = versions.first();
        let taken = self.parts.records.taken(page_id, &artifact).await?;
        let published = match newest {
            Some(newest) => self.was_live(page_id, newest, &records).await?,
            None => false,
        };
        Ok(StandingHere {
            newest: newest.map(|newest| newest.number),
            has_live: live.is_none() || has(&versions, &records, &taken, live.as_deref()),
            published,
            merging: waiting(&versions, &taken),
            artifact: Some(artifact),
            live: live_here,
            you,
        })
    }

    pub async fn may_go_live(
        &self,
        caller: &Caller,
        page: &Page,
        artifact: &str,
        version: u32,
    ) -> Result<(), BuildersProblem> {
        let Some(live) = self.live_release(page).await? else {
            return Ok(());
        };
        let records = self.parts.records.of(&page.page).await?;
        let versions = self.up_to(caller, artifact, version).await?;
        let taken = self.parts.records.taken(&page.page, artifact).await?;
        if has(&versions, &records, &taken, Some(&live)) {
            return Ok(());
        }
        Err(self.behind(page, live).await)
    }

    pub async fn draft_may_go_live(
        &self,
        page: &Page,
        release: &str,
    ) -> Result<(), BuildersProblem> {
        let (decision, live) = self.draft_standing(page, release).await?;
        match (decision, live) {
            (ReleaseDecision::Go, _) => Ok(()),
            (ReleaseDecision::NotTheDraft, _) | (ReleaseDecision::Behind, None) => {
                Err(BuildersProblem::AnotherDraft)
            }
            (ReleaseDecision::Behind, Some(live)) => Err(self.behind(page, live).await),
        }
    }

    pub async fn draft_has_live(
        &self,
        page: &Page,
        release: &str,
    ) -> Result<bool, BuildersProblem> {
        match self.draft_standing(page, release).await?.0 {
            ReleaseDecision::Go => Ok(true),
            ReleaseDecision::Behind => Ok(false),
            ReleaseDecision::NotTheDraft => Err(BuildersProblem::AnotherDraft),
        }
    }

    async fn draft_standing(
        &self,
        page: &Page,
        release: &str,
    ) -> Result<(ReleaseDecision, Option<String>), BuildersProblem> {
        let live = self.live_release(page).await?;
        let draft = page
            .draft
            .as_ref()
            .map(|draft| (draft.release.as_str(), draft.over.as_deref()));
        let is_the_draft = draft.is_some_and(|(current, _)| current == release);
        let was_live = !is_the_draft
            && self
                .every_release(&page.page)
                .await?
                .iter()
                .any(|one| one.release == release && one.last_live_at_ms.is_some());
        let decision = decide_release(
            &release,
            draft
                .as_ref()
                .map(|(release, over)| (release, over.as_ref())),
            live.as_deref().as_ref(),
            was_live,
        );
        Ok((decision, live))
    }

    pub async fn version_with(
        &self,
        caller: &Caller,
        page: &str,
        artifact: &str,
        release: &str,
    ) -> Result<Option<u32>, BuildersProblem> {
        let records = self.parts.records.of(page).await?;
        let Some(record) = records.iter().find(|record| record.release == release) else {
            return Ok(None);
        };
        let versions = self.parts.shelf.versions(caller, artifact).await?;
        let same = versions
            .iter()
            .find(|version| version.digest == record.digest);
        Ok(same.map(|version| version.number))
    }

    pub async fn made(
        &self,
        page: &str,
        release: &str,
        digest: &str,
    ) -> Result<(), BuildersProblem> {
        self.parts
            .records
            .keep(
                page,
                &ReleaseRecord {
                    release: release.to_owned(),
                    digest: digest.to_owned(),
                    was_live: false,
                },
            )
            .await
    }

    pub async fn records(&self, page: &str) -> Result<Vec<ReleaseRecord>, BuildersProblem> {
        self.parts.records.of(page).await
    }

    pub async fn forget_page(&self, page: &str) -> Result<(), BuildersProblem> {
        self.parts.records.forget(page).await
    }

    pub async fn who_published(&self, page: &Page) -> Option<Published> {
        let live = self.live_release(page).await.ok()??;
        Some(self.published(page, live).await)
    }

    async fn behind(&self, page: &Page, live: String) -> BuildersProblem {
        BuildersProblem::Behind(Box::new(self.published(page, live).await))
    }

    async fn published(&self, page: &Page, live: String) -> Published {
        let everyone = self.everyone(&page.page).await.unwrap_or_default();
        self.published_by(page, &live, &everyone).await
    }

    async fn published_by(&self, page: &Page, live: &str, everyone: &[Member]) -> Published {
        let at_ms = match &page.standing {
            PageStanding::Live { release, since_ms } if release == live => Some(*since_ms),
            _ => None,
        };
        let made = self.parts.pages.release(&page.page, live).await.ok();
        let person = member_of(everyone, made.as_ref().map(|made| made.created_by.as_str()));
        Published {
            release: live.to_owned(),
            person: person.map(|person| person.member.clone()),
            by: person
                .map(|person| person.name.clone())
                .filter(|name| !name.is_empty()),
            at_ms,
        }
    }

    pub(super) async fn up_to(
        &self,
        caller: &Caller,
        artifact: &str,
        version: u32,
    ) -> Result<Vec<VersionHere>, BuildersProblem> {
        let mut versions = self.parts.shelf.versions(caller, artifact).await?;
        versions.retain(|one| one.number <= version);
        match versions.first() {
            Some(first) if first.number == version => Ok(versions),
            _ => Err(BuildersProblem::ArtifactNotFound),
        }
    }
}
