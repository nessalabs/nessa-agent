use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth_ports::application::session::{AuthenticatedSession, VISITOR_CREDENTIAL_PREFIX};
use nessa_bookmarks::application::{Admission, PeoplesBookmarks};
use nessa_bookmarks::domain::Owner;
use nessa_contract_desk::methods::names::BOOKMARKS_FOLLOW;
use nessa_contract_desk::shapes::{BookmarksFollowParams, BookmarksFollowed};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::{FollowAsk, OpensFollows, ReadyFollow};
use nessa_product_values::{ErrorCode, SharedRefusal};
use tokio::sync::watch;

use super::{admit, unavailable, wire};

const GATHERS: Duration = Duration::from_millis(50);

pub struct BookmarkFollows {
    bookmarks: Option<Arc<PeoplesBookmarks>>,
}

impl BookmarkFollows {
    pub fn new(bookmarks: Option<Arc<PeoplesBookmarks>>) -> Self {
        Self { bookmarks }
    }
}

impl OpensFollows for BookmarkFollows {
    fn methods(&self) -> &'static [&'static str] {
        &[BOOKMARKS_FOLLOW]
    }

    fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
        let context = ask.session.context();
        let credential = context.credential_id().as_str();
        let admission = if ask.app.is_some() {
            Admission::App
        } else if credential.starts_with(VISITOR_CREDENTIAL_PREFIX) {
            Admission::Visitor
        } else {
            Admission::Owner
        };
        let follow: BookmarksFollowParams =
            serde_json::from_value(ask.params).map_err(|_| SharedRefusal::InvalidRequest.code())?;
        let bookmarks = self.bookmarks.clone();
        let bookmarks = bookmarks.ok_or_else(|| SharedRefusal::NotSupported.code())?;
        let owner = Owner {
            organization: context.organization_id().as_str().into(),
            person: ask.person.as_str().into(),
        };
        admit(&bookmarks, &owner, ask.person.as_str(), admission).map_err(|why| why.code())?;
        let source = Following {
            changes: bookmarks.changes(),
            bookmarks,
            owner,
        };
        Ok(ReadyFollow::new(follow.follow_id, None, source))
    }
}

struct Following {
    bookmarks: Arc<PeoplesBookmarks>,
    changes: watch::Receiver<u64>,
    owner: Owner,
}

#[async_trait]
impl Followed for Following {
    type Caller = AuthenticatedSession;
    type Change = BookmarksFollowed;

    async fn changed(&mut self) -> Woken {
        match self.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        _: &AuthenticatedSession,
        _: Option<&Place>,
    ) -> Result<Read<BookmarksFollowed>, NotRead> {
        let kept = self.bookmarks.read(&self.owner).await;
        let kept = kept.map_err(|why| NotRead::Again(Some(unavailable(&why).into())))?;
        Ok(Read::whole(wire::parts(&kept)))
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}
