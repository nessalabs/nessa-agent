use async_trait::async_trait;
use nessa_aws_setup::application::{Form, Plan, Release, SetupSession, StackError, Stacks};
use nessa_aws_setup::infrastructure::{MemoryCloud, Outcome};
use nessa_aws_setup::{ChangeSetId, ExecuteAnswer, Failure, Offer, Run, Seen, Settled, Step};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

type Session = Arc<SetupSession<MemoryCloud, MemoryCloud>>;

fn release(version: &str) -> Release {
    Release {
        version: version.to_owned(),
        bundle_url: format!("https://example.invalid/{version}.tar.zst"),
        bundle_sha256: "0".repeat(64),
    }
}

fn form() -> Form {
    Form {
        gateway_address: "team.example.com".to_owned(),
        hosted_zone_id: None,
        admin_email: "admin@example.com".to_owned(),
    }
}

fn session(cloud: &MemoryCloud, version: &str) -> Session {
    Arc::new(SetupSession::new(
        cloud.clone(),
        cloud.clone(),
        release(version),
        Duration::from_millis(2),
    ))
}

async fn settle_when_changing(cloud: &MemoryCloud, outcome: Outcome) {
    while !cloud.is_changing() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert!(cloud.settle(outcome));
}

async fn approve_and_settle(session: &Session, cloud: &MemoryCloud, outcome: Outcome) {
    let approving = tokio::spawn({
        let session = session.clone();
        async move { session.approve().await }
    });
    settle_when_changing(cloud, outcome).await;
    approving.await.expect("the approve finishes");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_011_a_first_setup_is_ready_once_protected_and_served() {
    let cloud = MemoryCloud::empty();
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    assert_eq!(session.view().step, Step::Offering(Offer::Create));
    session.plan(Some(form())).await;
    let shown = session.view();
    assert!(matches!(
        shown.step,
        Step::Shown {
            offer: Offer::Create,
            ..
        }
    ));
    assert_eq!(shown.changes.len(), 1);
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    assert_eq!(session.view().step, Step::Ready);
    assert!(cloud.is_protected());
    assert_eq!(cloud.executions().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_009_a_lost_execute_answer_runs_the_change_set_once() {
    let cloud = MemoryCloud::empty();
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    cloud.lose_execute_answers(2);
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    assert_eq!(session.view().step, Step::Ready);
    assert_eq!(cloud.executions().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_009_someone_elses_update_sends_the_admin_back_to_a_fresh_change_set() {
    let cloud = MemoryCloud::created("1.0.0", true);
    let session = session(&cloud, "1.1.0");
    session.begin().await;
    assert_eq!(session.view().step, Step::Offering(Offer::Update));
    session.plan(None).await;
    let Step::Shown { set: first, .. } = session.view().step else {
        panic!("a change set is shown");
    };
    assert!(cloud.someone_else_updates());
    let approving = tokio::spawn({
        let session = session.clone();
        async move { session.approve().await }
    });
    settle_when_changing(&cloud, Outcome::Done { boots: true }).await;
    approving.await.expect("the approve finishes");
    assert_eq!(session.view().step, Step::Offering(Offer::Update));
    assert!(cloud.executions().is_empty());
    session.plan(None).await;
    let Step::Shown { set: second, .. } = session.view().step else {
        panic!("a fresh change set is shown");
    };
    assert_ne!(first, second);
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    assert_eq!(session.view().step, Step::Ready);
    assert_eq!(cloud.executions(), vec![second]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_009_going_back_leaves_no_change_set_and_no_empty_stack() {
    let cloud = MemoryCloud::empty();
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    assert!(!cloud.is_missing());
    session.back().await;
    assert!(cloud.is_missing());
    assert_eq!(session.view().step, Step::Offering(Offer::Create));
    assert!(cloud.executions().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_010_a_failed_first_creation_is_removed_and_tried_again() {
    let cloud = MemoryCloud::empty();
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    approve_and_settle(&session, &cloud, Outcome::Undone).await;
    assert_eq!(session.view().step, Step::Failed(Failure::Undone));
    session.remove().await;
    assert!(!cloud.is_missing());
    session.again().await;
    assert_eq!(session.view().step, Step::Removable);
    session.remove().await;
    assert!(cloud.is_missing());
    assert_eq!(session.view().step, Step::Offering(Offer::Create));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_010_a_failed_update_offers_no_removal() {
    let cloud = MemoryCloud::created("1.0.0", true);
    let session = session(&cloud, "1.1.0");
    session.begin().await;
    session.plan(None).await;
    approve_and_settle(&session, &cloud, Outcome::Undone).await;
    assert_eq!(session.view().step, Step::Failed(Failure::Undone));
    session.remove().await;
    assert!(!cloud.is_missing());
    session.again().await;
    assert_eq!(session.view().step, Step::Offering(Offer::Update));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_010_a_foreign_stack_is_never_planned_against() {
    let cloud = MemoryCloud::foreign();
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    assert_eq!(session.view().step, Step::Refused);
    session.plan(Some(form())).await;
    session.approve().await;
    session.again().await;
    assert_eq!(session.view().step, Step::Refused);
    assert_eq!(cloud.plans(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_011_an_update_the_gateway_does_not_boot_is_not_ready() {
    let cloud = MemoryCloud::created("1.0.0", true);
    let session = session(&cloud, "1.1.0");
    session.begin().await;
    session.plan(None).await;
    approve_and_settle(&session, &cloud, Outcome::Done { boots: false }).await;
    assert_eq!(session.view().step, Step::Failed(Failure::NotServing));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_011_a_found_stack_gets_protection_before_it_is_ready() {
    let cloud = MemoryCloud::created("1.0.0", false);
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    assert_eq!(session.view().step, Step::Ready);
    assert!(cloud.is_protected());
    assert_eq!(cloud.plans(), 0);
}

struct SlowFirstPlan {
    cloud: MemoryCloud,
    held_one: AtomicBool,
    waiting: Notify,
    release: Notify,
}

#[async_trait]
impl Stacks for SlowFirstPlan {
    async fn look(&self, release: &Release) -> Result<Seen, StackError> {
        self.cloud.look(release).await
    }

    async fn plan(
        &self,
        run: Run,
        offer: Offer,
        form: Option<&Form>,
        release: &Release,
    ) -> Result<Option<Plan>, StackError> {
        let plan = self.cloud.plan(run, offer, form, release).await;
        if !self.held_one.swap(true, Ordering::SeqCst) {
            self.waiting.notify_one();
            self.release.notified().await;
        }
        plan
    }

    async fn discard(&self, set: &ChangeSetId, offer: Offer) -> Result<(), StackError> {
        self.cloud.discard(set, offer).await
    }

    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        self.cloud.execute(set).await
    }

    async fn settled(&self) -> Result<Option<Settled>, StackError> {
        self.cloud.settled().await
    }

    async fn protect(&self) -> Result<(), StackError> {
        self.cloud.protect().await
    }

    async fn remove(&self) -> Result<(), StackError> {
        self.cloud.remove().await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_009_a_late_plan_from_an_earlier_run_does_not_replace_the_shown_changes() {
    let cloud = MemoryCloud::empty();
    let stacks = Arc::new(SlowFirstPlan {
        cloud: cloud.clone(),
        held_one: AtomicBool::new(false),
        waiting: Notify::new(),
        release: Notify::new(),
    });
    let session = Arc::new(SetupSession::new(
        stacks.clone(),
        cloud.clone(),
        release("1.0.0"),
        Duration::from_millis(2),
    ));
    session.begin().await;
    let first = tokio::spawn({
        let session = session.clone();
        async move { session.plan(Some(form())).await }
    });
    stacks.waiting.notified().await;
    session.again().await;
    session.plan(Some(form())).await;
    let shown = session.view();
    let Step::Shown { set, .. } = shown.step.clone() else {
        panic!("the second run shows its change set");
    };
    stacks.release.notify_one();
    first.await.expect("the first plan returns");
    let after = session.view();
    assert_eq!(after.step, shown.step);
    assert_eq!(after.changes, shown.changes);
    assert_eq!(after.changes.len(), 1);
    assert!(set.as_str().starts_with("nessa-2-"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_009_an_execute_is_not_asked_again_once_the_admin_has_started_over() {
    let cloud = MemoryCloud::empty();
    let session = Arc::new(SetupSession::new(
        cloud.clone(),
        cloud.clone(),
        release("1.0.0"),
        Duration::from_millis(200),
    ));
    session.begin().await;
    session.plan(Some(form())).await;
    cloud.refuse_executes(1);
    let approving = tokio::spawn({
        let session = session.clone();
        async move { session.approve().await }
    });
    while cloud.execute_asks() == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    session.again().await;
    assert_eq!(session.view().step, Step::Offering(Offer::Create));
    approving.await.expect("the approve finishes");
    assert_eq!(cloud.execute_asks(), 1);
    assert!(cloud.executions().is_empty());
    assert_eq!(session.view().step, Step::Offering(Offer::Create));
}
