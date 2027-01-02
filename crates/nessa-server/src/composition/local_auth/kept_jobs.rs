use std::sync::Arc;

use nessa_auth::{application::ports::Clock, domain::OrganizationId};
use nessa_conversation::application::ConversationService;
use nessa_deployment::application::{each_run, Job, Scheduler};
use nessa_enterprise::link::{
    application::{LinkedOrganization, ViewCache},
    visitor::{run_age_timer, sharing_out_now, VisitorRoster},
};
use nessa_gateway::product::{follow_guests, GuestRoutes};
use nessa_gateway_people::EnterpriseOffers;

use super::SystemClock;

pub(super) async fn reconcile_offers(
    scheduler: &dyn Scheduler,
    offers: Arc<EnterpriseOffers>,
    service: Arc<ConversationService>,
    organization: OrganizationId,
    clock: Arc<dyn Clock>,
) {
    let restored = move || {
        offers
            .clone()
            .restore_and_follow(service.clone(), organization.clone(), clock.clone())
    };
    let mut first: Option<Job> = Some(Box::pin(restored().await));
    scheduler.keep(
        "enterprise_offer_reconcile",
        Box::new(move || {
            let restored = restored();
            first
                .take()
                .unwrap_or_else(|| Box::pin(async move { restored.await.await }))
        }),
    );
}

pub(super) fn keep_visitor_ages(
    scheduler: &dyn Scheduler,
    roster: &Arc<VisitorRoster>,
    views: Arc<ViewCache>,
    clock: Arc<dyn Clock>,
    linked: Arc<LinkedOrganization>,
) {
    let started = roster.clone();
    let started = Box::pin(async move { started.mark_started().await });
    scheduler.once("visitor_roster_started", started);
    let ages = (roster.clone(), views, clock, linked);
    scheduler.keep(
        "visitor_age_timer",
        each_run(ages, |(roster, views, clock, linked)| {
            run_age_timer(roster, views, clock, move || {
                let linked = linked.clone();
                async move { sharing_out_now(&linked).await }
            })
        }),
    );
}

pub(super) fn keep_following_guests(
    scheduler: &dyn Scheduler,
    guests: &Arc<GuestRoutes>,
    service: ConversationService,
) {
    let follows = (Arc::downgrade(guests), service);
    scheduler.keep(
        "follow_guests",
        each_run(follows, |(guests, service)| async move {
            if let Some(guests) = guests.upgrade() {
                follow_guests(guests, service, Arc::new(SystemClock)).await;
            }
        }),
    );
}

#[cfg(unix)]
pub(super) fn look_at_chats_elsewhere(
    scheduler: &dyn Scheduler,
    away: &super::super::away::Away,
    moving: &super::super::away::Moving,
) {
    use super::super::away::LONGEST_LOOK;

    scheduler.keep(
        "away_threads",
        each_run(away.threads.clone(), |threads| threads.keep_looking()),
    );
    scheduler.keep(
        "own_copies",
        each_run(away.own.clone(), |own| own.keep_looking(LONGEST_LOOK)),
    );
    let moves = (moving.moves.clone(), moving.copies.clone());
    scheduler.keep(
        "moved_chats",
        each_run(moves, |(moves, copies)| moves.keep_looking(copies)),
    );
    scheduler.keep(
        "linked_folders",
        each_run(moving.folders.clone(), |folders| folders.keep_serving()),
    );
}
