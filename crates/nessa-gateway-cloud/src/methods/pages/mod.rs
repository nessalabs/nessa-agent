mod asked;
mod building;
mod builds;
mod changes;
mod people;
mod reading;
mod refusals;
mod shown;

use std::sync::Arc;

use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_cloud::shapes::{PageChangeResult, PageErrorCode, PageSetServerUnlockParams};
use nessa_gateway_frame::Caller;
use nessa_publish::application::{Caller as PagesCaller, Pages};

use self::builds::{check_out, close_draft, copy, publish_draft, restore_save, saves, standing};
use self::changes::{
    delete, publish, replace_link, restore, set_access, set_live, set_options, take_down,
};
use self::people::{invite, people as listed_people, remove_person, set_role};
use self::reading::{find, list, read, releases, visits};
use self::refusals::own;
use super::answers;
use super::refusal::Refusal;

pub use building::{PageBuilderRoutes, PageBuilding, PageViews, PublishedViews, SignedInBuilding};

pub struct PagesArea {
    pub pages: Option<Arc<Pages>>,
    pub builders: Option<Arc<dyn PageBuilding>>,
}

answers! {
    PagesArea {
        PageList => list,
        PageFind => find,
        PageRead => read,
        PageReleases => releases,
        PageVisits => visits,
        PagePublish => publish,
        PageRestore => restore,
        PageSetAccess => set_access,
        PageReplaceLink => replace_link,
        PageSetOptions => set_options,
        PageSetLive => set_live,
        PageSetServerUnlock => set_server_unlock,
        PageTakeDown => take_down,
        PageDelete => delete,
        PageStanding => standing,
        PageCheckOut => check_out,
        PageCopy => copy,
        PagePublishDraft => publish_draft,
        PageCloseDraft => close_draft,
        PageSaves => saves,
        PageRestoreSave => restore_save,
        PagePeople => listed_people,
        PageInvite => invite,
        PageSetRole => set_role,
        PageRemovePerson => remove_person,
    }
}

impl PagesArea {
    fn pages(&self) -> Result<&Pages, Refusal> {
        self.pages
            .as_deref()
            .ok_or_else(|| own(PageErrorCode::NessaCloudNotConfigured))
    }

    fn building(&self) -> Result<&dyn PageBuilding, Refusal> {
        self.builders.as_deref().ok_or_else(not_available_yet)
    }
}

fn not_available_yet() -> Refusal {
    own(PageErrorCode::NotAvailableYet)
}

async fn set_server_unlock(
    _: &PagesArea,
    _: &Caller,
    _: PageSetServerUnlockParams,
) -> Result<PageChangeResult, Refusal> {
    Err(not_available_yet())
}

fn person(session: &AuthenticatedSession) -> PagesCaller {
    let context = session.context();
    PagesCaller {
        organization: context.organization_id().as_str().to_owned(),
        principal: context.principal_id().as_str().to_owned(),
        credential: context.credential_id().as_str().to_owned(),
        agent: None,
    }
}
