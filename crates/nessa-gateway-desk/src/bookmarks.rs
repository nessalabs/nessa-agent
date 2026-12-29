mod following;
pub mod wire;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_bookmarks::application::{By, PeoplesBookmarks, StoreProblem};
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
        if !matches!(caller.admitted_as(), AdmittedAs::Owner) {
            return Err(SharedRefusal::NotAllowed);
        }
        let owner = Owner {
            organization: caller.organization().as_str().into(),
            person: caller.principal().as_str().into(),
        };
        let bookmarks = self.bookmarks.as_ref().ok_or(SharedRefusal::NotSupported)?;
        Ok((bookmarks, owner))
    }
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
