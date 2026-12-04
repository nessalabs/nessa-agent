use super::org_link::ServiceLinks;
use super::socket::{failure, is_guest, success};
use super::state::{GuestRoutes, ProductRouteState};
use crate::conversation::application::ConversationService;
use crate::timer::clock;
use nessa_auth::adapters::org_statement::open;
use nessa_auth::application::ports::Clock;
use nessa_auth::application::session::{
    AuthenticatedSession, EnterGuestSession, GuestEntry, GuestRefusal,
};
use nessa_auth::domain::org_statement::StatementRefusal;
use nessa_protocol::product::generated::{GuestErrorCode, GuestRefreshParams, GuestRefreshResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use std::{sync::Arc, time::Duration};

const SETTLE_AT_MOST: Duration = Duration::from_secs(60);

pub(super) async fn refresh(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> OutgoingMessage {
    match refreshed(state, session, frame).await {
        Ok(until_ms) => success(&frame.id, &GuestRefreshResult { until_ms }),
        Err(code) => failure(&frame.id, code.as_str()),
    }
}

async fn refreshed(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<u64, GuestErrorCode> {
    let guests = state
        .accounts
        .guests
        .as_ref()
        .filter(|_| is_guest(session))
        .ok_or(GuestErrorCode::NotAGuest)?;
    let params: GuestRefreshParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| GuestErrorCode::InvalidRequest)?;
    let statement = open(&params.statement).map_err(statement_code)?;
    let journal = state
        .accounts
        .sessions
        .clone()
        .ok_or(GuestErrorCode::GuestSessionEnded)?;
    let credential = session.context().credential_id().clone();
    let state = state.clone();
    let roster = Arc::clone(&guests.roster);
    let guests = Arc::clone(guests);
    roster
        .transact(move |transition| async move {
            let held = guests
                .roster
                .current_by_credential(&credential)
                .ok_or(GuestErrorCode::GuestSessionEnded)?;
            let service = state
                .conversation
                .service
                .as_ref()
                .ok_or(GuestErrorCode::GuestSessionEnded)?;
            let next = EnterGuestSession {
                links: &ServiceLinks(service),
                clock: state.clock.as_ref(),
                this_gateway: &guests.this_gateway,
                organization: &guests.organization,
                audience: &state.audience,
                journal: journal.as_ref(),
                held: guests.roster.as_ref(),
            }
            .execute(&statement, held.guest_key(), GuestEntry::Refresh(&held))
            .await
            .map_err(|refusal| match refusal {
                GuestRefusal::Statement(refusal) => statement_code(refusal),
                GuestRefusal::NotLinked | GuestRefusal::Unavailable => {
                    GuestErrorCode::GuestSessionEnded
                }
            })?;
            let until_ms = next.until_ms();
            if !guests
                .roster
                .refresh_by_credential(&transition, &credential, next)
            {
                return Err(GuestErrorCode::GuestSessionEnded);
            }
            Ok(until_ms)
        })
        .await
}

fn statement_code(refusal: StatementRefusal) -> GuestErrorCode {
    match refusal {
        StatementRefusal::Malformed => GuestErrorCode::StatementMalformed,
        StatementRefusal::BadSignature => GuestErrorCode::StatementBadSignature,
        StatementRefusal::WrongKind => GuestErrorCode::StatementWrongKind,
        StatementRefusal::UnknownSigner => GuestErrorCode::StatementUnknownSigner,
        StatementRefusal::OtherOrganization => GuestErrorCode::StatementOtherOrganization,
        StatementRefusal::OtherGateway => GuestErrorCode::StatementOtherGateway,
        StatementRefusal::OtherKey => GuestErrorCode::StatementOtherKey,
        StatementRefusal::NotYetValid => GuestErrorCode::StatementNotYetValid,
        StatementRefusal::Expired => GuestErrorCode::StatementExpired,
        StatementRefusal::TooLong => GuestErrorCode::StatementTooLong,
        StatementRefusal::Older => GuestErrorCode::StatementOlder,
    }
}

pub fn follow_guests(
    guests: &Arc<GuestRoutes>,
    service: ConversationService,
    wall: Arc<dyn Clock>,
) {
    let roster = Arc::downgrade(&guests.roster);
    let mut changes = guests.roster.changes();
    tokio::spawn(async move {
        loop {
            let Some(held) = roster.upgrade() else {
                return;
            };
            let wait = held
                .earliest_until_ms()
                .map(|until| {
                    Duration::from_millis(
                        until
                            .saturating_sub(wall.unix_milliseconds())
                            .saturating_add(1),
                    )
                })
                .map_or(SETTLE_AT_MOST, |wait| wait.min(SETTLE_AT_MOST));
            drop(held);
            service.wake_shared_turns();
            tokio::select! {
                changed = changes.changed() => if changed.is_err() { return },
                () = clock::sleep(wait) => {}
            }
        }
    });
}
