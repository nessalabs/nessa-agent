use async_trait::async_trait;
use nessa_aws_setup::application::{
    Accounts, Answer, Desk, DeskError, DeskView, Evidence, Form, Opened, Press, Release,
    ReleaseSource, Releases, StackError, Stage, Write,
};
use nessa_aws_setup::domain::{ExecuteAnswer, Offer, Profile, ProfileKind, Settled, Step};
use nessa_aws_setup::infrastructure::{MemoryAudit, MemoryCloud, Outcome};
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
            })
            .collect()
    }

    async fn open(&self, profile: &Profile, _region: &str) -> Result<Opened, StackError> {
        let (_, cloud) = &self.0[profile.name.as_str()];
        Ok(Opened {
            stacks: Arc::new(cloud.clone()),
            releases: Arc::new(cloud.clone()),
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
        }]
    }

    async fn open(&self, _profile: &Profile, _region: &str) -> Result<Opened, StackError> {
        Ok(Opened {
            stacks: Arc::new(self.cloud.clone()),
            releases: Arc::new(NeverServing(self.asks.clone())),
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

struct Shipped;

#[async_trait]
impl ReleaseSource for Shipped {
    async fn current(&self) -> Result<Release, StackError> {
        Ok(Release {
            version: "1.1.0".to_owned(),
            bundle_url: "https://example.invalid/bundle.tar.zst".to_owned(),
            bundle_sha256: "1".repeat(64),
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
        Arc::new(audit.clone()),
        Duration::from_millis(2),
    )
}

fn form() -> Form {
    Form {
        gateway_address: "team.example.com".to_owned(),
        hosted_zone_id: None,
        admin_email: "admin@example.com".to_owned(),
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
        Arc::new(MemoryAudit::default()),
        Duration::from_millis(2),
    );
    let begun = desk.begin("team", None, "admin").await.expect("a setup");
    until(&desk, "the gateway being asked", |view| {
        view.view.step == Step::Verifying && asks.load(Ordering::SeqCst) > 2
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
    let troubled = until(&desk, "the trouble", |view| view.view.trouble.is_some()).await;
    assert!(matches!(
        troubled.view.trouble,
        Some(StackError::Unrecorded(_))
    ));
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
    let troubled = until(&desk, "the trouble", |view| view.view.trouble.is_some()).await;
    assert!(matches!(
        troubled.view.trouble,
        Some(StackError::Unrecorded(_))
    ));
    tokio::time::sleep(Duration::from_millis(40)).await;
    let after = desk.read().expect("still open");
    assert!(
        matches!(after.view.trouble, Some(StackError::Unrecorded(_))),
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
        Err(DeskError::Trouble(StackError::Unrecorded(_)))
    ));
    assert_eq!(desk.read(), None);
}
