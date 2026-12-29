mod following;
pub mod wire;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_bookmarks::application::{Admission, By, PeoplesBookmarks, StoreProblem};
use nessa_bookmarks::domain::Owner;
use nessa_contract_desk::methods::{
    BookmarksChange, BookmarksChangeError, BookmarksList, BookmarksListError,
};
use nessa_contract_desk::shapes::{
    BookmarksChangeParams, BookmarksChangeResult, BookmarksListParams, BookmarksListResult,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::{SharedRefusal, MAX_REQUEST_ID_BYTES};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

pub use following::BookmarkFollows;

pub struct BookmarksArea {
    bookmarks: Option<Arc<PeoplesBookmarks>>,
}

impl BookmarksArea {
    pub fn new(bookmarks: Option<Arc<PeoplesBookmarks>>) -> Arc<Self> {
        Arc::new(Self { bookmarks })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<BookmarksList, _>(self)
            .on::<BookmarksChange, _>(self)
    }

    fn open(&self, caller: &Caller) -> Result<(&PeoplesBookmarks, Owner), SharedRefusal> {
        let owner = Owner {
            organization: caller.organization().as_str().into(),
            person: caller.principal().as_str().into(),
        };
        let bookmarks = self.bookmarks.as_ref().ok_or(SharedRefusal::NotSupported)?;
        let who = caller.principal().as_str();
        admit(bookmarks, &owner, who, admission(caller.admitted_as()))?;
        Ok((bookmarks, owner))
    }
}

fn admission(admitted_as: &AdmittedAs) -> Admission {
    match admitted_as {
        AdmittedAs::Owner => Admission::Owner,
        AdmittedAs::Grant { .. } => Admission::Grant,
        AdmittedAs::Share { .. } => Admission::Share,
        AdmittedAs::Visitor { .. } => Admission::Visitor,
        AdmittedAs::App { .. } => Admission::App,
    }
}

fn admit(
    bookmarks: &PeoplesBookmarks,
    owner: &Owner,
    who: &str,
    admission: Admission,
) -> Result<(), SharedRefusal> {
    let decided = bookmarks.may_use(owner, who, admission);
    let decided = decided.map_err(|_| SharedRefusal::Unavailable)?;
    if decided.allowed {
        return Ok(());
    }
    tracing::info!(?admission, policies = ?decided.policies, "bookmarks were refused");
    Err(SharedRefusal::NotAllowed)
}

fn unavailable(StoreProblem(why): &StoreProblem) -> SharedRefusal {
    tracing::warn!(%why, "bookmarks could not be read");
    SharedRefusal::Unavailable
}

#[async_trait]
impl Handle<BookmarksList> for BookmarksArea {
    async fn handle(
        &self,
        caller: &Caller,
        BookmarksListParams { after }: BookmarksListParams,
    ) -> Result<BookmarksListResult, Refused<BookmarksListError>> {
        let (bookmarks, owner) = self.open(caller).map_err(Refused::Shared)?;
        let kept = bookmarks.read(&owner).await;
        let kept = kept.map_err(|why| Refused::Shared(unavailable(&why)))?;
        wire::page(&kept, after.as_deref(), LISTED_ROOM_BYTES).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<BookmarksChange> for BookmarksArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BookmarksChangeParams,
    ) -> Result<BookmarksChangeResult, Refused<BookmarksChangeError>> {
        let (bookmarks, owner) = self.open(caller).map_err(Refused::Shared)?;
        let invalid = || Refused::Shared(SharedRefusal::InvalidRequest);
        if !(1..=MAX_REQUEST_ID_BYTES).contains(&params.request_id.len()) {
            return Err(invalid());
        }
        let steps = wire::steps(params.steps).map_err(|_| invalid())?;
        let by = By {
            who: caller.principal().as_str().into(),
            request: params.request_id,
            agent: None,
        };
        let done = bookmarks.change(&owner, &by, params.if_revision, steps);
        let done = done.await.map_err(|why| wire::refusal(why).0)?;
        Ok(wire::changed(done))
    }
}
