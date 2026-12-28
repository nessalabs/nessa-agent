use nessa_cloud_contract::PageKind;
use nessa_publish_core::{content::kind_of, is_first};

use super::{
    publishing::{now, page_kind},
    Caller, PageView, Pages,
};
use crate::domain::PageProblem;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub title: String,
    pub kind: PageKind,
    pub account: String,
    pub username: Option<String>,
    pub needs_username: bool,
    pub first: bool,
    pub page: Option<PageView>,
}

impl Pages {
    pub async fn offer(
        &self,
        caller: &Caller,
        artifact: &str,
        version: u32,
    ) -> Result<Offer, PageProblem> {
        let session = self.session().await?;
        let held = self
            .world
            .artifacts
            .version(caller, artifact, version)
            .await?;
        let kind = kind_of(&held.media_type)
            .map(page_kind)
            .ok_or(PageProblem::NotPublishable)?;
        let page = self.find_in(&session, caller, artifact).await?;
        Ok(Offer {
            account: session.account.id,
            first: is_first(page.as_ref().map(|view| now(&view.page))),
            title: held.title,
            kind,
            username: session.account.username,
            needs_username: session.account.needs_username,
            page,
        })
    }
}
