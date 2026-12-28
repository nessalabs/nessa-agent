use async_trait::async_trait;
use nessa_auth::{
    application::{
        authorization::AuthorizeAction,
        ports::{AccessError, Clock, Decision},
        session::{AuthenticatedSession, StandingSession},
    },
    domain::{Action, CredentialId},
};
use nessa_away::{application::Handovers, domain::AwayError};
use nessa_conversation::application::{
    AdmitOwnerPhoneReader, ConversationCaller, ConversationError, ConversationService, ListScope,
    Reader, TurnStanding,
};
use nessa_device_pairing::alerts::application::AlertKind;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_machines::phone_alerts::{Moment, PhoneSees, Unreadable, Waiting};
use nessa_session_view::{domain::ConversationId, read_scope::ReadRefusal};
use nessa_timer::clock::{now, Instant};
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::Mutex;
use uuid::Uuid;

const SURFACE: &str = "phone_alerts";
const READS_CHATS: &str = "sessions.read";
const ASKS_AGAIN_AFTER: Duration = Duration::from_secs(60);

pub(super) struct OwnerSees {
    product: ProductRouteState,
    service: Arc<ConversationService>,
    clock: Arc<dyn Clock>,
    offers: Option<Offers>,
}

struct Offers {
    handovers: Arc<Handovers>,
    changed: AtomicBool,
    last: Mutex<LastOffers>,
}

#[derive(Default)]
struct LastOffers {
    known: Option<BTreeSet<String>>,
    failed_at: Option<Instant>,
}

impl Offers {
    async fn now(&self) -> Option<BTreeSet<String>> {
        let mut last = self.last.lock().await;
        let waits = last
            .failed_at
            .is_some_and(|at| now().duration_since(at) < ASKS_AGAIN_AFTER);
        if waits || !self.changed.swap(false, Ordering::SeqCst) {
            return last.known.clone();
        }
        match self.handovers.received().await {
            Ok(received) => {
                last.failed_at = None;
                if received.is_whole {
                    let ids = received.items.into_iter().map(|one| one.between.invitation);
                    last.known = Some(ids.collect());
                }
            }
            Err(error) => {
                if !matches!(error, AwayError::NoSignIn(_)) {
                    tracing::debug!(word = error.word(), "offered chats can't be read");
                }
                self.changed.store(true, Ordering::SeqCst);
                last.failed_at = Some(now());
            }
        }
        last.known.clone()
    }
}

fn is_over(error: &AccessError) -> bool {
    matches!(
        error,
        AccessError::CredentialRevoked
            | AccessError::CredentialExpired
            | AccessError::InvalidCredential
            | AccessError::InactiveMembership
            | AccessError::Denied
    )
}

fn unreadable<E>(_: E) -> Unreadable {
    Unreadable
}

fn seen_by(session: &AuthenticatedSession) -> ConversationCaller {
    let context = session.context();
    ConversationCaller {
        organization_id: context.organization_id().clone(),
        principal_id: context.principal_id().clone(),
        surface_id: SURFACE.to_owned(),
        action_id: Uuid::new_v4().to_string(),
        person: None,
    }
}

impl OwnerSees {
    pub(super) fn of(
        product: &ProductRouteState,
        handovers: Option<Arc<Handovers>>,
        clock: &Arc<dyn Clock>,
    ) -> Option<Self> {
        Some(Self {
            service: product.conversation.service.clone()?,
            product: product.clone(),
            clock: clock.clone(),
            offers: handovers.map(|handovers| Offers {
                handovers,
                changed: AtomicBool::new(true),
                last: Mutex::default(),
            }),
        })
    }

    pub(super) fn offers_changed(&self) {
        if let Some(offers) = &self.offers {
            offers.changed.store(true, Ordering::SeqCst);
        }
    }

    async fn session(
        &self,
        phone: &CredentialId,
    ) -> Result<Option<AuthenticatedSession>, Unreadable> {
        let product = &self.product;
        let standing = StandingSession {
            policy: product.policy.as_ref(),
            access: product.access.as_ref(),
            clock: self.clock.as_ref(),
        };
        let session = match standing.execute(phone, product.audience()).await {
            Ok((session, _)) => session,
            Err(error) if is_over(&error) => return Ok(None),
            Err(_) => return Err(Unreadable),
        };
        let reads = AuthorizeAction {
            access: product.access.as_ref(),
            clock: self.clock.as_ref(),
            policy: product.policy.as_ref(),
        };
        let action = Action::new(READS_CHATS).map_err(unreadable)?;
        match reads.execute(&session, &action, &product.gateway).await {
            Ok(Decision::Allow) => {}
            Ok(Decision::Deny) => return Ok(None),
            Err(_) => return Err(Unreadable),
        }
        let phone = AdmitOwnerPhoneReader {
            purposes: product.owner_phone.purpose.as_ref(),
            holding: product.owner_phone.receivers.as_deref(),
            clock: self.clock.as_ref(),
            gateway: &product.gateway,
            policy: product.owner_phone.policy.clone(),
            access_policy: product.reads.conversation_access.clone(),
        };
        match phone.execute(&session).await {
            Ok(phone) => Ok(phone.map(|_| session)),
            Err(ReadRefusal::Unverifiable) => Err(Unreadable),
            Err(_) => Ok(None),
        }
    }
}

#[async_trait]
impl PhoneSees for OwnerSees {
    async fn moment(&self, phone: &CredentialId) -> Result<Option<Moment>, Unreadable> {
        let Some(session) = self.session(phone).await? else {
            return Ok(None);
        };
        let scope = ListScope {
            reader: &Reader::Owner,
            owner: session.context().principal_id(),
            policy: None,
        };
        let open = self.service.open_conversations().await;
        let rows = self
            .service
            .open_rows(seen_by(&session), false, &scope, &open);
        let rows = rows.await.map_err(unreadable)?;
        let mut moment = Moment::default();
        for row in rows {
            let chat = row.entry;
            let id = chat.conversation_id;
            let ask = chat.ask.filter(|ask| !ask.is_screening());
            let asks = ask.map(|ask| format!("ask/{}", ask.ask_id));
            let questions = chat.questions.into_iter();
            let questions = questions.map(|one| format!("question/{}", one.question));
            let reviews = row
                .reviews
                .into_iter()
                .map(|one| format!("{}/{}", one.execution, one.permission));
            let asked = asks.into_iter().chain(questions).chain(reviews);
            moment.waiting.extend(asked.map(|asked| Waiting {
                chat: id.clone(),
                asked,
            }));
            if let Some(ended_ms) = row.ended_ms {
                moment.ended.insert(id.clone(), ended_ms);
            }
            if chat.running {
                moment.running.insert(id);
            }
        }
        if let Some(offers) = &self.offers {
            moment.offered = offers.now().await;
        }
        Ok(Some(moment))
    }

    async fn ended(
        &self,
        phone: &CredentialId,
        chat: &str,
    ) -> Result<Option<AlertKind>, Unreadable> {
        let Some(session) = self.session(phone).await? else {
            return Ok(None);
        };
        let chat = ConversationId::new(chat).map_err(unreadable)?;
        let standing = self
            .service
            .last_turn_standing(&chat, &seen_by(&session))
            .await;
        match standing {
            Ok(TurnStanding::Ended { outcome, .. }) => Ok(match outcome {
                "completed" => Some(AlertKind::Finished),
                "cancelled" => None,
                _ => Some(AlertKind::Failed),
            }),
            Ok(_) | Err(ConversationError::NotFound) => Ok(None),
            Err(_) => Err(Unreadable),
        }
    }
}
