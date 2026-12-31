use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth_ports::application::session::{AuthenticatedSession, VISITOR_CREDENTIAL_PREFIX};
use nessa_contract_desk::methods::names::REMINDERS_FOLLOW;
use nessa_contract_desk::shapes::{RemindersFollowParams, RemindersFollowed};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::{FollowAsk, OpensFollows, ReadyFollow};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_reminders::{Admission, Owner, PeoplesReminders};
use tokio::sync::watch;

use super::{admit, items, unavailable};

const GATHERS: Duration = Duration::from_millis(50);

pub struct ReminderFollows {
    reminders: Option<Arc<PeoplesReminders>>,
}

impl ReminderFollows {
    pub fn new(reminders: Option<Arc<PeoplesReminders>>) -> Self {
        Self { reminders }
    }
}

impl OpensFollows for ReminderFollows {
    fn methods(&self) -> &'static [&'static str] {
        &[REMINDERS_FOLLOW]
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
        let follow: RemindersFollowParams =
            serde_json::from_value(ask.params).map_err(|_| SharedRefusal::InvalidRequest.code())?;
        let reminders = self.reminders.clone();
        let reminders = reminders.ok_or_else(|| SharedRefusal::NotSupported.code())?;
        let owner = Owner {
            organization: context.organization_id().as_str().into(),
            person: ask.person.as_str().into(),
        };
        admit(&reminders, &owner, admission).map_err(|why| why.code())?;
        let source = Following {
            changes: reminders.changes(),
            reminders,
            owner,
        };
        Ok(ReadyFollow::new(follow.follow_id, None, source))
    }
}

struct Following {
    reminders: Arc<PeoplesReminders>,
    changes: watch::Receiver<u64>,
    owner: Owner,
}

#[async_trait]
impl Followed for Following {
    type Caller = AuthenticatedSession;
    type Change = RemindersFollowed;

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
    ) -> Result<Read<RemindersFollowed>, NotRead> {
        let kept = self.reminders.read(&self.owner).await;
        let kept = kept.map_err(|why| NotRead::Again(Some(unavailable(&why).into())))?;
        let revision = kept.revision;
        let items = items(kept);
        Ok(Read::whole(vec![RemindersFollowed { revision, items }]))
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}
