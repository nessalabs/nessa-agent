use async_trait::async_trait;
use nessa_aws_setup::application::{
    Accounts, Answer, Change, Desk, DeskError, DeskView, Evidence, Form, GatewayOrigin, Opened,
    Press, Release, ReleaseSource, Releases, Served, Sizes, StackError, Stacks, Stage, Write,
};
use nessa_aws_setup::domain::{
    ChangeSetId, ExecuteAnswer, Lifetime, Offer, Profile, ProfileKind, Progress, Run, Seen,
    Settled, Step,
};
use nessa_aws_setup::infrastructure::{MemoryAudit, MemoryCloud, Outcome, Template};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

struct Clouds(BTreeMap<&'static str, (Option<&'static str>, MemoryCloud)>);

#[async_trait]
impl Accounts for Clouds {
    async fn profiles(&self) -> Vec<Profile> {
        self.0
            .iter()
            .map(|(name, (region, _))| Profile {
                name: (*name).to_owned(),
                region: region.map(str::to_owned),
                kind: ProfileKind::Keys,
                signed_in: None,
            })
            .collect()
    }

    async fn open(&self, profile: &Profile, _region: &str) -> Result<Opened, StackError> {
        let (_, cloud) = &self.0[profile.name.as_str()];
        Ok(Opened {
            stacks: Arc::new(cloud.clone()),
            releases: Arc::new(cloud.clone()),
            origin: Arc::new(Named),
        })
    }
}

struct Asked {
    cloud: MemoryCloud,
    asks: Arc<std::sync::atomic::AtomicU32>,
}

#[async_trait]
impl Accounts for Asked {
    async fn profiles(&self) -> Vec<Profile> {
        vec![Profile {
            name: "team".to_owned(),
            region: Some("eu-west-1".to_owned()),
            kind: ProfileKind::Keys,
            signed_in: None,
        }]
    }

    async fn open(&self, _profile: &Profile, _region: &str) -> Result<Opened, StackError> {
        Ok(Opened {
            stacks: Arc::new(self.cloud.clone()),
            releases: Arc::new(NeverServing(self.asks.clone())),
            origin: Arc::new(Named),
        })
    }
}

struct NeverServing(Arc<std::sync::atomic::AtomicU32>);

#[async_trait]
impl Releases for NeverServing {
    async fn serves(&self, _release: &Release) -> Result<bool, StackError> {
        loop {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }
}

struct Named;

fn team() -> Served {
    Served {
        origin: "https://team.example.com".to_owned(),
        address: Some("203.0.113.10".to_owned()),
        recorded: false,
        issuer: None,
    }
}

#[async_trait]
impl GatewayOrigin for Named {
    async fn served(&self) -> Result<Option<Served>, StackError> {
        Ok(Some(team()))
    }
}

struct Shipped;

#[async_trait]
impl ReleaseSource for Shipped {
    async fn current(&self) -> Result<Release, StackError> {
        Ok(Release {
            version: "1.1.0".to_owned(),
            bundle_url: "https://example.invalid/bundle.tar.zst".to_owned(),
            bundle_sha256: "1".repeat(64),
            sandbox: None,
        })
    }
}

fn desk(clouds: &[(&'static str, Option<&'static str>, &MemoryCloud)]) -> Desk {
    audited(clouds, &MemoryAudit::default())
}

fn audited(
    clouds: &[(&'static str, Option<&'static str>, &MemoryCloud)],
    audit: &MemoryAudit,
) -> Desk {
    Desk::new(
        Arc::new(Clouds(
            clouds
                .iter()
                .map(|(name, region, cloud)| (*name, (*region, (*cloud).clone())))
                .collect(),
        )),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(audit.clone()),
        Duration::from_millis(2),
        Lifetime::new(1),
    )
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

async fn until(desk: &Desk, what: &str, reached: impl Fn(&DeskView) -> bool) -> DeskView {
    for _ in 0..2000 {
        if let Some(view) = desk.read().filter(|view| reached(view)) {
            return view;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("never reached {what}: {:?}", desk.read());
}

fn at(view: &DeskView) -> (u64, u64) {
    (view.setup, view.view.run.get())
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_a_press_answers_at_once_and_the_work_goes_on() {
    let cloud = MemoryCloud::empty();
    let desk = desk(&[("team", Some("eu-west-1"), &cloud)]);
    let begun = desk.begin("team", None, "admin").await.expect("a setup");
    assert_eq!(begun.view.step, Step::Looking);
    assert_eq!(begun.region, "eu-west-1");
    assert_eq!(begun.release, "1.1.0");

    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    let pressed = desk
        .press(setup, run, Press::Plan(Some(form())), "admin")
        .expect("the press is taken");
    assert_eq!(pressed.view.step, Step::Planning(Offer::Create));

    let shown = until(&desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    assert!(!shown.view.changes.is_empty());
    let approved = desk
        .press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    assert!(matches!(approved.view.step, Step::Executing { .. }));
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    assert!(cloud.settle(Outcome::Done { boots: true }));
    until(&desk, "ready", |view| view.view.step == Step::Ready).await;
    assert!(cloud.is_protected());
    assert_eq!(cloud.executions().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_a_press_from_an_earlier_view_is_refused_and_calls_nothing() {
    let cloud = MemoryCloud::empty();
    let desk = desk(&[("team", Some("eu-west-1"), &cloud)]);
    assert_eq!(
        desk.press(1, 0, Press::Approve, "admin"),
        Err(DeskError::NoSetup),
        "nothing is open yet"
    );
    desk.begin("team", None, "admin").await.expect("a setup");
    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    desk.press(setup, run, Press::Plan(Some(form())), "admin")
        .expect("the press is taken");
    until(&desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    desk.press(setup, run, Press::Back, "admin")
        .expect("back is taken");
    let again = until(&desk, "the offer again", |view| {
        view.view.step == Step::Offering(Offer::Create) && view.view.run.get() != run
    })
    .await;

    assert_eq!(
        desk.press(setup, run, Press::Approve, "admin"),
        Err(DeskError::Stale),
        "the run the window saw is over"
    );
    assert_eq!(
        desk.press(setup + 1, again.view.run.get(), Press::Approve, "admin"),
        Err(DeskError::Stale),
        "another setup's press"
    );
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(cloud.executions().is_empty());
    assert_eq!(cloud.plans(), 1);
    assert_eq!(desk.read().expect("still open").view.step, again.view.step);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_picking_a_profile_again_leaves_the_earlier_setup() {
    let first = MemoryCloud::empty();
    let second = MemoryCloud::created("1.1.0", true);
    let desk = desk(&[
        ("team", Some("eu-west-1"), &first),
        ("other", Some("us-east-1"), &second),
    ]);
    desk.begin("team", None, "admin").await.expect("a setup");
    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    desk.press(setup, run, Press::Plan(Some(form())), "admin")
        .expect("the press is taken");
    until(&desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| first.is_changing()).await;

    let moved = desk
        .begin("other", None, "admin")
        .await
        .expect("another setup");
    assert_ne!(moved.setup, setup);
    assert_eq!(moved.profile, "other");
    assert_eq!(moved.region, "us-east-1");
    assert_eq!(
        desk.press(setup, run, Press::Remove, "admin"),
        Err(DeskError::Stale),
        "the earlier setup takes no more presses"
    );
    until(&desk, "the other account's gateway", |view| {
        view.view.step == Step::Ready
    })
    .await;

    assert!(first.settle(Outcome::Done { boots: true }));
    tokio::time::sleep(Duration::from_millis(40)).await;
    assert!(
        !first.is_protected(),
        "the setup that was left does no more work"
    );

    let back = desk
        .begin("team", None, "admin")
        .await
        .expect("the first again");
    assert_ne!(back.setup, moved.setup);
    until(&desk, "ready after the repair", |view| {
        view.view.step == Step::Ready
    })
    .await;
    assert!(first.is_protected(), "coming back finishes what was left");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_a_setup_needs_a_known_profile_and_a_region() {
    let cloud = MemoryCloud::empty();
    let desk = desk(&[("team", None, &cloud)]);
    assert_eq!(
        desk.begin("nobody", Some("eu-west-1"), "admin").await,
        Err(DeskError::UnknownProfile)
    );
    assert_eq!(
        desk.begin("team", None, "admin").await,
        Err(DeskError::NoRegion)
    );
    assert_eq!(
        desk.begin("team", Some("not a region"), "admin").await,
        Err(DeskError::NoRegion)
    );
    assert_eq!(desk.read(), None);
    let begun = desk
        .begin("team", Some("eu-west-1"), "admin")
        .await
        .expect("a setup");
    assert_eq!(begun.region, "eu-west-1");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_closing_ends_the_setup_and_only_its_own() {
    let cloud = MemoryCloud::empty();
    let desk = desk(&[("team", Some("eu-west-1"), &cloud)]);
    let begun = desk.begin("team", None, "admin").await.expect("a setup");
    desk.close(begun.setup + 1, "admin").expect("closed");
    assert!(
        desk.read().is_some(),
        "another setup's close changes nothing"
    );
    desk.close(begun.setup, "admin").expect("closed");
    assert_eq!(desk.read(), None);
    assert_eq!(
        desk.press(begun.setup, begun.view.run.get(), Press::Again, "admin"),
        Err(DeskError::NoSetup)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_a_setup_that_is_left_stops_asking_at_once() {
    use std::sync::atomic::Ordering;
    let asks = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let desk = Desk::new(
        Arc::new(Asked {
            cloud: MemoryCloud::created("1.1.0", true),
            asks: asks.clone(),
        }),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(MemoryAudit::default()),
        Duration::from_millis(2),
        Lifetime::new(1),
    );
    let begun = desk.begin("team", None, "admin").await.expect("a setup");
    until(&desk, "the gateway being asked", |view| {
        matches!(view.view.step, Step::Verifying(_)) && asks.load(Ordering::SeqCst) > 2
    })
    .await;
    desk.close(begun.setup, "admin").expect("closed");
    tokio::time::sleep(Duration::from_millis(20)).await;
    let after = asks.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(
        asks.load(Ordering::SeqCst),
        after,
        "a call that was under way when the setup was left is dropped"
    );
}

fn told(audit: &MemoryAudit) -> Vec<(String, Write, Stage)> {
    audit
        .kept()
        .into_iter()
        .map(
            |Evidence {
                 by, write, stage, ..
             }| (by, write, stage),
        )
        .collect()
}

async fn shown(desk: &Desk, by: &str) -> DeskView {
    desk.begin("team", None, by).await.expect("a setup");
    let offered = until(desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    desk.press(setup, run, Press::Plan(Some(form())), by)
        .expect("the press is taken");
    until(desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await
}

fn shown_set(view: &DeskView) -> nessa_aws_setup::domain::ChangeSetId {
    match &view.view.step {
        Step::Shown { set, .. } => set.clone(),
        other => panic!("not shown: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_every_change_in_aws_is_kept_with_who_asked_and_how_it_ended() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &cloud)], &audit);
    let view = shown(&desk, "planner").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "approver")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    assert!(cloud.settle(Outcome::Done { boots: true }));
    until(&desk, "ready", |view| view.view.step == Step::Ready).await;

    let planner = || "planner".to_owned();
    let approver = || "approver".to_owned();
    assert_eq!(
        told(&audit),
        vec![
            (planner(), Write::Plan(Offer::Create), Stage::Asked),
            (
                planner(),
                Write::Plan(Offer::Create),
                Stage::Answered(Ok(Answer::Planned(Some(set.clone()))))
            ),
            (approver(), Write::Execute(set.clone()), Stage::Asked),
            (
                approver(),
                Write::Execute(set.clone()),
                Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::Started)))
            ),
            (
                approver(),
                Write::Execute(set.clone()),
                Stage::Settled(Settled::Applied(Some(set.clone())))
            ),
            (approver(), Write::Protect, Stage::Asked),
            (
                approver(),
                Write::Protect,
                Stage::Answered(Ok(Answer::Done))
            ),
        ]
    );
    let kept = audit.kept();
    assert!(kept.iter().all(|evidence| evidence.subject.setup == setup
        && evidence.subject.profile == "team"
        && evidence.subject.region == "eu-west-1"
        && evidence.run == run));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_change_aws_undid_and_its_removal_are_kept() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &cloud)], &audit);
    let view = shown(&desk, "admin").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    assert!(cloud.settle(Outcome::Undone));
    let undone = until(&desk, "undone", |view| {
        matches!(view.view.step, Step::Failed(_))
    })
    .await;
    desk.press(setup, undone.view.run.get(), Press::Again, "admin")
        .expect("again is taken");
    let removable = until(&desk, "removable", |view| view.view.step == Step::Removable).await;
    desk.press(setup, removable.view.run.get(), Press::Remove, "remover")
        .expect("remove is taken");
    until(&desk, "the offer again", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;

    let told = told(&audit);
    assert!(told.contains(&(
        "admin".to_owned(),
        Write::Execute(set.clone()),
        Stage::Settled(Settled::Undone(Some(set)))
    )));
    assert_eq!(
        told[told.len() - 2..],
        [
            ("remover".to_owned(), Write::Remove, Stage::Asked),
            (
                "remover".to_owned(),
                Write::Remove,
                Stage::Answered(Ok(Answer::Done))
            ),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_nothing_is_asked_of_aws_when_the_asking_cannot_be_kept() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &cloud)], &audit);
    let view = shown(&desk, "admin").await;
    let (setup, run) = at(&view);
    audit.refuse(true);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    let troubled = until(&desk, "the trouble", |view| view.view.unrecorded.is_some()).await;
    assert!(troubled.view.unrecorded.is_some());
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert!(cloud.executions().is_empty(), "AWS was not asked");
    assert!(!cloud.is_changing());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_lost_record_of_how_a_change_ended_stays_visible_and_nothing_more_is_asked(
) {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &cloud)], &audit);
    let view = shown(&desk, "admin").await;
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    audit.refuse(true);
    assert!(cloud.settle(Outcome::Done { boots: true }));
    let troubled = until(&desk, "the trouble", |view| view.view.unrecorded.is_some()).await;
    audit.refuse(false);
    assert!(troubled.view.unrecorded.is_some());
    tokio::time::sleep(Duration::from_millis(40)).await;
    let after = desk.read().expect("still open");
    assert!(
        after.view.unrecorded.is_some(),
        "later steps do not hide it"
    );
    assert!(
        !cloud.is_protected(),
        "a change that cannot be kept is not asked for"
    );
    assert_eq!(cloud.executions().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_leaving_a_change_under_way_is_kept_with_who_left() {
    let cloud = MemoryCloud::empty();
    let other = MemoryCloud::created("1.1.0", true);
    let audit = MemoryAudit::default();
    let desk = audited(
        &[
            ("team", Some("eu-west-1"), &cloud),
            ("other", Some("us-east-1"), &other),
        ],
        &audit,
    );
    let view = shown(&desk, "admin").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    desk.begin("other", None, "leaver")
        .await
        .expect("another setup");
    assert_eq!(
        told(&audit).last(),
        Some(&("leaver".to_owned(), Write::Execute(set), Stage::Left))
    );

    let view = desk.read().expect("open");
    audit.refuse(true);
    assert_eq!(
        desk.close(view.setup, "leaver"),
        Ok(()),
        "nothing was under way"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_leaving_that_cannot_be_kept_is_answered_and_the_setup_is_still_closed() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &cloud)], &audit);
    let view = shown(&desk, "admin").await;
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    audit.refuse(true);
    assert!(matches!(
        desk.close(setup, "leaver"),
        Err(DeskError::Unrecorded(_))
    ));
    assert_eq!(desk.read(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_record_names_who_asked_whoever_presses_or_leaves_afterwards() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &cloud)], &audit);
    let view = shown(&desk, "planner").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "approver")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    let following = until(&desk, "following", |view| {
        matches!(view.view.step, Step::Following { .. })
    })
    .await;
    desk.press(setup, following.view.run.get(), Press::Again, "onlooker")
        .expect("again is taken");
    until(&desk, "following again", |view| {
        matches!(view.view.step, Step::Following { .. }) && view.view.run != following.view.run
    })
    .await;
    assert!(cloud.settle(Outcome::Done { boots: true }));
    until(&desk, "ready", |view| view.view.step == Step::Ready).await;

    let told = told(&audit);
    assert!(told.contains(&(
        "approver".to_owned(),
        Write::Execute(set.clone()),
        Stage::Settled(Settled::Applied(Some(set)))
    )));
    assert!(told.contains(&("onlooker".to_owned(), Write::Protect, Stage::Asked)));
    assert!(told
        .iter()
        .all(|(by, write, _)| !matches!(write, Write::Execute(_)) || by == "approver"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_refused_and_a_lost_apply_and_a_discard_are_kept() {
    let audit = MemoryAudit::default();
    let desk = Desk::new(
        Arc::new(TroubledAccount(MemoryCloud::empty(), Apply::Denied)),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(audit.clone()),
        Duration::from_millis(2),
        Lifetime::new(1),
    );
    let view = shown(&desk, "admin").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the refusal", |view| view.view.trouble.is_some()).await;
    let refused = told(&audit);
    assert!(matches!(
        refused.last(),
        Some((by, Write::Execute(asked), Stage::Answered(Err(StackError::Denied(_)))))
            if by == "admin" && *asked == set
    ));

    let other = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &other)], &audit);
    let view = shown(&desk, "admin").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    other.lose_execute_answers(1);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| other.is_changing()).await;
    until(&desk, "following", |view| {
        matches!(view.view.step, Step::Following { .. })
    })
    .await;
    let lost: Vec<Stage> = told(&audit)
        .into_iter()
        .filter(|(_, write, _)| *write == Write::Execute(set.clone()))
        .map(|(_, _, stage)| stage)
        .collect();
    assert_eq!(lost[0], Stage::Asked);
    assert_eq!(
        lost[1],
        Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::Lost)))
    );
    assert_eq!(lost[2], Stage::Asked);
    assert!(matches!(
        lost[3],
        Stage::Answered(Ok(Answer::Executed(
            ExecuteAnswer::Started | ExecuteAnswer::AlreadyRan
        )))
    ));

    let third = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &third)], &audit);
    let view = shown(&desk, "admin").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Back, "backer")
        .expect("back is taken");
    until(&desk, "the offer again", |view| {
        view.view.step == Step::Offering(Offer::Create) && view.view.run.get() != run
    })
    .await;
    for _ in 0..200 {
        if told(&audit).len() >= 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert_eq!(
        told(&audit)[2..],
        [
            (
                "backer".to_owned(),
                Write::Discard(set.clone()),
                Stage::Asked
            ),
            (
                "backer".to_owned(),
                Write::Discard(set),
                Stage::Answered(Ok(Answer::Done))
            ),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_protection_turned_on_when_a_stack_is_found_names_who_opened_the_setup() {
    let cloud = MemoryCloud::created("1.1.0", false);
    let audit = MemoryAudit::default();
    let desk = audited(&[("team", Some("eu-west-1"), &cloud)], &audit);
    desk.begin("team", None, "opener").await.expect("a setup");
    until(&desk, "ready", |view| view.view.step == Step::Ready).await;
    assert!(cloud.is_protected());
    assert_eq!(
        told(&audit),
        vec![
            ("opener".to_owned(), Write::Protect, Stage::Asked),
            (
                "opener".to_owned(),
                Write::Protect,
                Stage::Answered(Ok(Answer::Done))
            ),
        ]
    );
}

#[derive(Clone, Copy)]
enum Apply {
    Hangs,
    Denied,
    Unshown,
}

struct Troubled(MemoryCloud, Apply);

#[async_trait]
impl Stacks for Troubled {
    async fn look(&self, release: &Release) -> Result<Seen, StackError> {
        self.0.look(release).await
    }
    async fn plan(
        &self,
        run: Run,
        offer: Offer,
        form: Option<&Form>,
        release: &Release,
    ) -> Result<Option<ChangeSetId>, StackError> {
        self.0.plan(run, offer, form, release).await
    }
    async fn shown(&self, set: &ChangeSetId) -> Result<Vec<Change>, StackError> {
        match self.1 {
            Apply::Unshown => Err(StackError::Unavailable("it cannot be read".to_owned())),
            Apply::Hangs | Apply::Denied => self.0.shown(set).await,
        }
    }
    async fn discard(&self, set: &ChangeSetId) -> Result<(), StackError> {
        self.0.discard(set).await
    }
    async fn execute(&self, _set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        match self.1 {
            Apply::Hangs => std::future::pending().await,
            Apply::Denied => Err(StackError::Denied("not allowed".to_owned())),
            Apply::Unshown => self.0.execute(_set).await,
        }
    }
    async fn settled(&self) -> Result<Option<Settled>, StackError> {
        self.0.settled().await
    }
    async fn asked(&self) -> Result<Vec<Change>, StackError> {
        Ok(Vec::new())
    }
    async fn progress(&self) -> Result<Progress, StackError> {
        Ok(Progress::default())
    }

    async fn protect(&self) -> Result<(), StackError> {
        self.0.protect().await
    }
    async fn remove(&self) -> Result<(), StackError> {
        self.0.remove().await
    }
}

struct TroubledAccount(MemoryCloud, Apply);

#[async_trait]
impl Accounts for TroubledAccount {
    async fn profiles(&self) -> Vec<Profile> {
        vec![Profile {
            name: "team".to_owned(),
            region: Some("eu-west-1".to_owned()),
            kind: ProfileKind::Keys,
            signed_in: None,
        }]
    }

    async fn open(&self, _profile: &Profile, _region: &str) -> Result<Opened, StackError> {
        Ok(Opened {
            stacks: Arc::new(Troubled(self.0.clone(), self.1)),
            releases: Arc::new(self.0.clone()),
            origin: Arc::new(Named),
        })
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_leaving_while_aws_is_being_asked_is_kept_once_and_never_relabelled() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = Desk::new(
        Arc::new(TroubledAccount(cloud.clone(), Apply::Hangs)),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(audit.clone()),
        Duration::from_millis(2),
        Lifetime::new(1),
    );
    let view = shown(&desk, "admin").await;
    let set = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    for _ in 0..500 {
        if told(&audit).last()
            == Some(&(
                "admin".to_owned(),
                Write::Execute(set.clone()),
                Stage::Asked,
            ))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert_eq!(desk.close(setup, "leaver"), Ok(()));
    assert_eq!(desk.close(setup, "leaver"), Ok(()));
    tokio::time::sleep(Duration::from_millis(30)).await;
    let told = told(&audit);
    assert_eq!(
        told[told.len() - 2..],
        [
            (
                "admin".to_owned(),
                Write::Execute(set.clone()),
                Stage::Asked
            ),
            ("leaver".to_owned(), Write::Execute(set), Stage::Left),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_setup_is_not_opened_when_leaving_the_earlier_one_cannot_be_kept() {
    let cloud = MemoryCloud::empty();
    let other = MemoryCloud::created("1.1.0", false);
    let audit = MemoryAudit::default();
    let desk = audited(
        &[
            ("team", Some("eu-west-1"), &cloud),
            ("other", Some("us-east-1"), &other),
        ],
        &audit,
    );
    let view = shown(&desk, "admin").await;
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "admin")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    audit.refuse(true);
    assert!(matches!(
        desk.begin("other", None, "leaver").await,
        Err(DeskError::Unrecorded(_))
    ));
    assert_eq!(
        desk.read(),
        None,
        "the earlier setup is left and no other is open"
    );
    audit.refuse(false);
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert!(!other.is_protected(), "the other account was not touched");
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum FirstWaits {
    Plan,
    Follow,
    Apply,
}

struct Waits {
    cloud: MemoryCloud,
    waited: std::sync::atomic::AtomicBool,
    go: Arc<tokio::sync::Notify>,
    at: FirstWaits,
}

impl Waits {
    async fn waits(&self, at: FirstWaits) -> bool {
        if self.at != at || self.waited.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        self.go.notified().await;
        true
    }
}

#[async_trait]
impl Stacks for Waits {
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
        self.waits(FirstWaits::Plan).await;
        self.cloud.plan(run, offer, form, release).await
    }
    async fn shown(&self, set: &ChangeSetId) -> Result<Vec<Change>, StackError> {
        self.cloud.shown(set).await
    }
    async fn discard(&self, set: &ChangeSetId) -> Result<(), StackError> {
        self.cloud.discard(set).await
    }
    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        if self.waits(FirstWaits::Apply).await {
            return Err(StackError::Unavailable("no answer came".to_owned()));
        }
        self.cloud.execute(set).await
    }
    async fn settled(&self) -> Result<Option<Settled>, StackError> {
        if self.waits(FirstWaits::Follow).await {
            return Ok(Some(Settled::Undone(None)));
        }
        self.cloud.settled().await
    }
    async fn asked(&self) -> Result<Vec<Change>, StackError> {
        Ok(Vec::new())
    }
    async fn progress(&self) -> Result<Progress, StackError> {
        Ok(Progress::default())
    }

    async fn protect(&self) -> Result<(), StackError> {
        self.cloud.protect().await
    }
    async fn remove(&self) -> Result<(), StackError> {
        self.cloud.remove().await
    }
}

struct WaitingAccount(MemoryCloud, Arc<tokio::sync::Notify>, FirstWaits);

#[async_trait]
impl Accounts for WaitingAccount {
    async fn profiles(&self) -> Vec<Profile> {
        vec![Profile {
            name: "team".to_owned(),
            region: Some("eu-west-1".to_owned()),
            kind: ProfileKind::Keys,
            signed_in: None,
        }]
    }

    async fn open(&self, _profile: &Profile, _region: &str) -> Result<Opened, StackError> {
        Ok(Opened {
            stacks: Arc::new(Waits {
                cloud: self.0.clone(),
                waited: std::sync::atomic::AtomicBool::new(false),
                go: self.1.clone(),
                at: self.2,
            }),
            releases: Arc::new(self.0.clone()),
            origin: Arc::new(Named),
        })
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_an_answer_that_comes_after_a_later_call_is_kept_under_its_own_asking() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let go = Arc::new(tokio::sync::Notify::new());
    let desk = Desk::new(
        Arc::new(WaitingAccount(cloud.clone(), go.clone(), FirstWaits::Plan)),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(audit.clone()),
        Duration::from_millis(2),
        Lifetime::new(1),
    );
    desk.begin("team", None, "first").await.expect("a setup");
    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, early) = at(&offered);
    desk.press(setup, early, Press::Plan(Some(form())), "first")
        .expect("the press is taken");
    for _ in 0..500 {
        if !audit.kept().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    desk.press(setup, early, Press::Again, "second")
        .expect("starting over is taken");
    let offered = until(&desk, "the offer again", |view| {
        view.view.run.get() > early && view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (_, late) = at(&offered);
    desk.press(setup, late, Press::Plan(Some(form())), "second")
        .expect("the press is taken");
    let view = until(&desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    let later_set = shown_set(&view);
    go.notify_one();
    for _ in 0..500 {
        if audit.kept().len() == 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let kept: Vec<(u64, String, Stage)> = audit
        .kept()
        .into_iter()
        .map(|evidence| {
            assert_eq!(evidence.write, Write::Plan(Offer::Create));
            (evidence.run, evidence.by, evidence.stage)
        })
        .collect();
    assert_eq!(kept.len(), 4, "the earlier plan never answered: {kept:?}");
    let Stage::Answered(Ok(Answer::Planned(Some(earlier_set)))) = kept[3].2.clone() else {
        panic!("the earlier plan has no answer: {kept:?}");
    };
    assert_ne!(earlier_set, later_set);
    assert_eq!(
        kept,
        vec![
            (early, "first".to_owned(), Stage::Asked),
            (late, "second".to_owned(), Stage::Asked),
            (
                late,
                "second".to_owned(),
                Stage::Answered(Ok(Answer::Planned(Some(later_set.clone()))))
            ),
            (
                early,
                "first".to_owned(),
                Stage::Answered(Ok(Answer::Planned(Some(earlier_set))))
            ),
        ]
    );
    assert_eq!(
        shown_set(&desk.read().expect("still open")),
        later_set,
        "the late answer does not replace what is shown"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_change_set_that_cannot_be_shown_is_deleted_under_its_own_record() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let desk = Desk::new(
        Arc::new(TroubledAccount(cloud.clone(), Apply::Unshown)),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(audit.clone()),
        Duration::from_millis(2),
        Lifetime::new(1),
    );
    desk.begin("team", None, "admin").await.expect("a setup");
    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    desk.press(setup, run, Press::Plan(Some(form())), "admin")
        .expect("the press is taken");
    let view = until(&desk, "the trouble", |view| view.view.trouble.is_some()).await;
    assert_eq!(view.view.step, Step::Planning(Offer::Create));
    for _ in 0..500 {
        if audit.kept().len() == 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let told = told(&audit);
    let Some((_, _, Stage::Answered(Ok(Answer::Planned(Some(set)))))) = told.get(1).cloned() else {
        panic!("the change set that was made is not named: {told:?}");
    };
    assert_eq!(
        told,
        vec![
            ("admin".to_owned(), Write::Plan(Offer::Create), Stage::Asked),
            (
                "admin".to_owned(),
                Write::Plan(Offer::Create),
                Stage::Answered(Ok(Answer::Planned(Some(set.clone()))))
            ),
            (
                "admin".to_owned(),
                Write::Discard(set.clone()),
                Stage::Asked
            ),
            (
                "admin".to_owned(),
                Write::Discard(set),
                Stage::Answered(Ok(Answer::Done))
            ),
        ]
    );
    assert_eq!(cloud.change_sets(), 0);
    assert_eq!(
        desk.read().expect("still open").view.trouble,
        Some(StackError::Unavailable("it cannot be read".to_owned())),
        "the trouble shown is why the changes could not be read"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_late_word_on_an_earlier_change_does_not_end_the_record_of_a_later_one() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let go = Arc::new(tokio::sync::Notify::new());
    let desk = Desk::new(
        Arc::new(WaitingAccount(
            cloud.clone(),
            go.clone(),
            FirstWaits::Follow,
        )),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(audit.clone()),
        Duration::from_millis(2),
        Lifetime::new(1),
    );
    let view = shown(&desk, "first").await;
    let earlier = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "first")
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| cloud.is_changing()).await;
    let following = until(&desk, "following", |view| {
        matches!(view.view.step, Step::Following { .. })
    })
    .await;
    assert!(cloud.settle(Outcome::Undone));
    desk.press(setup, at(&following).1, Press::Again, "second")
        .expect("starting over is taken");
    let removable = until(&desk, "removable", |view| view.view.step == Step::Removable).await;
    desk.press(setup, at(&removable).1, Press::Remove, "second")
        .expect("the removal is taken");
    let offered = until(&desk, "the offer again", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    desk.press(setup, at(&offered).1, Press::Plan(Some(form())), "second")
        .expect("the press is taken");
    let view = until(&desk, "the later change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    let later = shown_set(&view);
    desk.press(setup, at(&view).1, Press::Approve, "second")
        .expect("the approval is taken");
    until(&desk, "the later change under way", |view| {
        cloud.is_changing() && matches!(view.view.step, Step::Following { .. })
    })
    .await;

    go.notify_one();
    tokio::time::sleep(Duration::from_millis(40)).await;
    let of = |set: &ChangeSetId| -> Vec<(String, Stage)> {
        audit
            .kept()
            .into_iter()
            .filter(|evidence| evidence.write == Write::Execute(set.clone()))
            .map(|evidence| (evidence.by, evidence.stage))
            .collect()
    };
    let started = Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::Started)));
    assert_eq!(
        of(&later),
        vec![
            ("second".to_owned(), Stage::Asked),
            ("second".to_owned(), started.clone()),
        ],
        "the late word on the earlier change ended nothing"
    );

    assert!(cloud.settle(Outcome::Done { boots: true }));
    until(&desk, "ready", |view| view.view.step == Step::Ready).await;
    assert_eq!(
        of(&later),
        vec![
            ("second".to_owned(), Stage::Asked),
            ("second".to_owned(), started.clone()),
            (
                "second".to_owned(),
                Stage::Settled(Settled::Applied(Some(later.clone())))
            ),
        ]
    );
    assert_eq!(
        of(&earlier),
        vec![
            ("first".to_owned(), Stage::Asked),
            ("first".to_owned(), started),
            ("first".to_owned(), Stage::Unfollowed),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_017_a_late_answer_to_an_earlier_apply_is_not_followed_with_a_later_one() {
    let cloud = MemoryCloud::empty();
    let audit = MemoryAudit::default();
    let go = Arc::new(tokio::sync::Notify::new());
    let desk = Desk::new(
        Arc::new(WaitingAccount(cloud.clone(), go.clone(), FirstWaits::Apply)),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(audit.clone()),
        Duration::from_millis(2),
        Lifetime::new(1),
    );
    let view = shown(&desk, "first").await;
    let earlier = shown_set(&view);
    let (setup, run) = at(&view);
    desk.press(setup, run, Press::Approve, "first")
        .expect("the approval is taken");
    let of = |set: &ChangeSetId| -> Vec<(String, Stage)> {
        audit
            .kept()
            .into_iter()
            .filter(|evidence| evidence.write == Write::Execute(set.clone()))
            .map(|evidence| (evidence.by, evidence.stage))
            .collect()
    };
    for _ in 0..500 {
        if !of(&earlier).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let applying = desk.read().expect("open");
    desk.press(setup, at(&applying).1, Press::Again, "second")
        .expect("starting over is taken");
    let offered = until(&desk, "the offer again", |view| {
        view.view.run.get() > run && view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    desk.press(setup, at(&offered).1, Press::Plan(Some(form())), "second")
        .expect("the press is taken");
    let view = until(&desk, "the later change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    let later = shown_set(&view);
    assert_ne!(earlier, later);
    desk.press(setup, at(&view).1, Press::Approve, "second")
        .expect("the approval is taken");
    until(&desk, "the later change under way", |view| {
        cloud.is_changing() && matches!(view.view.step, Step::Following { .. })
    })
    .await;

    go.notify_one();
    for _ in 0..500 {
        if of(&earlier).len() == 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert!(cloud.settle(Outcome::Done { boots: true }));
    until(&desk, "ready", |view| view.view.step == Step::Ready).await;
    assert_eq!(
        of(&earlier),
        vec![
            ("first".to_owned(), Stage::Asked),
            (
                "first".to_owned(),
                Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::Lost)))
            ),
            ("first".to_owned(), Stage::Unfollowed),
        ],
        "the earlier apply is not said to have ended as the later one did"
    );
    assert_eq!(
        of(&later),
        vec![
            ("second".to_owned(), Stage::Asked),
            (
                "second".to_owned(),
                Stage::Answered(Ok(Answer::Executed(ExecuteAnswer::Started)))
            ),
            (
                "second".to_owned(),
                Stage::Settled(Settled::Applied(Some(later.clone())))
            ),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_a_press_kept_from_before_a_restart_is_refused_by_the_gateway_that_came_after(
) {
    let cloud = MemoryCloud::empty();
    let started = |life: u32| {
        Desk::new(
            Arc::new(Clouds(
                [("team", (Some("eu-west-1"), cloud.clone()))]
                    .into_iter()
                    .collect(),
            )),
            Arc::new(Shipped),
            Arc::new(Template::shipped().unwrap()),
            Arc::new(MemoryAudit::default()),
            Duration::from_millis(2),
            Lifetime::new(life),
        )
    };
    let before = started(7);
    let kept = shown(&before, "admin").await;
    drop(before);

    let after = started(8);
    after.begin("team", None, "other").await.expect("a setup");
    let offered = until(&after, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    after
        .press(setup, run, Press::Plan(Some(form())), "other")
        .expect("the press is taken");
    let now = until(&after, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    assert_eq!(kept.view.run, now.view.run, "both are at the same attempt");
    assert_ne!(kept.setup, now.setup);
    assert_eq!(
        after.press(kept.setup, kept.view.run.get(), Press::Approve, "admin"),
        Err(DeskError::Stale)
    );
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(cloud.executions().is_empty());
    assert_eq!(after.read().expect("open").view.step, now.view.step);
}

type Gate = (Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>);

struct Unnamed(MemoryCloud, Option<Gate>);

struct Slow(Option<Gate>);

#[async_trait]
impl GatewayOrigin for Slow {
    async fn served(&self) -> Result<Option<Served>, StackError> {
        match &self.0 {
            Some((asked, go)) => {
                asked.notify_one();
                go.notified().await;
                Ok(Some(team()))
            }
            None => Ok(None),
        }
    }
}

#[async_trait]
impl Accounts for Unnamed {
    async fn profiles(&self) -> Vec<Profile> {
        vec![Profile {
            name: "team".to_owned(),
            region: Some("eu-west-1".to_owned()),
            kind: ProfileKind::Keys,
            signed_in: None,
        }]
    }

    async fn open(&self, _profile: &Profile, _region: &str) -> Result<Opened, StackError> {
        Ok(Opened {
            stacks: Arc::new(self.0.clone()),
            releases: Arc::new(self.0.clone()),
            origin: Arc::new(Slow(self.1.clone())),
        })
    }
}

fn naming(go: Option<Gate>) -> Desk {
    Desk::new(
        Arc::new(Unnamed(MemoryCloud::created("1.1.0", true), go)),
        Arc::new(Shipped),
        Arc::new(Template::shipped().unwrap()),
        Arc::new(MemoryAudit::default()),
        Duration::from_millis(2),
        Lifetime::new(1),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_018_the_address_is_answered_only_for_the_open_setup() {
    let cloud = MemoryCloud::created("1.1.0", true);
    let desk = desk(&[("team", Some("eu-west-1"), &cloud)]);
    assert_eq!(desk.served(1).await, Err(DeskError::NoSetup));
    let first = desk.begin("team", None, "admin").await.expect("a setup");
    assert_eq!(desk.served(first.setup).await, Ok(Some(team())));
    let second = desk.begin("team", None, "admin").await.expect("a setup");
    assert_eq!(desk.served(first.setup).await, Err(DeskError::Stale));
    desk.close(second.setup, "admin").expect("closed");
    assert_eq!(desk.served(second.setup).await, Err(DeskError::NoSetup));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_018_a_stack_that_names_no_address_is_answered_as_none() {
    let desk = naming(None);
    let begun = desk.begin("team", None, "admin").await.expect("a setup");
    assert_eq!(desk.served(begun.setup).await, Ok(None));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_018_an_address_read_while_the_setup_is_left_is_not_answered() {
    let reached = Arc::new(tokio::sync::Notify::new());
    let go = Arc::new(tokio::sync::Notify::new());
    let desk = Arc::new(naming(Some((reached.clone(), go.clone()))));
    let begun = desk.begin("team", None, "admin").await.expect("a setup");
    let asked = {
        let desk = desk.clone();
        tokio::spawn(async move { desk.served(begun.setup).await })
    };
    reached.notified().await;
    desk.close(begun.setup, "admin").expect("closed");
    go.notify_one();
    assert_eq!(asked.await.expect("asked"), Err(DeskError::NoSetup));
}
