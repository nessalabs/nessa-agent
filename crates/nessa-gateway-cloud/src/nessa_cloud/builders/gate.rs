use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use nessa_builders::{
    application::{Caller as BuildersCaller, PageBuilders, Pages},
    domain::{BuildersProblem, PagesProblem},
};
use nessa_cloud_contract::PageRecord as Page;
use nessa_publish::{
    application::{Builder, Builders, Caller, LedgerUnavailable},
    domain::PageProblem,
};

#[derive(Default)]
pub struct BuildersGate {
    builders: OnceLock<Weak<PageBuilders>>,
}

impl BuildersGate {
    pub fn bind(&self, builders: &Arc<PageBuilders>) {
        let _ = self.builders.set(Arc::downgrade(builders));
    }

    #[must_use]
    pub fn asking(&self, pages: Arc<dyn Pages>) -> Arc<dyn Builders> {
        Arc::new(BuildersOfOneSignIn {
            builders: self.builders.get().cloned(),
            pages,
        })
    }
}

struct BuildersOfOneSignIn {
    builders: Option<Weak<PageBuilders>>,
    pages: Arc<dyn Pages>,
}

impl BuildersOfOneSignIn {
    fn builders(&self) -> Result<PageBuilders, LedgerUnavailable> {
        let builders = self.builders.as_ref().and_then(Weak::upgrade);
        let builders = builders.ok_or(LedgerUnavailable)?;
        Ok(builders.asking(self.pages.clone()))
    }
}

fn asking(caller: &Caller) -> BuildersCaller {
    BuildersCaller {
        organization_id: caller.organization.clone(),
        principal_id: caller.principal.clone(),
        credential_id: caller.credential.clone(),
    }
}

fn has_live(decided: Result<(), BuildersProblem>) -> Result<bool, PageProblem> {
    match decided {
        Ok(()) => Ok(true),
        Err(BuildersProblem::Behind(_)) => Ok(false),
        Err(problem) => Err(unanswered(problem)),
    }
}

fn unanswered(problem: BuildersProblem) -> PageProblem {
    match problem {
        BuildersProblem::PageNotFound | BuildersProblem::Pages(PagesProblem::NotFound) => {
            PageProblem::PageNotFound
        }
        BuildersProblem::ArtifactNotFound => PageProblem::ArtifactNotFound,
        BuildersProblem::AnotherDraft | BuildersProblem::ReleaseNotFound => {
            PageProblem::ReleaseNotFound
        }
        BuildersProblem::VaultLocked | BuildersProblem::Pages(PagesProblem::Locked) => {
            PageProblem::Locked
        }
        BuildersProblem::Pages(PagesProblem::NotConnected) => PageProblem::NotConnected,
        BuildersProblem::Pages(PagesProblem::Forbidden) => PageProblem::NotAllowed,
        BuildersProblem::Pages(PagesProblem::PageStopped) => PageProblem::Stopped,
        BuildersProblem::Pages(_) => PageProblem::Unavailable,
        _ => PageProblem::StorageUnavailable,
    }
}

#[async_trait]
impl Builders for BuildersOfOneSignIn {
    async fn everyone(&self, page: &str) -> Vec<Builder> {
        let Ok(builders) = self.builders() else {
            return Vec::new();
        };
        builders
            .everyone(page)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter_map(|member| {
                Some(Builder {
                    role: member.role,
                    person: member.member,
                    account: member.account?,
                    name: Some(member.name).filter(|name| !name.is_empty()),
                })
            })
            .collect()
    }

    async fn has_what_is_live(
        &self,
        caller: &Caller,
        page: &Page,
        artifact: &str,
        version: u32,
    ) -> Result<bool, PageProblem> {
        has_live(
            self.builders()?
                .may_go_live(&asking(caller), page, artifact, version)
                .await,
        )
    }

    async fn release_has_what_is_live(
        &self,
        page: &Page,
        release: &str,
    ) -> Result<bool, PageProblem> {
        self.builders()?
            .draft_has_live(page, release)
            .await
            .map_err(unanswered)
    }

    async fn version_with(
        &self,
        caller: &Caller,
        page: &str,
        artifact: &str,
        release: &str,
    ) -> Result<Option<u32>, PageProblem> {
        self.builders()?
            .version_with(&asking(caller), page, artifact, release)
            .await
            .map_err(unanswered)
    }

    async fn made(&self, page: &str, release: &str, digest: &str) -> Result<(), LedgerUnavailable> {
        self.builders()?
            .made(page, release, digest)
            .await
            .map_err(|_| LedgerUnavailable)
    }

    async fn page_is_gone(&self, page: &str) -> Result<(), LedgerUnavailable> {
        self.builders()?
            .forget_page(page)
            .await
            .map_err(|_| LedgerUnavailable)
    }
}
