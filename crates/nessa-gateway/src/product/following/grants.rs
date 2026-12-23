use super::access::{not_admitted, request_turn};
use crate::conversation::application::{GrantLogPlace, ShareGrants};
use crate::product::{read_access::paired_receiver, state::ProductRouteState};
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Row, Then, Woken};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{GrantFollowed, GrantHeld};
use std::sync::Arc;
use tokio::sync::watch;

struct Kept {
    grants: Arc<dyn ShareGrants>,
    changes: watch::Receiver<u64>,
}

pub(in crate::product) struct Grants {
    state: ProductRouteState,
    kept: Option<Kept>,
}

impl Grants {
    pub(in crate::product) fn new(state: &ProductRouteState) -> Self {
        let reads = state.reads.passive_read.clone();
        Self {
            state: state.clone(),
            kept: reads.map(|(_, _, grants)| Kept {
                changes: grants.grant_log_changes(),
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
        let grants = &self.kept.as_ref().ok_or_else(never)?.grants;
        let _turn = request_turn(&self.state).await?;
        let receiver = paired_receiver(&self.state, session)
            .await
            .map_err(not_admitted)?
            .ok_or_else(|| not_admitted("forbidden"))?;
        let read = grants
            .grant_log_since(&receiver, after.and_then(position))
            .await
            .map_err(|_| NotRead::Again(Some(SharedRefusal::Unavailable.into())))?;
        let incarnation = &read.head.incarnation;
        let place = |position: u64| Place::new(format!("{incarnation}:{position}"));
        let changes = read.entries.iter().map(|entry| Row {
            change: GrantFollowed {
                conversation_id: entry.conversation_id.clone(),
                grant: entry.held.as_ref().map(|held| GrantHeld {
                    capabilities: held.capabilities.clone(),
                    policy_revision: held.policy_revision.to_string(),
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

fn position(place: &Place) -> Option<GrantLogPlace> {
    let (incarnation, position) = place.as_str().rsplit_once(':')?;
    Some(GrantLogPlace {
        incarnation: incarnation.to_owned(),
        position: position.parse().ok()?,
    })
}
