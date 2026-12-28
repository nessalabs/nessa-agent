use async_trait::async_trait;
use nessa_aws::{AwsCredentials, AwsKeys, SecretValue, StaticKeys};
use nessa_aws_setup::application::{
    Answer, Audited, Change, CompanySignIns, Form, GatewayOrigin, HostImages, Release, Releases,
    SandboxArchive, Served, SetupSession, SignInTyped, Sizes, StackError, StackFile, Stacks, Stage,
    Subject, Write, Zones,
};
use nessa_aws_setup::domain::{Made, MadeState, Progress};
use nessa_aws_setup::infrastructure::fake::{self, FakeCloudFormation, FakeZone};
use nessa_aws_setup::infrastructure::{
    CloudFormationStacks, GatewayRelease, KeyExport, MemoryAudit, MemoryCloud, OpenIdSignIns,
    ProfileKeys, Route53Zones, SsmHostImages, Template, DEPLOYMENT_TAG, STACK_NAME,
};
use nessa_aws_setup::{ChangeSetId, ExecuteAnswer, Failure, Offer, Run, Seen, Settled, Step};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

const TEMPLATE: &str = include_str!("../../../deploy/aws/cdk/template/nessa.template.json");
const IMAGE: &str = "ami-0123456789abcdef0";

type Session = Arc<SetupSession<Arc<dyn Stacks>, Arc<dyn Releases>>>;

#[derive(Clone, Copy)]
enum Outcome {
    Done { boots: bool },
    Undone,
}

struct FixedOrigin(String);

#[async_trait]
impl GatewayOrigin for FixedOrigin {
    async fn served(&self) -> Result<Option<Served>, StackError> {
        Ok(Some(Served {
            origin: self.0.clone(),
            address: None,
            recorded: true,
            issuer: None,
        }))
    }
}

fn zones(cloud: &FakeCloudFormation) -> Arc<dyn Zones> {
    Arc::new(
        Route53Zones::new(
            &cloud.endpoint(),
            fake::REGION,
            keys(),
            Duration::from_secs(10),
        )
        .expect("the zone reader is built"),
    )
}

fn sign_ins(cloud: &FakeCloudFormation) -> Arc<dyn CompanySignIns> {
    Arc::new(
        OpenIdSignIns::new(Duration::from_secs(10), Some(cloud.endpoint()))
            .expect("the client is built"),
    )
}

fn images(cloud: &FakeCloudFormation) -> Arc<dyn HostImages> {
    Arc::new(
        SsmHostImages::new(
            &cloud.endpoint(),
            fake::REGION,
            keys(),
            Duration::from_secs(10),
        )
        .expect("the image reader is built"),
    )
}

fn release(version: &str) -> Release {
    Release {
        version: version.to_owned(),
        bundle_url: format!("https://example.invalid/{version}.tar.zst"),
        bundle_sha256: "0".repeat(64),
        sandbox: sandbox(version),
    }
}

fn sandbox(version: &str) -> Option<SandboxArchive> {
    Some(SandboxArchive {
        url: format!("https://example.invalid/sandbox-{version}.tar.gz"),
        sha256: "5".repeat(64),
    })
}

fn form() -> Form {
    Form {
        gateway_address: "team.example.com".to_owned(),
        admin_email: "admin@example.com".to_owned(),
        sizes: Sizes {
            gateway: "t3.small".to_owned(),
            database: "db.t4g.micro".to_owned(),
            two_zones: false,
        },
        sign_in: None,
    }
}

#[async_trait]
trait Stand: Clone + Send + Sync + 'static {
    async fn empty() -> Self;
    async fn created(version: &str, protected: bool) -> Self;
    async fn foreign() -> Self;
    fn stacks(&self) -> Arc<dyn Stacks>;
    fn releases(&self) -> Arc<dyn Releases>;
    fn settle(&self, outcome: Outcome) -> bool;
    fn someone_else_updates(&self) -> bool;
    fn is_changing(&self) -> bool;
    fn is_missing(&self) -> bool;
    fn is_protected(&self) -> bool;
    fn change_sets(&self) -> usize;
    fn executions(&self) -> Vec<ChangeSetId>;
    fn plans(&self) -> u32;
    fn execute_asks(&self) -> u32;
    fn lose_execute_answers(&self, count: u32);
    fn refuse_executes(&self, count: u32);
}

#[async_trait]
impl Stand for MemoryCloud {
    async fn empty() -> Self {
        MemoryCloud::empty()
    }

    async fn created(version: &str, protected: bool) -> Self {
        MemoryCloud::created(version, protected)
    }

    async fn foreign() -> Self {
        MemoryCloud::foreign()
    }

    fn stacks(&self) -> Arc<dyn Stacks> {
        Arc::new(self.clone())
    }

    fn releases(&self) -> Arc<dyn Releases> {
        Arc::new(self.clone())
    }

    fn settle(&self, outcome: Outcome) -> bool {
        MemoryCloud::settle(
            self,
            match outcome {
                Outcome::Done { boots } => nessa_aws_setup::infrastructure::Outcome::Done { boots },
                Outcome::Undone => nessa_aws_setup::infrastructure::Outcome::Undone,
            },
        )
    }

    fn someone_else_updates(&self) -> bool {
        MemoryCloud::someone_else_updates(self)
    }

    fn is_changing(&self) -> bool {
        MemoryCloud::is_changing(self)
    }

    fn is_missing(&self) -> bool {
        MemoryCloud::is_missing(self)
    }

    fn is_protected(&self) -> bool {
        MemoryCloud::is_protected(self)
    }

    fn change_sets(&self) -> usize {
        MemoryCloud::change_sets(self)
    }

    fn executions(&self) -> Vec<ChangeSetId> {
        MemoryCloud::executions(self)
    }

    fn plans(&self) -> u32 {
        MemoryCloud::plans(self)
    }

    fn execute_asks(&self) -> u32 {
        MemoryCloud::execute_asks(self)
    }

    fn lose_execute_answers(&self, count: u32) {
        MemoryCloud::lose_execute_answers(self, count);
    }

    fn refuse_executes(&self, count: u32) {
        MemoryCloud::refuse_executes(self, count);
    }
}

#[derive(Clone)]
struct Real(FakeCloudFormation);

fn template() -> Template {
    Template::read(TEMPLATE).expect("the committed template reads")
}

fn keys() -> Arc<dyn AwsCredentials> {
    Arc::new(StaticKeys(AwsKeys {
        access_key: fake::ACCESS_KEY.to_owned(),
        secret_key: SecretValue::new(fake::SECRET_KEY),
        session_token: None,
        expires_at_ms: None,
    }))
}

#[derive(Debug)]
struct Plan {
    set: ChangeSetId,
    changes: Vec<Change>,
}

async fn planned(
    stacks: &CloudFormationStacks,
    run: Run,
    offer: Offer,
    form: Option<&Form>,
    release: &Release,
) -> Result<Option<Plan>, StackError> {
    let Some(set) = stacks.plan(run, offer, form, release).await? else {
        return Ok(None);
    };
    let changes = stacks.shown(&set).await?;
    Ok(Some(Plan { set, changes }))
}

fn client(cloud: &FakeCloudFormation) -> CloudFormationStacks {
    let api = CloudFormationStacks::api(
        &cloud.endpoint(),
        fake::REGION,
        keys(),
        Duration::from_secs(10),
    )
    .expect("the client is built");
    CloudFormationStacks::new(
        api,
        template(),
        images(cloud),
        zones(cloud),
        sign_ins(cloud),
        Duration::from_millis(2),
    )
}

async fn serve() -> FakeCloudFormation {
    let cloud = FakeCloudFormation::serve().await.expect("the fake serves");
    cloud.lock().host_image = Some(IMAGE.to_owned());
    cloud
}

fn put_created(cloud: &FakeCloudFormation, version: &str, protected: bool) {
    cloud.put_stack(
        STACK_NAME,
        "CREATE_COMPLETE",
        &[(DEPLOYMENT_TAG, "nessa"), ("nessa_cell", "main")],
        Some((
            TEMPLATE,
            &[
                ("GatewayAddress", "team.example.com"),
                ("AdminEmail", "admin@example.com"),
                ("NessaVersion", version),
                ("BundleUrl", "https://example.invalid/earlier.tar.zst"),
                ("BundleSha256", &"0".repeat(64)),
                (
                    "SandboxArchiveUrl",
                    "https://example.invalid/sandbox-earlier.tar.gz",
                ),
                ("SandboxArchiveSha256", &"5".repeat(64)),
                ("HostImageId", "ami-0aaaaaaaaaaaaaaaa"),
                ("GatewayInstanceType", "t3.medium"),
                ("MonthlyBudgetUsd", "400"),
            ],
        )),
    );
    cloud.protect(STACK_NAME, protected);
}

#[async_trait]
impl Stand for Real {
    async fn empty() -> Self {
        Self(serve().await)
    }

    async fn created(version: &str, protected: bool) -> Self {
        let cloud = serve().await;
        put_created(&cloud, version, protected);
        Self(cloud)
    }

    async fn foreign() -> Self {
        let cloud = serve().await;
        cloud.put_stack(STACK_NAME, "CREATE_COMPLETE", &[("team", "other")], None);
        Self(cloud)
    }

    fn stacks(&self) -> Arc<dyn Stacks> {
        Arc::new(client(&self.0))
    }

    fn releases(&self) -> Arc<dyn Releases> {
        Arc::new(
            GatewayRelease::new(
                Arc::new(FixedOrigin(self.0.endpoint())),
                Duration::from_secs(5),
                Duration::from_millis(2),
                3,
            )
            .expect("the release reader is built"),
        )
    }

    fn settle(&self, outcome: Outcome) -> bool {
        self.0.settle(match outcome {
            Outcome::Done { boots } => fake::Outcome::Done { boots },
            Outcome::Undone => fake::Outcome::Undone,
        })
    }

    fn someone_else_updates(&self) -> bool {
        self.0.someone_else_updates(STACK_NAME)
    }

    fn is_changing(&self) -> bool {
        self.0.stack(STACK_NAME).is_some_and(|stack| {
            matches!(
                stack.status.as_str(),
                "CREATE_IN_PROGRESS" | "UPDATE_IN_PROGRESS"
            )
        })
    }

    fn is_missing(&self) -> bool {
        self.0.stack(STACK_NAME).is_none()
    }

    fn is_protected(&self) -> bool {
        self.0
            .stack(STACK_NAME)
            .is_some_and(|stack| stack.protected)
    }

    fn change_sets(&self) -> usize {
        self.0.lock().sets.len()
    }

    fn executions(&self) -> Vec<ChangeSetId> {
        self.0
            .lock()
            .executions
            .iter()
            .map(|id| ChangeSetId::new(id.as_str()))
            .collect()
    }

    fn plans(&self) -> u32 {
        self.0.lock().plans
    }

    fn execute_asks(&self) -> u32 {
        self.0.lock().execute_asks
    }

    fn lose_execute_answers(&self, count: u32) {
        self.0.lock().lose_execute_answers = count;
    }

    fn refuse_executes(&self, count: u32) {
        self.0.lock().refuse_executes = count;
    }
}

fn session_with<C: Stand>(cloud: &C, stacks: Arc<dyn Stacks>, version: &str, poll: u64) -> Session {
    session_kept(cloud, stacks, version, poll, &MemoryAudit::default())
}

fn session_kept<C: Stand>(
    cloud: &C,
    stacks: Arc<dyn Stacks>,
    version: &str,
    poll: u64,
    audit: &MemoryAudit,
) -> Session {
    Arc::new(SetupSession::new(
        stacks,
        cloud.releases(),
        release(version),
        Duration::from_millis(poll),
        Audited {
            audit: Arc::new(audit.clone()),
            subject: Subject {
                setup: 1,
                profile: "team".to_owned(),
                region: "eu-west-1".to_owned(),
            },
            by: "admin".to_owned(),
        },
    ))
}

fn session<C: Stand>(cloud: &C, version: &str) -> Session {
    session_with(cloud, cloud.stacks(), version, 2)
}

async fn settle_when_changing<C: Stand>(cloud: &C, outcome: Outcome) {
    while !cloud.is_changing() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert!(cloud.settle(outcome));
}

async fn approve_and_settle<C: Stand>(session: &Session, cloud: &C, outcome: Outcome) {
    let approving = tokio::spawn({
        let session = session.clone();
        async move { session.approve().await }
    });
    settle_when_changing(cloud, outcome).await;
    approving.await.expect("the approve finishes");
}

async fn scenario_011_a_first_setup_is_ready_once_protected_and_served<C: Stand>() {
    let cloud = C::empty().await;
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
    assert!(!shown.changes.is_empty());
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    assert_eq!(session.view().step, Step::Ready);
    assert!(cloud.is_protected());
    assert_eq!(cloud.executions().len(), 1);
}

async fn scenario_009_a_lost_execute_answer_runs_the_change_set_once<C: Stand>() {
    let cloud = C::empty().await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    cloud.lose_execute_answers(2);
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    assert_eq!(session.view().step, Step::Ready);
    assert_eq!(cloud.executions().len(), 1);
}

async fn scenario_009_someone_elses_update_sends_the_admin_back_to_a_fresh_change_set<C: Stand>() {
    let cloud = C::created("1.0.0", true).await;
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

async fn scenario_009_going_back_leaves_no_change_set<C: Stand>() {
    let cloud = C::empty().await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    assert_eq!(cloud.change_sets(), 1);
    session.back().await;
    assert_eq!(cloud.change_sets(), 0);
    assert_eq!(session.view().step, Step::Offering(Offer::Create));
    assert!(cloud.executions().is_empty());
    session.plan(Some(form())).await;
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    assert_eq!(session.view().step, Step::Ready);
    assert_eq!(cloud.executions().len(), 1);
}

async fn scenario_010_a_failed_first_creation_is_removed_and_tried_again<C: Stand>() {
    let cloud = C::empty().await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    approve_and_settle(&session, &cloud, Outcome::Undone).await;
    assert_eq!(
        session.view().step,
        Step::Failed(Failure::Undone(Some(Offer::Create)))
    );
    session.remove().await;
    assert!(!cloud.is_missing());
    session.again().await;
    assert_eq!(session.view().step, Step::Removable);
    session.remove().await;
    assert!(cloud.is_missing());
    assert_eq!(session.view().step, Step::Offering(Offer::Create));
}

async fn scenario_010_a_failed_update_offers_no_removal<C: Stand>() {
    let cloud = C::created("1.0.0", true).await;
    let session = session(&cloud, "1.1.0");
    session.begin().await;
    session.plan(None).await;
    approve_and_settle(&session, &cloud, Outcome::Undone).await;
    assert_eq!(
        session.view().step,
        Step::Failed(Failure::Undone(Some(Offer::Update)))
    );
    session.remove().await;
    assert!(!cloud.is_missing());
    session.again().await;
    assert_eq!(session.view().step, Step::Offering(Offer::Update));
}

async fn scenario_010_a_foreign_stack_is_never_planned_against<C: Stand>() {
    let cloud = C::foreign().await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    assert_eq!(session.view().step, Step::Refused);
    session.plan(Some(form())).await;
    session.approve().await;
    session.again().await;
    assert_eq!(session.view().step, Step::Refused);
    assert_eq!(cloud.plans(), 0);
}

async fn scenario_011_an_update_the_gateway_does_not_boot_is_not_ready<C: Stand>() {
    let cloud = C::created("1.0.0", true).await;
    let session = session(&cloud, "1.1.0");
    session.begin().await;
    session.plan(None).await;
    approve_and_settle(&session, &cloud, Outcome::Done { boots: false }).await;
    assert_eq!(session.view().step, Step::Failed(Failure::NotServing));
}

async fn scenario_011_a_found_stack_gets_protection_before_it_is_ready<C: Stand>() {
    let cloud = C::created("1.0.0", false).await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    assert_eq!(session.view().step, Step::Ready);
    assert!(cloud.is_protected());
    assert_eq!(cloud.plans(), 0);
}

struct SlowFirstPlan {
    cloud: Arc<dyn Stacks>,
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
    ) -> Result<Option<ChangeSetId>, StackError> {
        let plan = self.cloud.plan(run, offer, form, release).await;
        if !self.held_one.swap(true, Ordering::SeqCst) {
            self.waiting.notify_one();
            self.release.notified().await;
        }
        plan
    }

    async fn shown(&self, set: &ChangeSetId) -> Result<Vec<Change>, StackError> {
        self.cloud.shown(set).await
    }

    async fn discard(&self, set: &ChangeSetId) -> Result<(), StackError> {
        self.cloud.discard(set).await
    }

    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        self.cloud.execute(set).await
    }

    async fn settled(&self) -> Result<Option<Settled>, StackError> {
        self.cloud.settled().await
    }

    async fn asked(&self) -> Result<Vec<Change>, StackError> {
        self.cloud.asked().await
    }

    async fn progress(&self) -> Result<Progress, StackError> {
        self.cloud.progress().await
    }

    async fn protect(&self) -> Result<(), StackError> {
        self.cloud.protect().await
    }

    async fn remove(&self) -> Result<(), StackError> {
        self.cloud.remove().await
    }
}

async fn scenario_009_a_late_plan_from_an_earlier_run_does_not_replace_the_shown_changes<
    C: Stand,
>() {
    let cloud = C::empty().await;
    let stacks = Arc::new(SlowFirstPlan {
        cloud: cloud.stacks(),
        held_one: AtomicBool::new(false),
        waiting: Notify::new(),
        release: Notify::new(),
    });
    let session = session_with(&cloud, stacks.clone(), "1.0.0", 2);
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
    assert!(!after.changes.is_empty());
    assert!(set.as_str().contains("nessa-2-"));
}

async fn scenario_009_an_execute_is_not_asked_again_once_the_admin_has_started_over<C: Stand>() {
    let cloud = C::empty().await;
    let session = session_with(&cloud, cloud.stacks(), "1.0.0", 200);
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

macro_rules! against {
    ($name:ident, $stand:ty) => {
        mod $name {
        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_011_a_first_setup_is_ready_once_protected_and_served() {
            super::scenario_011_a_first_setup_is_ready_once_protected_and_served::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_009_a_lost_execute_answer_runs_the_change_set_once() {
            super::scenario_009_a_lost_execute_answer_runs_the_change_set_once::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_009_someone_elses_update_sends_the_admin_back_to_a_fresh_change_set() {
            super::scenario_009_someone_elses_update_sends_the_admin_back_to_a_fresh_change_set::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_009_going_back_leaves_no_change_set() {
            super::scenario_009_going_back_leaves_no_change_set::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_010_a_failed_first_creation_is_removed_and_tried_again() {
            super::scenario_010_a_failed_first_creation_is_removed_and_tried_again::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_010_a_failed_update_offers_no_removal() {
            super::scenario_010_a_failed_update_offers_no_removal::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_010_a_foreign_stack_is_never_planned_against() {
            super::scenario_010_a_foreign_stack_is_never_planned_against::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_011_an_update_the_gateway_does_not_boot_is_not_ready() {
            super::scenario_011_an_update_the_gateway_does_not_boot_is_not_ready::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_011_a_found_stack_gets_protection_before_it_is_ready() {
            super::scenario_011_a_found_stack_gets_protection_before_it_is_ready::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_009_a_late_plan_from_an_earlier_run_does_not_replace_the_shown_changes() {
            super::scenario_009_a_late_plan_from_an_earlier_run_does_not_replace_the_shown_changes::<$stand>().await;
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn spec_awsdep_009_an_execute_is_not_asked_again_once_the_admin_has_started_over() {
            super::scenario_009_an_execute_is_not_asked_again_once_the_admin_has_started_over::<$stand>().await;
        }
        }
    };
}

against!(memory, super::MemoryCloud);
against!(cloudformation, super::Real);

fn mutations(cloud: &FakeCloudFormation) -> Vec<String> {
    cloud
        .lock()
        .requests
        .iter()
        .filter(|action| {
            !["Describe", "List", "AmazonSSM.Get"]
                .iter()
                .any(|read| action.starts_with(read))
        })
        .cloned()
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_first_plan_carries_the_form_the_release_and_the_deployment_tags() {
    let cloud = serve().await;
    let stacks = client(&cloud);
    let plan = planned(
        &stacks,
        Run::FIRST,
        Offer::Create,
        Some(&form()),
        &release("1.0.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    assert_eq!(
        plan.changes.len(),
        template().resources().len() - 3,
        "everything but the DNS record and the enterprise's port and secret: no zone holds the name, and no enterprise is named"
    );
    assert!(plan.changes.len() > 50, "the changes span pages");
    let stack = cloud.stack(STACK_NAME).expect("a stack in review");
    assert_eq!(stack.status, "REVIEW_IN_PROGRESS");
    let set = cloud.lock().sets[0].clone();
    assert_eq!(set.id, plan.set.as_str());
    assert_eq!(
        set.tags,
        [(DEPLOYMENT_TAG, "nessa"), ("nessa_cell", "main")]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect()
    );
    let reads = |name: &str| set.parameters.get(name).cloned().unwrap_or_default();
    assert_eq!(reads("GatewayAddress"), "team.example.com");
    assert_eq!(reads("AdminEmail"), "admin@example.com");
    assert_eq!(reads("HostedZoneId"), "");
    assert_eq!(reads("NessaVersion"), "1.0.0");
    assert_eq!(reads("BundleUrl"), "https://example.invalid/1.0.0.tar.zst");
    assert_eq!(reads("BundleSha256"), "0".repeat(64));
    assert_eq!(
        reads("SandboxArchiveUrl"),
        "https://example.invalid/sandbox-1.0.0.tar.gz"
    );
    assert_eq!(reads("SandboxArchiveSha256"), "5".repeat(64));
    assert_eq!(reads("HostImageId"), IMAGE);
    assert_eq!(reads("DeploymentId"), "nessa");
    assert_eq!(cloud.lock().refused_signatures, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_an_update_keeps_every_earlier_value_but_the_release() {
    let cloud = serve().await;
    put_created(&cloud, "1.0.0", true);
    let stacks = client(&cloud);
    let other = Form {
        gateway_address: "elsewhere.example.com".to_owned(),
        admin_email: "someone@example.com".to_owned(),
        sizes: Sizes {
            gateway: "t3.small".to_owned(),
            database: "db.t4g.micro".to_owned(),
            two_zones: false,
        },
        sign_in: None,
    };
    let plan = planned(
        &stacks,
        Run::FIRST,
        Offer::Update,
        Some(&other),
        &release("1.1.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    assert!(plan.changes.iter().all(|change| !change.replaces));
    let set = cloud.lock().sets[0].clone();
    let before = cloud.stack(STACK_NAME).expect("the stack").parameters;
    for (name, value) in &set.parameters {
        let expected = match name.as_str() {
            "NessaVersion" => "1.1.0",
            "BundleUrl" => "https://example.invalid/1.1.0.tar.zst",
            "SandboxArchiveUrl" => "https://example.invalid/sandbox-1.1.0.tar.gz",
            _ => before.get(name).map(String::as_str).unwrap_or_default(),
        };
        assert_eq!(value, expected, "{name}");
    }
    assert_eq!(
        set.parameters.get("HostImageId").map(String::as_str),
        Some("ami-0aaaaaaaaaaaaaaaa")
    );
    assert_eq!(set.tags, cloud.stack(STACK_NAME).expect("the stack").tags);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsimg_007_a_release_with_another_sandbox_archive_or_none_is_another_release() {
    let cloud = serve().await;
    put_created(&cloud, "1.0.0", true);
    let stacks = client(&cloud);
    let on = |sandbox: Option<SandboxArchive>| Release {
        sandbox,
        ..release("1.0.0")
    };
    let other = SandboxArchive {
        sha256: "6".repeat(64),
        ..sandbox("1.0.0").expect("an archive")
    };
    for (release, same) in [
        (on(sandbox("1.0.0")), true),
        (on(Some(other)), false),
        (on(None), false),
    ] {
        assert_eq!(
            stacks.look(&release).await,
            Ok(Seen::Created {
                protected: true,
                on_this_release: same
            })
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_stack_without_the_tag_is_foreign_and_untouched() {
    let cloud = serve().await;
    cloud.put_stack(STACK_NAME, "ROLLBACK_COMPLETE", &[("team", "other")], None);
    let stacks = client(&cloud);
    assert_eq!(stacks.look(&release("1.0.0")).await, Ok(Seen::Foreign));
    for offer in [Offer::Create, Offer::Update] {
        let planned = planned(&stacks, Run::FIRST, offer, Some(&form()), &release("1.0.0")).await;
        assert!(matches!(planned, Err(StackError::Denied(_))));
    }
    assert!(matches!(stacks.protect().await, Err(StackError::Denied(_))));
    assert!(matches!(stacks.remove().await, Err(StackError::Denied(_))));
    assert!(matches!(stacks.settled().await, Err(StackError::Denied(_))));
    assert!(mutations(&cloud).is_empty());
    assert!(cloud.stack(STACK_NAME).is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_refused_profile_reads_as_denied() {
    let cloud = serve().await;
    cloud.lock().denied.push("DescribeStacks".to_owned());
    assert!(matches!(
        client(&cloud).look(&release("1.0.0")).await,
        Err(StackError::Denied(_))
    ));
    let other = serve().await;
    let api = CloudFormationStacks::api(
        &other.endpoint(),
        fake::REGION,
        Arc::new(StaticKeys(AwsKeys {
            access_key: fake::ACCESS_KEY.to_owned(),
            secret_key: SecretValue::new("another secret"),
            session_token: None,
            expires_at_ms: None,
        })),
        Duration::from_secs(10),
    )
    .expect("the client is built");
    let stacks = CloudFormationStacks::new(
        api,
        template(),
        images(&other),
        zones(&other),
        sign_ins(&other),
        Duration::from_millis(2),
    );
    assert!(matches!(
        stacks.look(&release("1.0.0")).await,
        Err(StackError::Denied(_))
    ));
    assert_eq!(other.lock().refused_signatures, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_stack_that_needs_a_hand_is_named() {
    for status in ["UPDATE_ROLLBACK_FAILED", "ROLLBACK_FAILED", "DELETE_FAILED"] {
        let cloud = serve().await;
        cloud.put_stack(STACK_NAME, status, &[(DEPLOYMENT_TAG, "nessa")], None);
        let stacks = client(&cloud);
        let seen = stacks.look(&release("1.0.0")).await;
        assert!(
            matches!(&seen, Err(StackError::Stuck(reason)) if reason.contains(status)),
            "{seen:?}"
        );
        assert!(matches!(stacks.remove().await, Err(StackError::Denied(_))));
        assert!(mutations(&cloud).is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_change_set_that_fails_leaves_nothing_behind() {
    let cloud = serve().await;
    put_created(&cloud, "1.0.0", true);
    let same = Release {
        version: "1.0.0".to_owned(),
        bundle_url: "https://example.invalid/earlier.tar.zst".to_owned(),
        bundle_sha256: "0".repeat(64),
        sandbox: sandbox("earlier"),
    };
    let stacks = client(&cloud);
    let set = stacks
        .plan(Run::FIRST, Offer::Update, None, &same)
        .await
        .expect("the change set is asked for")
        .expect("the stack takes a plan");
    let shown = stacks.shown(&set).await;
    assert!(
        matches!(&shown, Err(StackError::Unavailable(reason)) if reason.contains("didn't contain changes")),
        "{shown:?}"
    );
    assert_eq!(mutations(&cloud), ["CreateChangeSet"]);

    for (slow, deleted) in [(151, true), (10_000, false)] {
        let cloud = Real::created("1.0.0", true).await;
        cloud.0.lock().slow_sets = slow;
        let audit = MemoryAudit::default();
        let session = session_kept(&cloud, cloud.stacks(), "1.1.0", 1, &audit);
        session.begin().await;
        session.plan(None).await;
        let view = session.view();
        assert_eq!(view.step, Step::Planning(Offer::Update));
        assert!(
            matches!(&view.trouble, Some(StackError::Unavailable(reason)) if reason.contains("not ready in time")),
            "{view:?}"
        );
        assert_eq!(mutations(&cloud.0), ["CreateChangeSet", "DeleteChangeSet"]);
        assert_eq!(asked(&audit), mutations(&cloud.0));
        assert_eq!(cloud.0.lock().sets.is_empty(), deleted);
        let last = audit.kept().pop().expect("the deletion's answer");
        if deleted {
            assert_eq!(last.stage, Stage::Answered(Ok(Answer::Done)));
        } else {
            assert!(
                matches!(&last.stage, Stage::Answered(Err(StackError::Unavailable(reason))) if reason.contains("InvalidChangeSetStatus")),
                "what AWS said to the deletion is kept: {last:?}"
            );
        }
    }
}

fn asked(audit: &MemoryAudit) -> Vec<String> {
    audit
        .kept()
        .into_iter()
        .filter(|evidence| evidence.stage == Stage::Asked)
        .map(|evidence| {
            match evidence.write {
                Write::Plan(_) => "CreateChangeSet",
                Write::Discard(_) => "DeleteChangeSet",
                Write::Execute(_) => "ExecuteChangeSet",
                Write::Protect => "UpdateTerminationProtection",
                Write::Remove => "DeleteStack",
            }
            .to_owned()
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_every_changing_call_aws_received_has_its_asking_kept() {
    let cloud = Real::empty().await;
    let audit = MemoryAudit::default();
    let session = session_kept(&cloud, cloud.stacks(), "1.0.0", 2, &audit);
    session.begin().await;
    session.plan(Some(form())).await;
    session.back().await;
    session.plan(Some(form())).await;
    approve_and_settle(&session, &cloud, Outcome::Undone).await;
    session.again().await;
    session.remove().await;
    session.plan(Some(form())).await;
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    assert_eq!(session.view().step, Step::Ready);
    assert_eq!(
        mutations(&cloud.0),
        [
            "CreateChangeSet",
            "DeleteChangeSet",
            "CreateChangeSet",
            "ExecuteChangeSet",
            "DeleteStack",
            "CreateChangeSet",
            "ExecuteChangeSet",
            "UpdateTerminationProtection",
        ]
    );
    assert_eq!(asked(&audit), mutations(&cloud.0));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_change_set_still_being_made_is_waited_for() {
    let cloud = serve().await;
    cloud.lock().slow_sets = 3;
    let plan = planned(
        &client(&cloud),
        Run::FIRST,
        Offer::Create,
        Some(&form()),
        &release("1.0.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    assert_eq!(
        plan.changes.len(),
        template().resources().len() - 3,
        "everything but the DNS record and the enterprise's port and secret: no zone holds the name, and no enterprise is named"
    );
    let asked = cloud
        .lock()
        .requests
        .iter()
        .filter(|action| *action == "DescribeChangeSet")
        .count();
    assert!(asked >= 4, "{asked}");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_010_only_a_stack_whose_first_creation_failed_is_removed() {
    let cloud = serve().await;
    put_created(&cloud, "1.0.0", false);
    let stacks = client(&cloud);
    assert!(matches!(stacks.remove().await, Err(StackError::Denied(_))));
    assert!(mutations(&cloud).is_empty());
    let failed = serve().await;
    failed.lock().slow_deletes = 2;
    failed.put_stack(
        STACK_NAME,
        "ROLLBACK_COMPLETE",
        &[(DEPLOYMENT_TAG, "nessa")],
        None,
    );
    let stacks = client(&failed);
    assert_eq!(
        stacks.look(&release("1.0.0")).await,
        Ok(Seen::FirstCreationFailed)
    );
    assert_eq!(stacks.remove().await, Ok(()));
    assert!(failed.stack(STACK_NAME).is_none());
    assert_eq!(stacks.look(&release("1.0.0")).await, Ok(Seen::Missing));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_009_an_execute_says_whether_the_change_set_ran() {
    let cloud = serve().await;
    put_created(&cloud, "1.0.0", true);
    let stacks = client(&cloud);
    let plan = |run| {
        let stacks = &stacks;
        async move {
            planned(stacks, run, Offer::Update, None, &release("1.1.0"))
                .await
                .expect("the plan is made")
                .expect("the stack takes a plan")
        }
    };
    let stale = plan(Run::FIRST).await;
    assert!(cloud.someone_else_updates(STACK_NAME));
    assert_eq!(
        stacks.execute(&stale.set).await,
        Ok(ExecuteAnswer::NoLongerFits)
    );
    assert!(cloud.settle(fake::Outcome::Done { boots: true }));
    let fresh = plan(Run::FIRST).await;
    assert_eq!(stacks.execute(&fresh.set).await, Ok(ExecuteAnswer::Started));
    assert_eq!(
        stacks.execute(&fresh.set).await,
        Ok(ExecuteAnswer::AlreadyRan)
    );
    assert!(cloud.settle(fake::Outcome::Done { boots: true }));
    assert_eq!(
        stacks.execute(&fresh.set).await,
        Ok(ExecuteAnswer::AlreadyRan)
    );
    assert_eq!(
        stacks.settled().await,
        Ok(Some(Settled::Applied(Some(fresh.set.clone()))))
    );
    assert_eq!(
        stacks.execute(&ChangeSetId::new("nessa-9-unknown")).await,
        Ok(ExecuteAnswer::NoLongerFits)
    );
    assert_eq!(cloud.lock().executions, vec![fresh.set.as_str().to_owned()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_review_stack_without_the_tag_is_an_empty_stack_not_a_foreign_one() {
    let cloud = serve().await;
    cloud.put_stack(STACK_NAME, "REVIEW_IN_PROGRESS", &[], None);
    let stacks = client(&cloud);
    assert_eq!(stacks.look(&release("1.0.0")).await, Ok(Seen::InReview));
    assert!(matches!(stacks.remove().await, Err(StackError::Denied(_))));
    assert!(matches!(
        stacks.protect().await,
        Err(StackError::Unavailable(_))
    ));
    assert!(mutations(&cloud).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_010_going_back_never_deletes_a_stack() {
    let cloud = serve().await;
    let stacks = client(&cloud);
    let plan = planned(
        &stacks,
        Run::FIRST,
        Offer::Create,
        Some(&form()),
        &release("1.0.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    stacks.discard(&plan.set).await.expect("it is discarded");
    stacks.discard(&plan.set).await.expect("twice is fine");
    assert_eq!(
        mutations(&cloud),
        ["CreateChangeSet", "DeleteChangeSet", "DeleteChangeSet"]
    );
    assert!(cloud.lock().sets.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_013_a_change_set_whose_answer_was_lost_is_found_by_its_name() {
    for created in [false, true] {
        let cloud = serve().await;
        if created {
            put_created(&cloud, "1.0.0", true);
        }
        cloud.lock().lose_plan_answers = 1;
        let offer = if created {
            Offer::Update
        } else {
            Offer::Create
        };
        let plan = planned(
            &client(&cloud),
            Run::FIRST,
            offer,
            Some(&form()),
            &release("1.1.0"),
        )
        .await
        .expect("the plan is made")
        .expect("the stack takes a plan");
        let sets = cloud.lock().sets.clone();
        assert_eq!(sets.len(), 1, "no second change set was made");
        assert_eq!(sets[0].id, plan.set.as_str());
        assert!(!plan.changes.is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_015_a_first_setup_takes_the_regions_current_amazon_linux_image() {
    let cloud = serve().await;
    assert_eq!(images(&cloud).current().await, Ok(IMAGE.to_owned()));
    cloud.lock().host_image = Some("not an image".to_owned());
    assert!(matches!(
        images(&cloud).current().await,
        Err(StackError::Unavailable(_))
    ));
    cloud.lock().host_image = None;
    let planned = planned(
        &client(&cloud),
        Run::FIRST,
        Offer::Create,
        Some(&form()),
        &release("1.0.0"),
    )
    .await;
    assert!(
        matches!(planned, Err(StackError::Unavailable(_))),
        "{planned:?}"
    );
    assert!(
        mutations(&cloud).is_empty(),
        "nothing is made without an image"
    );
    cloud
        .lock()
        .denied
        .push("AmazonSSM.GetParameter".to_owned());
    assert!(matches!(
        images(&cloud).current().await,
        Err(StackError::Denied(_))
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_011_the_gateway_is_asked_until_it_names_the_release() {
    let cloud = serve().await;
    let asks = |count| {
        GatewayRelease::new(
            Arc::new(FixedOrigin(cloud.endpoint())),
            Duration::from_secs(5),
            Duration::from_millis(20),
            count,
        )
        .expect("the release reader is built")
    };
    assert_eq!(asks(2).serves(&release("1.1.0")).await, Ok(false));
    cloud.lock().serving = Some("1.0.0".to_owned());
    assert_eq!(asks(2).serves(&release("1.1.0")).await, Ok(false));
    let later = tokio::spawn({
        let cloud = cloud.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            cloud.lock().serving = Some("1.1.0".to_owned());
        }
    });
    assert_eq!(asks(200).serves(&release("1.1.0")).await, Ok(true));
    later.await.expect("the gateway came up");
}

struct Exports {
    answers: std::sync::Mutex<Vec<Result<Option<String>, String>>>,
    asked: std::sync::Mutex<Vec<String>>,
}

#[async_trait]
impl KeyExport for Exports {
    async fn export(&self, profile: &str) -> Result<Option<String>, String> {
        self.asked.lock().unwrap().push(profile.to_owned());
        self.answers.lock().unwrap().remove(0)
    }
}

fn exports(answers: Vec<Result<Option<String>, String>>) -> Arc<Exports> {
    Arc::new(Exports {
        answers: std::sync::Mutex::new(answers),
        asked: std::sync::Mutex::new(Vec::new()),
    })
}

fn exported(access: &str, expiration: Option<&str>) -> Result<Option<String>, String> {
    let mut answer = serde_json::json!({
        "Version": 1,
        "AccessKeyId": access,
        "SecretAccessKey": "exported secret",
        "SessionToken": "exported token",
    });
    if let Some(expiration) = expiration {
        answer["Expiration"] = expiration.into();
    }
    Ok(Some(answer.to_string()))
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_014_a_profile_gives_the_keys_the_aws_cli_exports_and_asks_again_near_expiry() {
    let export = exports(vec![
        exported("AKIAFIRST", Some("2020-01-01T00:00:00+00:00")),
        exported("AKIASECOND", Some("2999-01-01T00:00:00Z")),
    ]);
    let keys = ProfileKeys::new("team", export.clone(), "/nonexistent".into()).expect("a profile");
    let first = keys.keys().await.expect("keys");
    assert_eq!(first.access_key, "AKIAFIRST");
    assert_eq!(
        first.session_token.expect("a token").expose(),
        "exported token"
    );
    assert_eq!(keys.keys().await.expect("keys").access_key, "AKIASECOND");
    assert_eq!(keys.keys().await.expect("keys").access_key, "AKIASECOND");
    assert_eq!(*export.asked.lock().unwrap(), ["team", "team"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_014_without_the_aws_cli_a_profile_with_keys_in_the_file_still_works() {
    let folder = std::env::temp_dir().join(format!("nessa-aws-setup-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("credentials");
    std::fs::write(
        &file,
        "[default]\naws_access_key_id = AKIADEFAULT\naws_secret_access_key = one\n\n[team]\naws_access_key_id=AKIATEAM\naws_secret_access_key = two\n\n[sso]\nregion = us-east-1\n",
    )
    .expect("a file");
    let keys = |profile: &str| {
        ProfileKeys::new(profile, exports(vec![Ok(None)]), file.clone()).expect("a profile")
    };
    let team = keys("team").keys().await.expect("keys");
    assert_eq!(team.access_key, "AKIATEAM");
    assert_eq!(team.secret_key.expose(), "two");
    assert!(team.session_token.is_none());
    let refused = keys("sso").keys().await.expect_err("no keys in the file");
    assert!(refused.reason().contains("needs the AWS CLI"), "{refused}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_014_what_the_aws_cli_refuses_is_said_and_nothing_is_kept() {
    let export = exports(vec![
        Err("Error loading SSO Token: Token for team does not exist".to_owned()),
        Ok(Some("{\"Version\":2}".to_owned())),
        exported("AKIATHIRD", None),
    ]);
    let keys = ProfileKeys::new("team", export, "/nonexistent".into()).expect("a profile");
    assert!(keys
        .keys()
        .await
        .expect_err("refused")
        .reason()
        .contains("SSO Token"));
    assert!(keys.keys().await.is_err());
    assert_eq!(keys.keys().await.expect("keys").access_key, "AKIATHIRD");
    assert!(ProfileKeys::new("--debug", exports(vec![]), "/nonexistent".into()).is_err());
    assert!(ProfileKeys::new("a b", exports(vec![]), "/nonexistent".into()).is_err());
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_014_the_aws_cli_is_asked_for_the_profile_and_its_refusal_is_read() {
    use nessa_aws_setup::infrastructure::AwsCli;
    use std::os::unix::fs::PermissionsExt;
    let folder = std::env::temp_dir().join(format!("nessa-aws-cli-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let program = folder.join("aws");
    std::fs::write(
        &program,
        "#!/bin/sh\nif [ \"$3\" = \"--profile=team\" ]; then echo \"said $*\"; else echo >&2; echo 'no such profile' >&2; echo 'more' >&2; exit 3; fi\n",
    )
    .expect("a program");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("a mode");
    let cli = AwsCli::new(&program);
    assert_eq!(
        cli.export("team").await,
        Ok(Some(
            "said configure export-credentials --profile=team --format=process\n".to_owned()
        ))
    );
    assert_eq!(cli.export("other").await, Err("no such profile".to_owned()));
    assert_eq!(
        AwsCli::new(folder.join("absent")).export("team").await,
        Ok(None)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

fn zone(id: &str, name: &str, private: bool, records: &[(&str, &str)]) -> FakeZone {
    FakeZone {
        id: id.to_owned(),
        name: name.to_owned(),
        private,
        records: records
            .iter()
            .map(|(name, kind)| ((*name).to_owned(), (*kind).to_owned()))
            .collect(),
    }
}

async fn zone_planned(held: Vec<FakeZone>, address: &str) -> (FakeCloudFormation, String) {
    let cloud = serve().await;
    cloud.lock().zones = held;
    let form = Form {
        gateway_address: address.to_owned(),
        admin_email: "admin@example.com".to_owned(),
        sizes: Sizes {
            gateway: "t3.small".to_owned(),
            database: "db.t4g.micro".to_owned(),
            two_zones: false,
        },
        sign_in: None,
    };
    planned(
        &client(&cloud),
        Run::FIRST,
        Offer::Create,
        Some(&form),
        &release("1.0.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    let zone = cloud.lock().sets[0]
        .parameters
        .get("HostedZoneId")
        .cloned()
        .expect("the change set names the zone parameter");
    assert_eq!(cloud.lock().refused_signatures, 0);
    (cloud, zone)
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_the_public_zone_that_holds_the_name_gets_the_record() {
    let (cloud, chosen) = zone_planned(
        vec![
            zone("Z0PRIVATE", "team.example.com", true, &[]),
            zone(
                "Z1PUBLIC",
                "example.com",
                false,
                &[("www.example.com", "A")],
            ),
            zone("Z2OTHER", "example.net", false, &[]),
        ],
        "team.example.com",
    )
    .await;
    assert_eq!(chosen, "Z1PUBLIC");
    let asked = cloud.lock().requests.clone();
    let before = |call: &str| asked.iter().position(|sent| sent == call);
    assert!(before("ListHostedZonesByName") < before("CreateChangeSet"));
    assert!(before("ListResourceRecordSets") < before("CreateChangeSet"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_the_longest_zone_name_wins() {
    let (_, chosen) = zone_planned(
        vec![
            zone("Z1WIDE", "example.com", false, &[]),
            zone("Z2NEAR", "team.example.com", false, &[]),
        ],
        "gateway.team.example.com",
    )
    .await;
    assert_eq!(chosen, "Z2NEAR");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_no_zone_makes_no_record() {
    let (cloud, chosen) = zone_planned(
        vec![zone("Z2OTHER", "example.net", false, &[])],
        "team.example.com",
    )
    .await;
    assert_eq!(chosen, "");
    let asked = cloud.lock().requests.clone();
    assert_eq!(
        asked
            .iter()
            .filter(|sent| *sent == "ListHostedZonesByName")
            .count(),
        2,
        "the name and its parent were each asked for: {asked:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_two_public_zones_of_one_name_make_no_record() {
    let (_, chosen) = zone_planned(
        vec![
            zone("Z1FIRST", "example.com", false, &[]),
            zone("Z2SECOND", "example.com", false, &[]),
        ],
        "team.example.com",
    )
    .await;
    assert_eq!(chosen, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_a_cut_list_of_the_name_makes_no_record() {
    let cloud = serve().await;
    cloud.lock().zones = vec![
        zone("Z1FIRST", "example.com", true, &[]),
        zone("Z2SECOND", "example.com", false, &[]),
        zone("Z3THIRD", "example.com", false, &[]),
    ];
    cloud.lock().zones_per_answer = Some(2);
    assert_eq!(zones(&cloud).holding("team.example.com").await, Ok(None));
    cloud.lock().zones.truncate(2);
    cloud.lock().zones_per_answer = Some(1);
    assert_eq!(zones(&cloud).holding("team.example.com").await, Ok(None));
    cloud.lock().zones_per_answer = None;
    assert_eq!(
        zones(&cloud).holding("team.example.com").await,
        Ok(Some("Z2SECOND".to_owned()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_a_name_that_already_points_somewhere_is_left_alone() {
    for kind in ["A", "CNAME"] {
        let (_, chosen) = zone_planned(
            vec![zone(
                "Z1PUBLIC",
                "example.com",
                false,
                &[("team.example.com", kind), ("zebra.example.com", "A")],
            )],
            "team.example.com",
        )
        .await;
        assert_eq!(chosen, "", "a {kind} record is kept");
    }
    let (_, chosen) = zone_planned(
        vec![zone(
            "Z1PUBLIC",
            "example.com",
            false,
            &[("team.example.com", "TXT"), ("zebra.example.com", "A")],
        )],
        "team.example.com",
    )
    .await;
    assert_eq!(chosen, "Z1PUBLIC", "a TXT record is not in the way");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_a_refused_zone_read_makes_nothing() {
    for call in ["ListHostedZonesByName", "ListResourceRecordSets"] {
        let cloud = serve().await;
        cloud.lock().zones = vec![zone("Z1PUBLIC", "example.com", false, &[])];
        cloud.lock().denied.push(call.to_owned());
        let planned = planned(
            &client(&cloud),
            Run::FIRST,
            Offer::Create,
            Some(&form()),
            &release("1.0.0"),
        )
        .await;
        assert!(matches!(planned, Err(StackError::Denied(_))), "{planned:?}");
        assert!(mutations(&cloud).is_empty(), "nothing is made after {call}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_an_update_asks_for_no_zone() {
    let cloud = serve().await;
    cloud.lock().zones = vec![zone("Z1PUBLIC", "example.com", false, &[])];
    put_created(&cloud, "1.0.0", true);
    planned(
        &client(&cloud),
        Run::FIRST,
        Offer::Update,
        None,
        &release("1.1.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    let asked = cloud.lock().requests.clone();
    assert!(
        !asked.iter().any(|sent| sent.starts_with("List")),
        "{asked:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_018_the_answer_says_whether_the_stack_made_the_record() {
    let cloud = serve().await;
    put_created(&cloud, "1.0.0", true);
    assert_eq!(
        client(&cloud).served().await,
        Ok(Some(Served {
            origin: "https://team.example.com".to_owned(),
            address: Some(fake::PUBLIC_ADDRESS.to_owned()),
            recorded: false,
            issuer: None,
        }))
    );
    cloud.lock().stacks[0]
        .parameters
        .insert("HostedZoneId".to_owned(), "Z1PUBLIC".to_owned());
    assert_eq!(
        client(&cloud).served().await,
        Ok(Some(Served {
            origin: "https://team.example.com".to_owned(),
            address: Some(fake::PUBLIC_ADDRESS.to_owned()),
            recorded: true,
            issuer: None,
        }))
    );
    let empty = serve().await;
    assert_eq!(client(&empty).served().await, Ok(None));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_a_name_handed_to_other_name_servers_gets_no_record() {
    let (_, chosen) = zone_planned(
        vec![zone(
            "Z1PUBLIC",
            "example.com",
            false,
            &[("team.example.com", "NS")],
        )],
        "gateway.team.example.com",
    )
    .await;
    assert_eq!(chosen, "", "team.example.com is answered elsewhere");
    let (_, chosen) = zone_planned(
        vec![zone(
            "Z1PUBLIC",
            "example.com",
            false,
            &[("example.com", "NS"), ("other.example.com", "NS")],
        )],
        "gateway.team.example.com",
    )
    .await;
    assert_eq!(
        chosen, "Z1PUBLIC",
        "the zone's own name servers are not a handing over"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_019_a_zone_that_does_not_say_it_is_public_is_not_counted() {
    let listed = nessa_aws_setup::infrastructure::zone_listing(
        "<R><HostedZones><HostedZone><Id>/hostedzone/Z1</Id><Name>example.com.</Name></HostedZone>\
         <HostedZone><Id>/hostedzone/Z2</Id><Name>example.com.</Name><Config><PrivateZone>false</PrivateZone></Config></HostedZone>\
         </HostedZones><IsTruncated>false</IsTruncated></R>",
    )
    .expect("the list is read");
    assert_eq!(
        listed.0.iter().map(|zone| zone.private).collect::<Vec<_>>(),
        [true, false]
    );
    assert!(nessa_aws_setup::infrastructure::zone_listing("<R></R>").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_020_the_file_that_is_shown_is_the_file_that_is_uploaded() {
    let cloud = serve().await;
    let picked = Sizes {
        gateway: "t3.large".to_owned(),
        database: "db.t4g.medium".to_owned(),
        two_zones: true,
    };
    let form = Form {
        sizes: picked.clone(),
        ..form()
    };
    planned(
        &client(&cloud),
        Run::FIRST,
        Offer::Create,
        Some(&form),
        &release("1.0.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    let set = cloud.lock().sets[0].clone();
    let shown = template().text(Some(&picked)).expect("the file");
    assert_eq!(set.template, shown);
    let reads = |name: &str| set.parameters.get(name).cloned().unwrap_or_default();
    assert_eq!(reads("GatewayInstanceType"), "t3.large");
    assert_eq!(reads("DatabaseInstanceClass"), "db.t4g.medium");
    assert_eq!(reads("DatabaseMultiAz"), "true");
    assert_eq!(
        template().text(None).expect("the file"),
        TEMPLATE.trim_end()
    );
}

#[test]
fn spec_awsdep_020_only_the_chosen_sizes_differ_from_the_released_file() {
    let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).expect("JSON");
    let sizes = Sizes {
        gateway: "t3.large".to_owned(),
        database: "db.t4g.medium".to_owned(),
        two_zones: true,
    };
    let sized = template().text(Some(&sizes)).expect("the file");
    let mut expected = read(TEMPLATE);
    for (name, value) in [
        ("GatewayInstanceType", "t3.large"),
        ("DatabaseInstanceClass", "db.t4g.medium"),
        ("DatabaseMultiAz", "true"),
    ] {
        expected["Parameters"][name]["Default"] = value.into();
    }
    assert_eq!(sized, expected.to_string());
}

async fn followed(session: &Session, there: impl Fn(&[Made]) -> bool) -> Vec<Made> {
    for _ in 0..1000 {
        let made = session.view().progress.made;
        if there(&made) {
            return made;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("the progress never came");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_021_a_setup_found_under_way_still_lists_everything_it_makes() {
    let cloud = Real::empty().await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    let all = session.view().changes.len();
    let approving = tokio::spawn({
        let session = session.clone();
        async move { session.approve().await }
    });
    followed(&session, |made| !made.is_empty()).await;
    let looking = tokio::spawn({
        let session = session.clone();
        async move { session.again().await }
    });
    let mut found = session.view();
    let mut looks = 0;
    while !matches!(found.step, Step::Following { mine: None, .. })
        || found.progress.made.is_empty()
    {
        looks += 1;
        assert!(looks < 1000, "the setup found under way showed no progress");
        tokio::time::sleep(Duration::from_millis(2)).await;
        found = session.view();
    }
    assert_eq!(found.step.offer(), Some(Offer::Create));
    assert_eq!(found.changes.len(), all);
    assert!(found.progress.made.len() < all);
    assert!(!found.progress.undoing);
    assert!(cloud.settle(Outcome::Done { boots: true }));
    approving.await.expect("the first look ends");
    looking.await.expect("the setup ends");
    assert_eq!(session.view().step, Step::Ready);
}

fn counted(made: &[Made], state: MadeState) -> usize {
    made.iter().filter(|made| made.state == state).count()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_021_a_first_setup_is_followed_resource_by_resource() {
    let cloud = Real::empty().await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    let all = session.view().changes.len();
    let approving = tokio::spawn({
        let session = session.clone();
        async move { session.approve().await }
    });
    let part = followed(&session, |made| !made.is_empty()).await;
    assert!(counted(&part, MadeState::Done) > 0);
    assert!(counted(&part, MadeState::Working) > 0);
    assert!(part.len() < all);
    assert_eq!(session.view().changes.len(), all);
    assert!(cloud.settle(Outcome::Done { boots: true }));
    approving.await.expect("the setup ends");
    let made = session.view().progress.made;
    assert_eq!(counted(&made, MadeState::Done), all);
    assert_eq!(made.len(), all);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_021_a_failed_setup_says_what_failed_and_what_was_kept() {
    let cloud = Real::empty().await;
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    approve_and_settle(&session, &cloud, Outcome::Undone).await;
    let says = |made: &[Made]| {
        let failed: Vec<_> = made.iter().filter(|made| made.failure.is_some()).collect();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].kind, "AWS::RDS::DBInstance");
        assert_eq!(failed[0].failure.as_deref(), Some(fake::NO_ROOM));
        assert!(counted(made, MadeState::Kept) > 0);
        assert!(counted(made, MadeState::Undone) > 0);
        assert_eq!(counted(made, MadeState::Working), 0);
        assert_eq!(counted(made, MadeState::Undoing), 0);
    };
    says(&session.view().progress.made);
    assert!(session.view().progress.undoing);
    session.again().await;
    assert_eq!(session.view().step, Step::Removable);
    says(&session.view().progress.made);
    session.remove().await;
    assert!(session.view().progress.made.is_empty());
    assert_eq!(session.view().form, Some(form()));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_021_an_earlier_change_is_not_counted_with_this_one() {
    let cloud = Real::empty().await;
    let first = session(&cloud, "1.0.0");
    first.begin().await;
    first.plan(Some(form())).await;
    approve_and_settle(&first, &cloud, Outcome::Done { boots: true }).await;
    let next = session(&cloud, "1.1.0");
    next.begin().await;
    next.plan(None).await;
    let changed = next.view().changes.len();
    approve_and_settle(&next, &cloud, Outcome::Done { boots: true }).await;
    let made = next.view().progress.made;
    assert_eq!(made.len(), changed);
    assert!(made.len() < first.view().progress.made.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_021_a_setup_goes_on_when_its_progress_cannot_be_read() {
    let cloud = Real::empty().await;
    cloud.0.lock().denied.push("DescribeStackEvents".to_owned());
    let session = session(&cloud, "1.0.0");
    session.begin().await;
    session.plan(Some(form())).await;
    approve_and_settle(&session, &cloud, Outcome::Done { boots: true }).await;
    let view = session.view();
    assert_eq!(view.step, Step::Ready);
    assert!(view.progress.made.is_empty());
    assert_eq!(view.trouble, None);
}

async fn company_planned(
    says: Option<&str>,
    company: Option<(&str, &str)>,
) -> (FakeCloudFormation, Result<Option<Plan>, StackError>) {
    let cloud = serve().await;
    cloud.lock().company = says.map(str::to_owned);
    let form = Form {
        sign_in: company.map(|(issuer, client_id)| SignInTyped {
            issuer: issuer.to_owned(),
            client_id: client_id.to_owned(),
            enterprise_name: None,
        }),
        ..form()
    };
    let plan = planned(
        &client(&cloud),
        Run::FIRST,
        Offer::Create,
        Some(&form),
        &release("1.0.0"),
    )
    .await;
    (cloud, plan)
}

fn cognito(plan: &Plan) -> usize {
    plan.changes
        .iter()
        .filter(|change| change.kind.starts_with("AWS::Cognito::"))
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_023_a_companys_own_sign_in_is_checked_and_handed_to_the_stack() {
    let (cloud, plan) = company_planned(
        Some("https://login.example.com/"),
        Some(("https://login.example.com", "nessa-app")),
    )
    .await;
    assert_eq!(cognito(&plan.unwrap().unwrap()), 0);
    let parameters = cloud.lock().sets[0].parameters.clone();
    assert_eq!(parameters["IdentityIssuer"], "https://login.example.com/");
    assert_eq!(parameters["IdentityClientId"], "nessa-app");

    let (cloud, plan) = company_planned(None, None).await;
    assert_eq!(cognito(&plan.unwrap().unwrap()), 6);
    let parameters = cloud.lock().sets[0].parameters.clone();
    assert_eq!(parameters["IdentityIssuer"], "");
    assert_eq!(parameters["IdentityClientId"], "");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_025_an_enterprise_is_named_to_the_stack_and_opens_its_port() {
    let ports = |plan: &Plan| {
        let opened = |change: &&Change| change.kind == "AWS::EC2::SecurityGroupIngress";
        plan.changes.iter().filter(opened).count()
    };
    let asked = |enterprise_name: Option<&str>| Form {
        sign_in: Some(SignInTyped {
            issuer: "https://login.example.com".to_owned(),
            client_id: "nessa-app".to_owned(),
            enterprise_name: enterprise_name.map(str::to_owned),
        }),
        ..form()
    };
    let answered = |form: Form| async move {
        let cloud = serve().await;
        cloud.lock().company = Some("https://login.example.com".to_owned());
        let client = client(&cloud);
        let release = release("1.0.0");
        let plan = planned(&client, Run::FIRST, Offer::Create, Some(&form), &release).await;
        (cloud, plan)
    };
    let (alone, plan) = answered(asked(None)).await;
    let closed = ports(&plan.unwrap().unwrap());
    assert_eq!(alone.lock().sets[0].parameters["EnterpriseName"], "");
    let (named, plan) = answered(asked(Some("Acme Group"))).await;
    assert_eq!(ports(&plan.unwrap().unwrap()), closed + 1);
    let given = named.lock().sets[0].parameters["EnterpriseName"].clone();
    assert_eq!(given, "Acme Group");
    let (refused, plan) = answered(asked(Some("Bob's"))).await;
    assert!(matches!(plan, Err(StackError::Unavailable(told)) if told.contains("enterprise name")));
    assert!(refused.lock().sets.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_023_a_sign_in_that_is_not_the_one_named_makes_nothing() {
    let there = Some("https://login.example.com");
    for (says, issuer, client_id, told) in [
        (
            None,
            "https://login.example.com",
            "nessa",
            "found no sign-in",
        ),
        (
            Some("https://login.example.com/{tenant}"),
            "https://login.example.com",
            "nessa",
            "is not one company's own",
        ),
        (
            Some("https://other.example.com"),
            "https://login.example.com",
            "nessa",
            "names another address: https://other.example.com",
        ),
        (there, "http://login.example.com", "nessa", "https://"),
        (there, "https://login.example.com", "not one", "client id"),
    ] {
        let (cloud, plan) = company_planned(says, Some((issuer, client_id))).await;
        assert!(
            matches!(&plan, Err(StackError::Unavailable(why)) if why.contains(told)),
            "{told}"
        );
        assert!(cloud.lock().sets.is_empty());
        assert!(cloud.stack(STACK_NAME).is_none());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_023_an_update_keeps_the_companys_sign_in() {
    let cloud = serve().await;
    put_created(&cloud, "1.0.0", true);
    {
        let mut held = cloud.lock();
        let parameters = &mut held.stacks[0].parameters;
        parameters.insert(
            "IdentityIssuer".to_owned(),
            "https://gone.example".to_owned(),
        );
        parameters.insert("IdentityClientId".to_owned(), "nessa".to_owned());
    }
    planned(
        &client(&cloud),
        Run::FIRST,
        Offer::Update,
        None,
        &release("1.1.0"),
    )
    .await
    .expect("the plan is made")
    .expect("the stack takes a plan");
    let parameters = cloud.lock().sets[0].parameters.clone();
    assert_eq!(parameters["IdentityIssuer"], "https://gone.example");
    let served = client(&cloud).served().await.expect("the stack is read");
    assert_eq!(
        served.expect("the stack names an address").issuer,
        Some("https://gone.example".to_owned())
    );
    assert_eq!(parameters["IdentityClientId"], "nessa");
}
