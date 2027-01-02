use std::collections::VecDeque;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_contract_sessions::methods::names::PROJECTS_FOLLOW_RULES;
use nessa_contract_sessions::shapes::ProjectRulesFollowed;
use nessa_conversation::application::{ConversationCaller, ConversationService, RuleChangeNotice};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::follows::{Admitted, FollowCheck};
use nessa_product_values::SharedRefusal;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};

use super::{not_admitted, FollowDoor};

pub(super) struct RulesCheck {
    pub door: Arc<dyn FollowDoor>,
}

#[async_trait]
impl FollowCheck for RulesCheck {
    type Proof = ();

    async fn check(&self, session: &AuthenticatedSession) -> Result<(), NotRead> {
        self.door.admit_rules(session).await.map_err(not_admitted)
    }
}

struct RulesWatch {
    service: Arc<ConversationService>,
    updates: broadcast::Receiver<RuleChangeNotice>,
    pending: VecDeque<RuleChangeNotice>,
    lagged: bool,
    closed: bool,
}

pub struct ProjectRulesFollow {
    watch: Option<RulesWatch>,
    revision: u64,
}

impl ProjectRulesFollow {
    pub fn new(service: Option<Arc<ConversationService>>) -> Self {
        let watch = service.map(|service| {
            let updates = service.subscribe_rule_changes();
            RulesWatch {
                service,
                updates,
                pending: VecDeque::new(),
                lagged: false,
                closed: false,
            }
        });
        Self { watch, revision: 0 }
    }
}

#[async_trait]
impl Followed for ProjectRulesFollow {
    type Caller = Admitted<()>;
    type Change = ProjectRulesFollowed;

    async fn changed(&mut self) -> Woken {
        let Some(watch) = self.watch.as_mut() else {
            return Woken::Closed;
        };
        if watch.closed {
            return Woken::Closed;
        }
        if !watch.pending.is_empty() || watch.lagged {
            return Woken::Changed;
        }
        match watch.updates.recv().await {
            Ok(notice) => {
                watch.pending.push_back(notice);
                Woken::Changed
            }
            Err(RecvError::Lagged(_)) => {
                watch.lagged = true;
                Woken::Changed
            }
            Err(RecvError::Closed) => {
                watch.closed = true;
                Woken::Closed
            }
        }
    }

    async fn read(
        &mut self,
        caller: &Admitted<()>,
        _: Option<&Place>,
    ) -> Result<Read<ProjectRulesFollowed>, NotRead> {
        let Some(watch) = self.watch.as_mut() else {
            return Err(NotRead::Refused(SharedRefusal::NotSupported.into()));
        };
        loop {
            match watch.updates.try_recv() {
                Ok(notice) => watch.pending.push_back(notice),
                Err(TryRecvError::Lagged(_)) => watch.lagged = true,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Closed) => {
                    watch.closed = true;
                    break;
                }
            }
        }
        let mut advanced = watch.lagged;
        watch.lagged = false;
        let session = &caller.session;
        let conversation_caller =
            ConversationCaller::signed_in(session, PROJECTS_FOLLOW_RULES.to_owned());
        while let Some(notice) = watch.pending.pop_front() {
            if advanced {
                continue;
            }
            if notice.organization_id != *session.context().organization_id() {
                continue;
            }
            if notice
                .owner_principal
                .as_ref()
                .is_some_and(|owner| owner != session.context().principal_id())
            {
                continue;
            }
            if watch
                .service
                .admits_rules_read(&conversation_caller, &notice.project_id)
                .await
                .map_err(|_| NotRead::Again(Some(SharedRefusal::Unavailable.into())))?
            {
                advanced = true;
            }
        }
        if advanced {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(Read::picture(ProjectRulesFollowed {
            revision: self.revision,
        }))
    }
}
