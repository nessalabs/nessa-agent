use super::*;
use crate::application::mcp_apps::{
    ContextDrop, DroppedContexts, McpAppAsk, McpAppAuditPhase, McpAppAuditRecord, McpAppInitiator,
    McpAppRef, McpAppWithdrawal,
};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{AppModelContext, McpAppSource},
    tools::{McpTool, ToolCallId},
};
use nessa_auth_ports::domain::OrganizationId;
use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn app(instance: &str) -> McpAppRef {
    McpAppRef {
        execution_id: "e1".into(),
        tool_id: "t1".into(),
        instance_id: instance.into(),
    }
}

fn person() -> ReviewAnswerer {
    ReviewAnswerer {
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "desktop".into(),
        request_id: "answer-1".into(),
        owner: true,
    }
}

fn releaser() -> McpAppInitiator {
    McpAppInitiator::Person {
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "pane".into(),
        request_id: "release-1".into(),
    }
}

const EPOCH: u64 = 1;

#[derive(Default)]
struct Reported(Mutex<Vec<McpAppAuditRecord>>);
impl DroppedContexts for Reported {
    fn context_dropped(&self, record: McpAppAuditRecord) {
        self.0.lock().unwrap().push(record);
    }
}
impl Reported {
    fn take(&self) -> Vec<(String, ContextDrop, McpAppInitiator)> {
        std::mem::take(&mut *self.0.lock().unwrap())
            .into_iter()
            .map(|record| match record.phase {
                McpAppAuditPhase::ContextDropped { cause } => {
                    (record.call_id, cause, record.initiator)
                }
                other => panic!("reported as a drop: {other:?}"),
            })
            .collect()
    }
}

fn unopened() -> (Arc<AppReviews>, Arc<Reported>) {
    let reported = Arc::new(Reported::default());
    (
        Arc::new(AppReviews::new(reported.clone(), Arc::new(|| {}))),
        reported,
    )
}

#[tokio::test]
async fn each_change_to_the_open_reviews_is_told_and_nothing_else() {
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = told.clone();
    let reviews = Arc::new(AppReviews::new(
        Arc::new(Reported::default()),
        Arc::new(move || {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }),
    ));
    let count = || told.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(reviews.begin(), EPOCH);
    assert_eq!(count(), 1, "an opening begun");
    let answered = open(&reviews, "i1").unwrap();
    assert_eq!(count(), 2, "a review opened");
    let id = answered.permission_id.clone();
    assert_eq!(
        reviews.answer("e1", &id, &key_of(&reviews, &id), ALLOW, person()),
        ReviewAnswer::Ended
    );
    assert_eq!(count(), 3, "a review answered");
    assert_eq!(
        reviews.answer("e1", &id, &key_of(&reviews, &id), ALLOW, person()),
        ReviewAnswer::NotAnAppReview
    );
    reviews.withdraw("not-a-review");
    assert_eq!(count(), 3, "nothing changed, nothing told");
    let withdrawn = open(&reviews, "i1").unwrap();
    reviews.withdraw(&withdrawn.permission_id);
    assert_eq!(count(), 5, "opened, then withdrawn");
    let _released = open(&reviews, "i2").unwrap();
    reviews.release_app(&app("i2"), &McpAppInitiator::System, || {});
    assert_eq!(count(), 7, "opened, then its app released");
    let _ended = open(&reviews, "i1").unwrap();
    reviews.end(EPOCH, &McpAppInitiator::System, || {});
    assert_eq!(count(), 9, "opened, then its opening ended");
}

fn reporting() -> (Arc<AppReviews>, Arc<Reported>) {
    let (reviews, reported) = unopened();
    assert_eq!(reviews.begin(), EPOCH);
    assert!(reported.take().is_empty());
    (reviews, reported)
}

fn key_of(reviews: &AppReviews, permission: &str) -> String {
    reviews
        .reviews()
        .into_iter()
        .find(|review| review.permission_id == permission)
        .map_or_else(|| "0".repeat(32), |review| review.review)
}

fn reviews() -> Arc<AppReviews> {
    reporting().0
}

fn open(reviews: &Arc<AppReviews>, instance: &str) -> Result<Waiting, ReviewRefusal> {
    reviews.open(
        EPOCH,
        new_review_id(),
        ReviewAsk::RunTool,
        &app(instance),
        "charts",
        "delete_rows",
        "{}",
    )
}

#[tokio::test]
async fn a_review_is_shown_with_its_app_origin_and_ends_as_answered() {
    let reviews = reviews();
    let waiting = reviews
        .open(
            EPOCH,
            new_review_id(),
            ReviewAsk::RunTool,
            &app("i1"),
            "charts",
            "delete_rows",
            "{\"id\":1}",
        )
        .unwrap();
    let shown = reviews.reviews();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].execution_id, "e1");
    assert_eq!(shown[0].tool_id, "t1");
    assert_eq!(shown[0].permission_id, waiting.permission_id);
    assert_eq!(shown[0].arguments_json, "{\"id\":1}");
    assert_eq!(shown[0].tool_name, "delete_rows");
    assert_eq!(shown[0].ask, ConversationPermissionAsk::Tool);
    assert_eq!(serde_json::to_value(&shown[0]).unwrap()["ask"], "tool");
    assert_eq!(
        shown[0].origin,
        ConversationPermissionOrigin::App {
            server: "charts".into(),
            tool: "delete_rows".into()
        }
    );
    let options: Vec<_> = shown[0]
        .options
        .iter()
        .map(|option| (option.id.as_str(), option.effect))
        .collect();
    assert_eq!(
        options,
        [
            (ALLOW, ConversationPermissionOptionEffect::Allow),
            (DENY, ConversationPermissionOptionEffect::Deny)
        ]
    );
    let id = waiting.permission_id.clone();
    assert_eq!(
        reviews.answer("e1", &id, &key_of(&reviews, &id), ALLOW, person()),
        ReviewAnswer::Ended
    );
    assert_eq!(
        waiting.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Allowed(person())
    );
    assert!(reviews.reviews().is_empty());
}

#[tokio::test]
async fn a_denial_and_a_cancellation_both_deny() {
    let reviews = reviews();
    let denied = open(&reviews, "i1").unwrap();
    let cancelled = open(&reviews, "i1").unwrap();
    let (first, second) = (
        denied.permission_id.clone(),
        cancelled.permission_id.clone(),
    );
    assert_eq!(
        reviews.answer("e1", &first, &key_of(&reviews, &first), DENY, person()),
        ReviewAnswer::Ended
    );
    assert_eq!(
        reviews.cancel("e1", &second, &key_of(&reviews, &second), person()),
        ReviewAnswer::Ended
    );
    assert_eq!(
        denied.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Denied(person())
    );
    assert_eq!(
        cancelled.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Denied(person())
    );
}

#[tokio::test]
async fn an_ended_review_is_no_longer_the_apps_and_a_wrong_answer_changes_nothing() {
    let reviews = reviews();
    let waiting = open(&reviews, "i1").unwrap();
    let id = waiting.permission_id.clone();
    assert_eq!(
        reviews.answer("e1", &id, &key_of(&reviews, &id), ALLOW, person()),
        ReviewAnswer::Ended
    );
    assert_eq!(
        reviews.answer("e1", &id, &key_of(&reviews, &id), DENY, person()),
        ReviewAnswer::NotAnAppReview
    );
    assert_eq!(
        waiting.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Allowed(person())
    );
    let other = open(&reviews, "i1").unwrap();
    let other_id = other.permission_id.clone();
    assert_eq!(
        reviews.answer(
            "e2",
            &other_id,
            &key_of(&reviews, &other_id),
            ALLOW,
            person()
        ),
        ReviewAnswer::Stale
    );
    assert_eq!(
        reviews.answer(
            "e1",
            &other_id,
            &key_of(&reviews, &other_id),
            "maybe",
            person()
        ),
        ReviewAnswer::Stale
    );
    for stale in ["0".repeat(32), key_of(&reviews, &id)] {
        assert_eq!(
            reviews.answer("e1", &other_id, &stale, ALLOW, person()),
            ReviewAnswer::Stale
        );
        assert_eq!(
            reviews.cancel("e1", &other_id, &stale, person()),
            ReviewAnswer::Stale
        );
    }
    assert_eq!(reviews.reviews().len(), 1);
    drop(other);
}

#[test]
fn an_agents_review_is_the_agents_whatever_it_is_named() {
    let reviews = reviews();
    for name in ["1", "app-1", "app-6f1d6c0e-8f8c-4a52-9b8e-1f6c3d2a4b5c"] {
        assert_eq!(
            reviews.answer("e1", name, &key_of(&reviews, name), ALLOW, person()),
            ReviewAnswer::NotAnAppReview,
            "{name}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_review_nobody_answers_expires_at_its_deadline() {
    let reviews = reviews();
    let waiting = open(&reviews, "i1").unwrap();
    assert_eq!(waiting.ended(APP_REVIEW_DEADLINE).await, ReviewEnd::Expired);
    assert!(reviews.reviews().is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_answer_at_the_deadline_is_what_the_review_ended_with() {
    let reviews = reviews();
    let waiting = open(&reviews, "i1").unwrap();
    let id = waiting.permission_id.clone();
    let deadline = Duration::from_secs(1);
    let answering = {
        let reviews = reviews.clone();
        async move {
            tokio::time::sleep(deadline).await;
            reviews.answer("e1", &id, &key_of(&reviews, &id), ALLOW, person())
        }
    };
    let (end, answered) = tokio::join!(waiting.ended(deadline), answering);
    match answered {
        ReviewAnswer::Ended => assert_eq!(end, ReviewEnd::Allowed(person())),
        ReviewAnswer::NotAnAppReview => assert_eq!(end, ReviewEnd::Expired),
        ReviewAnswer::Stale => panic!("the right execution and option"),
    }
}

#[tokio::test]
async fn releasing_a_mount_withdraws_only_its_own_reviews_as_the_releasers() {
    let reviews = reviews();
    let mine = open(&reviews, "i1").unwrap();
    let other_mount = open(&reviews, "i2").unwrap();
    let mut released = 0;
    reviews.release_app(&app("i1"), &releaser(), || released += 1);
    assert_eq!(released, 1);
    assert_eq!(
        mine.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Withdrawn {
            cause: McpAppWithdrawal::AppTornDown,
            by: Some(releaser()),
        }
    );
    let left = reviews.reviews();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].permission_id, other_mount.permission_id);
    reviews.release_app(&app("i1"), &releaser(), || {});
    assert_eq!(reviews.reviews().len(), 1);
    drop(other_mount);
}

#[tokio::test]
async fn a_released_mount_opens_and_is_issued_nothing_again() {
    let reviews = reviews();
    reviews.release_app(&app("i1"), &releaser(), || {});
    assert_eq!(open(&reviews, "i1").err(), Some(ReviewRefusal::Released));
    assert_eq!(
        reviews.issue(EPOCH, &app("i1"), || "ticket").err(),
        Some(ReviewRefusal::Released)
    );
    assert!(open(&reviews, "i2").is_ok());
    assert_eq!(reviews.issue(EPOCH, &app("i2"), || "ticket"), Ok("ticket"));
}

#[tokio::test]
async fn a_conversation_ending_withdraws_every_review_as_whoever_ended_it() {
    let reviews = reviews();
    let first = open(&reviews, "i1").unwrap();
    let second = reviews
        .open(
            EPOCH,
            new_review_id(),
            ReviewAsk::RunTool,
            &app("i2"),
            "files",
            "erase",
            "{}",
        )
        .unwrap();
    let mut released = 0;
    reviews.end(EPOCH, &releaser(), || released += 1);
    assert_eq!(released, 1);
    for waiting in [first, second] {
        assert_eq!(
            waiting.ended(APP_REVIEW_DEADLINE).await,
            ReviewEnd::Withdrawn {
                cause: McpAppWithdrawal::ConversationEnded,
                by: Some(releaser()),
            }
        );
    }
    assert!(reviews.reviews().is_empty());
    reviews.end(EPOCH, &McpAppInitiator::System, || released += 1);
    assert_eq!(released, 1);
}

#[tokio::test]
async fn once_the_conversation_ended_nothing_opens_or_is_issued() {
    let reviews = reviews();
    reviews.end(EPOCH, &McpAppInitiator::System, || {});
    assert_eq!(open(&reviews, "i1").err(), Some(ReviewRefusal::Ended));
    assert_eq!(
        reviews.issue(EPOCH, &app("i1"), || "ticket").err(),
        Some(ReviewRefusal::Ended)
    );
    assert!(reviews.reviews().is_empty());
}

#[tokio::test]
async fn a_wait_dropped_before_its_review_ended_withdraws_it_as_the_apps() {
    let reviews = reviews();
    let waiting = open(&reviews, "i1").unwrap();
    let id = waiting.permission_id.clone();
    let wait = tokio::spawn(waiting.ended(APP_REVIEW_DEADLINE));
    tokio::task::yield_now().await;
    wait.abort();
    let _ = wait.await;
    assert!(reviews.reviews().is_empty());
    assert_eq!(
        reviews.answer("e1", &id, &key_of(&reviews, &id), ALLOW, person()),
        ReviewAnswer::NotAnAppReview
    );
}

#[tokio::test]
async fn past_the_count_no_review_opens_until_one_ends() {
    let reviews = reviews();
    let mut held: Vec<_> = (0..MAX_OPEN_APP_REVIEWS)
        .map(|_| open(&reviews, "i1").unwrap())
        .collect();
    assert_eq!(open(&reviews, "i1").err(), Some(ReviewRefusal::Full));
    drop(held.pop());
    assert!(open(&reviews, "i1").is_ok());
}

#[tokio::test]
async fn the_open_reviews_take_at_most_their_share_of_the_view() {
    let reviews = reviews();
    let large = format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_APP_REVIEW_BYTES));
    assert!(!fits(
        "app-x",
        ReviewAsk::RunTool,
        &app("i1"),
        "charts",
        "delete_rows",
        &large
    ));
    assert_eq!(
        reviews
            .open(
                EPOCH,
                new_review_id(),
                ReviewAsk::RunTool,
                &app("i1"),
                "charts",
                "delete_rows",
                &large
            )
            .err(),
        Some(ReviewRefusal::TooLarge)
    );
    let half = format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_APP_REVIEW_BYTES / 2));
    let first = reviews
        .open(
            EPOCH,
            new_review_id(),
            ReviewAsk::RunTool,
            &app("i1"),
            "charts",
            "delete_rows",
            &half,
        )
        .unwrap();
    assert_eq!(
        reviews
            .open(
                EPOCH,
                new_review_id(),
                ReviewAsk::RunTool,
                &app("i1"),
                "charts",
                "delete_rows",
                &half
            )
            .err(),
        Some(ReviewRefusal::Full)
    );
    drop(first);
    assert!(reviews
        .open(
            EPOCH,
            new_review_id(),
            ReviewAsk::RunTool,
            &app("i1"),
            "charts",
            "delete_rows",
            &half
        )
        .is_ok());
}

#[test]
fn a_conversation_remembers_its_last_released_mounts() {
    let reviews = reviews();
    for mount in 0..=MAX_RELEASED_MOUNTS {
        reviews.release_app(&app(&mount.to_string()), &releaser(), || {});
    }
    assert_eq!(
        reviews
            .issue(EPOCH, &app(&MAX_RELEASED_MOUNTS.to_string()), || ())
            .err(),
        Some(ReviewRefusal::Released)
    );
    assert_eq!(
        reviews.issue(EPOCH, &app("1"), || ()).err(),
        Some(ReviewRefusal::Released)
    );
    assert_eq!(reviews.issue(EPOCH, &app("0"), || ()), Ok(()));
}

#[tokio::test]
async fn an_ended_opening_admits_nothing_and_the_next_opening_is_its_own() {
    let reviews = reviews();
    let waiting = open(&reviews, "i1").unwrap();
    reviews.end(EPOCH, &McpAppInitiator::System, || {});
    assert!(matches!(
        waiting.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Withdrawn { .. }
    ));
    assert_eq!(reviews.admit(EPOCH, &app("i1")), Err(ReviewRefusal::Ended));
    let next = reviews.begin();
    assert_ne!(next, EPOCH);
    assert_eq!(reviews.admit(EPOCH, &app("i1")), Err(ReviewRefusal::Ended));
    assert_eq!(open(&reviews, "i1").err(), Some(ReviewRefusal::Ended));
    assert_eq!(
        reviews.issue(EPOCH, &app("i1"), || ()).err(),
        Some(ReviewRefusal::Ended)
    );
    assert_eq!(reviews.admit(next, &app("i1")), Ok(()));
    let mut released = 0;
    reviews.end(EPOCH, &McpAppInitiator::System, || released += 1);
    assert_eq!(released, 0);
    assert_eq!(reviews.admit(next, &app("i1")), Ok(()));
}

#[test]
fn a_release_outlasts_the_opening_it_came_in_and_any_before_one() {
    let (reviews, _) = unopened();
    reviews.release_app(&app("i1"), &releaser(), || {});
    let first = reviews.begin();
    assert_eq!(
        reviews.admit(first, &app("i1")),
        Err(ReviewRefusal::Released)
    );
    reviews.end(first, &McpAppInitiator::System, || {});
    let second = reviews.begin();
    assert_eq!(
        reviews.issue(second, &app("i1"), || ()).err(),
        Some(ReviewRefusal::Released)
    );
    assert_eq!(reviews.admit(second, &app("i2")), Ok(()));
}

#[tokio::test]
async fn a_deleted_conversations_apps_take_nothing_and_keep_nothing() {
    let reviews = reviews();
    let waiting = open(&reviews, "i1").unwrap();
    let mut released = 0;
    reviews.delete(&releaser(), || released += 1);
    assert_eq!(released, 1);
    assert_eq!(
        waiting.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Withdrawn {
            cause: McpAppWithdrawal::ConversationEnded,
            by: Some(releaser()),
        }
    );
    let after = reviews.begin();
    assert_eq!(reviews.admit(after, &app("i2")), Err(ReviewRefusal::Ended));
    reviews.release_app(&app("i3"), &releaser(), || {});
    assert_eq!(reviews.admit(after, &app("i3")), Err(ReviewRefusal::Ended));
    let (ended, _) = unopened();
    let epoch = ended.begin();
    ended.end(epoch, &McpAppInitiator::System, || {});
    let mut again = 0;
    ended.delete(&releaser(), || again += 1);
    assert_eq!(again, 0);
}

#[tokio::test]
async fn an_opening_never_carries_another_s_reviews() {
    let reviews = reviews();
    let waiting = open(&reviews, "i1").unwrap();
    let next = reviews.begin();
    assert!(matches!(
        waiting.ended(APP_REVIEW_DEADLINE).await,
        ReviewEnd::Withdrawn {
            cause: McpAppWithdrawal::ConversationEnded,
            by: Some(McpAppInitiator::System),
        }
    ));
    assert!(reviews.reviews().is_empty());
    assert_eq!(reviews.admit(next, &app("i1")), Ok(()));
}

fn context(update: &str, text: &str) -> AppModelContext {
    AppModelContext::new(
        McpAppSource::new(
            ExecutionId::new("e1").unwrap(),
            ToolCallId::new("t1").unwrap(),
            McpTool::new("charts", "show").unwrap(),
        )
        .unwrap(),
        update,
        Some(text.into()),
        None,
    )
    .unwrap()
    .unwrap()
}

fn held(reviews: &AppReviews) -> Vec<String> {
    reviews
        .held()
        .iter()
        .map(|context| context.text().unwrap().to_owned())
        .collect()
}

fn update(mount: &str, call: &str) -> McpAppAuditRecord {
    McpAppAuditRecord {
        conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        organization_id: OrganizationId::new("org").unwrap(),
        call_id: call.into(),
        request_id: format!("request-{call}"),
        app: app(mount),
        ask: McpAppAsk::UpdateModelContext {
            server: "charts".into(),
        },
        initiator: McpAppInitiator::System,
        phase: McpAppAuditPhase::ContextHeld { bytes: 1 },
    }
}

fn calls(taken: &[McpAppAuditRecord]) -> Vec<String> {
    taken.iter().map(|update| update.call_id.clone()).collect()
}

fn each(
    calls: &[&str],
    cause: ContextDrop,
    by: &McpAppInitiator,
) -> Vec<(String, ContextDrop, McpAppInitiator)> {
    calls
        .iter()
        .map(|call| ((*call).to_owned(), cause, by.clone()))
        .collect()
}

fn hold(
    reviews: &AppReviews,
    epoch: u64,
    mount: &str,
    context: Option<AppModelContext>,
) -> Result<(), NotHeld> {
    let call = context.as_ref().map_or_else(
        || "clear".to_owned(),
        |context| context.update_id().to_owned(),
    );
    reviews.hold(epoch, &app(mount), context, &update(mount, &call))
}

fn give(reviews: &AppReviews, mount: &str, context: Option<AppModelContext>) {
    reviews.room(EPOCH, &app(mount), context.is_some()).unwrap();
    hold(reviews, EPOCH, mount, context).unwrap();
}

#[test]
fn c5_c7_each_update_replaces_its_mounts_context_and_a_clear_drops_it() {
    let reviews = reviews();
    give(&reviews, "i1", Some(context("u1", "old")));
    give(&reviews, "i1", Some(context("u2", "new")));
    assert_eq!(held(&reviews), ["new"]);
    give(&reviews, "i2", Some(context("u3", "other")));
    give(&reviews, "i1", Some(context("u4", "newest")));
    assert_eq!(held(&reviews), ["other", "newest"]);
    give(&reviews, "i1", None);
    assert_eq!(held(&reviews), ["other"]);
}

#[test]
fn c6_a_fifth_mount_finds_no_room_and_a_mount_holds_a_place_only_while_it_holds_a_context() {
    let reviews = reviews();
    for n in 0..MAX_HELD_CONTEXTS {
        give(
            &reviews,
            &format!("i{n}"),
            Some(context(&format!("u{n}"), "x")),
        );
    }
    assert_eq!(MAX_HELD_CONTEXTS, 4);
    assert_eq!(
        reviews.room(EPOCH, &app("other"), true),
        Err(ContextRefusal::Full)
    );
    assert_eq!(reviews.room(EPOCH, &app("i0"), true), Ok(()));
    assert_eq!(reviews.room(EPOCH, &app("other"), false), Ok(()));
    give(&reviews, "i0", None);
    give(&reviews, "other", Some(context("u9", "x")));
    assert_eq!(held(&reviews).len(), MAX_HELD_CONTEXTS);
}

#[test]
fn c17_an_update_whose_mount_was_released_or_whose_opening_ended_after_its_room_is_not_held() {
    let (reviews, reported) = reporting();
    reviews.room(EPOCH, &app("i1"), true).unwrap();
    reviews.release_app(&app("i1"), &releaser(), || {});
    assert_eq!(
        hold(&reviews, EPOCH, "i1", Some(context("u1", "late"))),
        Err(NotHeld)
    );
    assert!(held(&reviews).is_empty());
    assert_eq!(hold(&reviews, EPOCH, "i1", None), Ok(()));
    assert_eq!(
        reviews.room(EPOCH, &app("i1"), true),
        Err(ContextRefusal::Gone(ReviewRefusal::Released))
    );
    reviews.room(EPOCH, &app("i2"), true).unwrap();
    reviews.end(EPOCH, &releaser(), || {});
    assert_eq!(
        hold(&reviews, EPOCH, "i2", Some(context("u2", "late"))),
        Err(NotHeld)
    );
    assert!(held(&reviews).is_empty());
    assert_eq!(
        reviews.room(EPOCH, &app("i2"), false),
        Err(ContextRefusal::Gone(ReviewRefusal::Ended))
    );
    assert!(reported.take().is_empty());
}

#[tokio::test]
async fn c8_one_context_update_of_a_conversation_runs_at_a_time_across_mounts_and_openings() {
    let reviews = reviews();
    let first = reviews.one_update().await;
    reviews.end(EPOCH, &releaser(), || {});
    let _ = reviews.begin();
    let waiting = tokio::spawn({
        let reviews = reviews.clone();
        async move { drop(reviews.one_update().await) }
    });
    tokio::task::yield_now().await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(
        !waiting.is_finished(),
        "another update of the conversation went while one was taken"
    );
    drop(first);
    waiting.await.unwrap();
}

#[test]
fn c9_a_take_empties_the_mounts_frees_their_room_and_leaves_a_release_or_an_end_nothing() {
    let (reviews, reported) = reporting();
    for n in 0..MAX_HELD_CONTEXTS {
        give(
            &reviews,
            &format!("i{n}"),
            Some(context(&format!("u{n}"), &format!("c{n}"))),
        );
    }
    assert_eq!(
        reviews.room(EPOCH, &app("other"), true),
        Err(ContextRefusal::Full)
    );
    let taken = reviews.take_held();
    assert_eq!(
        taken
            .contexts
            .iter()
            .map(|context| context.text().unwrap())
            .collect::<Vec<_>>(),
        ["c0", "c1", "c2", "c3"]
    );
    assert_eq!(calls(&taken.updates), ["u0", "u1", "u2", "u3"]);
    assert!(held(&reviews).is_empty());
    assert_eq!(reviews.room(EPOCH, &app("other"), true), Ok(()));
    reviews.release_app(&app("i0"), &releaser(), || {});
    let mut first = taken;
    first.asking();
    drop(first);
    give(&reviews, "i1", Some(context("u5", "newer")));
    assert_eq!(held(&reviews), ["newer"]);
    let mut second = reviews.take_held();
    assert_eq!(calls(&second.updates), ["u5"]);
    second.asking();
    drop(second);
    let mut none = reviews.take_held();
    assert!(none.contexts.is_empty());
    none.asking();
    drop(none);
    give(&reviews, "i2", Some(context("u6", "held")));
    let mut taken = reviews.take_held();
    taken.asking();
    reviews.end(EPOCH, &releaser(), || {});
    assert!(reported.take().is_empty());
    taken.handed_back();
    drop(taken);
    assert_eq!(
        reported.take(),
        each(&["u6"], ContextDrop::NotSent, &McpAppInitiator::System)
    );
}

#[test]
fn c11_what_a_message_took_is_reported_dropped_as_it_goes_unless_the_agent_was_asked() {
    let (reviews, reported) = reporting();
    give(&reviews, "i1", Some(context("u1", "one")));
    give(&reviews, "i2", Some(context("u2", "two")));
    let taken = reviews.take_held();
    assert!(reported.take().is_empty());
    drop(taken);
    assert_eq!(
        reported.take(),
        each(
            &["u1", "u2"],
            ContextDrop::NotSent,
            &McpAppInitiator::System
        )
    );
    give(&reviews, "i1", Some(context("u3", "three")));
    let mut taken = reviews.take_held();
    taken.asking();
    drop(taken);
    assert!(reported.take().is_empty());
    give(&reviews, "i1", Some(context("u4", "four")));
    let mut taken = reviews.take_held();
    taken.asking();
    taken.handed_back();
    drop(taken);
    assert_eq!(
        reported.take(),
        each(&["u4"], ContextDrop::NotSent, &McpAppInitiator::System)
    );
    give(&reviews, "i1", Some(context("u5", "five")));
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _taken = reviews.take_held();
        panic!("the submission's task fell over");
    }));
    assert!(unwound.is_err());
    assert_eq!(
        reported.take(),
        each(&["u5"], ContextDrop::NotSent, &McpAppInitiator::System)
    );
}

#[test]
fn c14_c15_contexts_are_dropped_with_their_mount_the_openings_end_a_new_opening_and_a_delete() {
    let (reviews, reported) = reporting();
    give(&reviews, "i1", Some(context("u1", "i1")));
    give(&reviews, "i2", Some(context("u2", "i2")));
    give(&reviews, "i3", Some(context("u5", "i3")));
    reviews.release_app(&app("i1"), &releaser(), || {});
    assert_eq!(
        reported.take(),
        each(&["u1"], ContextDrop::Released, &releaser())
    );
    reviews.release_app(&app("i1"), &releaser(), || {});
    assert!(reported.take().is_empty());
    assert_eq!(held(&reviews), ["i2", "i3"]);
    let closer = McpAppInitiator::Person {
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "pane".into(),
        request_id: "close-1".into(),
    };
    reviews.end(EPOCH, &closer, || {});
    assert_eq!(
        reported.take(),
        each(&["u2", "u5"], ContextDrop::ConversationEnded, &closer)
    );
    assert!(held(&reviews).is_empty());
    reviews.end(EPOCH, &releaser(), || {});
    assert!(reported.take().is_empty());
    let next = reviews.begin();
    assert!(reported.take().is_empty());
    reviews.room(next, &app("i2"), true).unwrap();
    hold(&reviews, next, "i2", Some(context("u3", "again"))).unwrap();
    assert_eq!(held(&reviews), ["again"]);
    let after = reviews.begin();
    assert_eq!(
        reported.take(),
        each(
            &["u3"],
            ContextDrop::ConversationEnded,
            &McpAppInitiator::System
        )
    );
    assert!(held(&reviews).is_empty());
    reviews.room(after, &app("i2"), true).unwrap();
    hold(&reviews, after, "i2", Some(context("u4", "once more"))).unwrap();
    let deleter = McpAppInitiator::Person {
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "pane".into(),
        request_id: "delete-1".into(),
    };
    reviews.delete(&deleter, || {});
    assert_eq!(
        reported.take(),
        each(&["u4"], ContextDrop::ConversationEnded, &deleter)
    );
    assert!(held(&reviews).is_empty());
    reviews.delete(&deleter, || {});
    assert!(reported.take().is_empty());
}

#[test]
fn m6b_a_messages_turn_is_in_flight_once_until_its_call_ends() {
    let reviews = reviews();
    let first = reviews.start_message("app-turn").unwrap();
    assert!(reviews.start_message("app-turn").is_none());
    let other = reviews.start_message("app-other").unwrap();
    drop(first);
    let again = reviews.start_message("app-turn").unwrap();
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _in_flight = again;
        panic!("the message's call fell over");
    }));
    assert!(panicked.is_err());
    assert!(reviews.start_message("app-turn").is_some());
    drop(other);
}

#[test]
fn a_message_review_says_what_it_asks() {
    let reviews = reviews();
    let waiting = reviews
        .open(
            EPOCH,
            new_review_id(),
            ReviewAsk::SendMessage,
            &app("i1"),
            "charts",
            "show",
            r#"{"text":"hi"}"#,
        )
        .unwrap();
    let shown = reviews.reviews();
    assert_eq!(
        shown[0].title,
        "The show app on charts asks to send a message as you"
    );
    assert_eq!(shown[0].arguments_json, r#"{"text":"hi"}"#);
    assert_eq!(
        shown[0].origin,
        ConversationPermissionOrigin::App {
            server: "charts".into(),
            tool: "show".into(),
        }
    );
    assert_eq!(shown[0].ask, ConversationPermissionAsk::Message);
    assert_eq!(serde_json::to_value(&shown[0]).unwrap()["ask"], "message");
    drop(waiting);
}

#[tokio::test]
async fn every_message_is_its_own_review_and_allowing_one_allows_no_other() {
    let reviews = reviews();
    let ask = |text: &str| {
        reviews
            .open(
                EPOCH,
                new_review_id(),
                ReviewAsk::SendMessage,
                &app("i1"),
                "charts",
                "show",
                text,
            )
            .unwrap()
    };
    let first = ask("one");
    let second = ask("two");
    let answered = reviews.reviews()[0].clone();
    assert_eq!(
        reviews.answer(
            &answered.execution_id,
            &answered.permission_id,
            &answered.review,
            ALLOW,
            person()
        ),
        ReviewAnswer::Ended
    );
    assert_eq!(
        first.ended(Duration::from_secs(1)).await,
        ReviewEnd::Allowed(person())
    );
    let open = reviews.reviews();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].permission_id, second.permission_id);
    drop(second);
    assert!(reviews.reviews().is_empty());
}
