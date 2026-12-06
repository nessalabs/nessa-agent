use async_trait::async_trait;
use nessa_aws_setup::application::{
    Accounts, Desk, DeskError, DeskView, Form, Opened, Press, Release, ReleaseSource, Releases,
    StackError,
};
use nessa_aws_setup::domain::{Offer, Profile, ProfileKind, Step};
use nessa_aws_setup::infrastructure::{MemoryCloud, Outcome};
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
    Desk::new(
        Arc::new(Clouds(
            clouds
                .iter()
                .map(|(name, region, cloud)| (*name, (*region, (*cloud).clone())))
                .collect(),
        )),
        Arc::new(Shipped),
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
    let begun = desk.begin("team", None).await.expect("a setup");
    assert_eq!(begun.view.step, Step::Looking);
    assert_eq!(begun.region, "eu-west-1");
    assert_eq!(begun.release, "1.1.0");

    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    let pressed = desk
        .press(setup, run, Press::Plan(Some(form())))
        .expect("the press is taken");
    assert_eq!(pressed.view.step, Step::Planning(Offer::Create));

    let shown = until(&desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    assert!(!shown.view.changes.is_empty());
    let approved = desk
        .press(setup, run, Press::Approve)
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
        desk.press(1, 0, Press::Approve),
        Err(DeskError::NoSetup),
        "nothing is open yet"
    );
    desk.begin("team", None).await.expect("a setup");
    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    desk.press(setup, run, Press::Plan(Some(form())))
        .expect("the press is taken");
    until(&desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    desk.press(setup, run, Press::Back).expect("back is taken");
    let again = until(&desk, "the offer again", |view| {
        view.view.step == Step::Offering(Offer::Create) && view.view.run.get() != run
    })
    .await;

    assert_eq!(
        desk.press(setup, run, Press::Approve),
        Err(DeskError::Stale),
        "the run the window saw is over"
    );
    assert_eq!(
        desk.press(setup + 1, again.view.run.get(), Press::Approve),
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
    desk.begin("team", None).await.expect("a setup");
    let offered = until(&desk, "the offer", |view| {
        view.view.step == Step::Offering(Offer::Create)
    })
    .await;
    let (setup, run) = at(&offered);
    desk.press(setup, run, Press::Plan(Some(form())))
        .expect("the press is taken");
    until(&desk, "the change set", |view| {
        matches!(view.view.step, Step::Shown { .. })
    })
    .await;
    desk.press(setup, run, Press::Approve)
        .expect("the approval is taken");
    until(&desk, "the stack changing", |_| first.is_changing()).await;

    let moved = desk.begin("other", None).await.expect("another setup");
    assert_ne!(moved.setup, setup);
    assert_eq!(moved.profile, "other");
    assert_eq!(moved.region, "us-east-1");
    assert_eq!(
        desk.press(setup, run, Press::Remove),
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

    let back = desk.begin("team", None).await.expect("the first again");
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
        desk.begin("nobody", Some("eu-west-1")).await,
        Err(DeskError::UnknownProfile)
    );
    assert_eq!(desk.begin("team", None).await, Err(DeskError::NoRegion));
    assert_eq!(
        desk.begin("team", Some("not a region")).await,
        Err(DeskError::NoRegion)
    );
    assert_eq!(desk.read(), None);
    let begun = desk
        .begin("team", Some("eu-west-1"))
        .await
        .expect("a setup");
    assert_eq!(begun.region, "eu-west-1");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsdep_016_closing_ends_the_setup_and_only_its_own() {
    let cloud = MemoryCloud::empty();
    let desk = desk(&[("team", Some("eu-west-1"), &cloud)]);
    let begun = desk.begin("team", None).await.expect("a setup");
    desk.close(begun.setup + 1);
    assert!(
        desk.read().is_some(),
        "another setup's close changes nothing"
    );
    desk.close(begun.setup);
    assert_eq!(desk.read(), None);
    assert_eq!(
        desk.press(begun.setup, begun.view.run.get(), Press::Again),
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
        Duration::from_millis(2),
    );
    let begun = desk.begin("team", None).await.expect("a setup");
    until(&desk, "the gateway being asked", |view| {
        view.view.step == Step::Verifying && asks.load(Ordering::SeqCst) > 2
    })
    .await;
    desk.close(begun.setup);
    tokio::time::sleep(Duration::from_millis(20)).await;
    let after = asks.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(
        asks.load(Ordering::SeqCst),
        after,
        "a call that was under way when the setup was left is dropped"
    );
}
