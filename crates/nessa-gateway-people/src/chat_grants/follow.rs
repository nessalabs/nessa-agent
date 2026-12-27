use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_people::methods::names::GRANTS_FOLLOW;
use nessa_contract_people::shapes::{GrantFollowed, GrantHeld, GrantsFollowParams};
use nessa_conversation::application::{
    binding_of, GrantLogPlace, ReceiverAuthority, ShareGrants,
};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Row, Then, Woken};
use nessa_gateway_frame::{none_is_null, FollowAsk, OpensFollows, ReadyFollow};
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::read_scope::ReadRefusal;
use tokio::sync::watch;

pub struct GrantsFollow {
    kept: Option<(Arc<dyn ReceiverAuthority>, Arc<dyn ShareGrants>)>,
}

impl GrantsFollow {
    pub fn new(kept: Option<(Arc<dyn ReceiverAuthority>, Arc<dyn ShareGrants>)>) -> Self {
        Self { kept }
    }
}

struct Kept {
    receivers: Arc<dyn ReceiverAuthority>,
    grants: Arc<dyn ShareGrants>,
    changes: watch::Receiver<u64>,
}

pub struct Grants {
    kept: Option<Kept>,
}

impl Grants {
    pub fn new(kept: Option<(Arc<dyn ReceiverAuthority>, Arc<dyn ShareGrants>)>) -> Self {
        Self {
            kept: kept.map(|(receivers, grants)| Kept {
                changes: grants.grant_log_changes(),
                receivers,
                grants,
            }),
        }
    }
}

#[async_trait]
impl Followed for Grants {
    type Caller = AuthenticatedSession;
    type Change = GrantFollowed;

    async fn changed(&mut self) -> Woken {
        let Some(kept) = &mut self.kept else {
            return Woken::Closed;
        };
        match kept.changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        session: &AuthenticatedSession,
        after: Option<&Place>,
    ) -> Result<Read<GrantFollowed>, NotRead> {
        let never = || NotRead::Refused(SharedRefusal::NotSupported.into());
        let kept = self.kept.as_ref().ok_or_else(never)?;
        let receiver = binding_of(kept.receivers.as_ref(), session.context())
            .await
            .map_err(refusal_not_read)?
            .ok_or_else(|| NotRead::Refused(SharedRefusal::NotAllowed.into()))?
            .receiver_id;
        let read = kept
            .grants
            .grant_log_since(&receiver, after.and_then(position))
            .await
            .map_err(|_| NotRead::Again(Some(SharedRefusal::Unavailable.into())))?;
        let incarnation = &read.head.incarnation;
        let place = |position: u64| Place::new(format!("{incarnation}:{position}"));
        let changes = read.entries.iter().map(|entry| Row {
            change: GrantFollowed {
                session_id: entry.conversation_id.clone(),
                grant: entry.held.as_ref().map(|held| GrantHeld {
                    capabilities: held.capabilities.clone(),
                    revision: held.policy_revision.to_string(),
                }),
            },
            place: entry.position.map(place),
        });
        Ok(Read {
            start: read.start,
            changes: changes.collect(),
            then: Then::Rest {
                place: Some(place(read.head.position)),
                facts: Vec::new(),
                look_again: None,
            },
        })
    }
}

impl OpensFollows for GrantsFollow {
    fn methods(&self) -> &'static [&'static str] {
        &[GRANTS_FOLLOW]
    }

    fn open(&self, ask: FollowAsk) -> Result<ReadyFollow, &'static str> {
        if ask.method != GRANTS_FOLLOW {
            return Err(SharedRefusal::NotSupported.code());
        }
        none_is_null(&ask.params, &["after"])?;
        let follow: GrantsFollowParams = serde_json::from_value(ask.params)
            .map_err(|_| SharedRefusal::InvalidRequest.code())?;
        Ok(ReadyFollow::new(
            follow.follow_id,
            follow.after,
            Grants::new(self.kept.clone()),
        ))
    }
}

fn refusal_not_read(refusal: ReadRefusal) -> NotRead {
    match refusal {
        ReadRefusal::Unauthorized => NotRead::Refused(SharedRefusal::NotSignedIn.into()),
        ReadRefusal::Unverifiable => NotRead::Again(Some(SharedRefusal::Busy.into())),
        ReadRefusal::WrongOwner
        | ReadRefusal::InvalidRequest
        | ReadRefusal::Forbidden
        | ReadRefusal::WrongReceiver
        | ReadRefusal::StaleEpoch => NotRead::Refused(SharedRefusal::NotAllowed.into()),
    }
}

fn position(place: &Place) -> Option<GrantLogPlace> {
    let (incarnation, position) = place.as_str().rsplit_once(':')?;
    Some(GrantLogPlace {
        incarnation: incarnation.to_owned(),
        position: position.parse().ok()?,
    })
}
