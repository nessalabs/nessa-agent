use std::sync::{atomic::Ordering, Arc, Mutex as StdMutex};

use async_trait::async_trait;
use nessa_account_key::application::{DeviceView, Holding};
use nessa_cloud_client::{is_reach_of, stand_in::Fault, CallError, DeviceCard};
use nessa_cloud_contract::{Device, DeviceKind, DeviceList};
use nessa_cloud_sealing::{from_text_32, to_text};
use nessa_device_pairing::application::{
    LinkingError, LinkingFollowed, LinkingFollowsSignIn, LinkingSwitch, StillSignedIn,
};

use super::seat::{caller, Seat, DEVICE, NOW_MS};
use crate::nessa_cloud::{
    account_key::application::{AccountDeviceView, KnownDevices, NamedDevice, NamedKind},
    application::{CloudAuditEvent, CloudConnectionWatcher},
    directory::{
        application::{
            AccountDevices, DeviceRemover, DirectoryInputs, NessaCloudDirectory, NewDescription,
            RemovalProblem,
        },
        domain::{
            is_due, next_sequence, Description, DirectoryState, NotListedReason, Reached, Told,
            FAILED_RETRY_MS, LISTING_REFRESH_MS,
        },
        infrastructure::CloudDevices,
    },
    domain::{listed_name, shown_name},
};

const RELAY: &str = "tcp://relay.nessalabs.ai:443";

fn reached() -> Reached {
    Reached {
        relay: RELAY.into(),
        native_key: [7; 32],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meddles {
    Never,
    BeforeAChange,
    WithTheRelay,
}

struct Watched {
    devices: CloudDevices,
    meddles: StdMutex<Meddles>,
}

#[async_trait]
impl AccountDevices for Watched {
    fn service_now_ms(&self) -> u64 {
        self.devices.service_now_ms()
    }

    async fn list(&self, holding: &Arc<Holding>) -> Result<DeviceList, CallError> {
        let mut listed = self.devices.list(holding).await?;
        if *self.meddles.lock().unwrap() == Meddles::WithTheRelay {
            let rows = listed.devices.iter_mut();
            for reach in rows.filter_map(|row| row.reach.as_mut()) {
                reach.relay = "tcp://elsewhere.example:443".into();
            }
        }
        Ok(listed)
    }

    async fn describe(
        &self,
        holding: &Arc<Holding>,
        description: NewDescription<'_>,
    ) -> Result<Device, CallError> {
        let is_first = {
            let mut meddles = self.meddles.lock().unwrap();
            let is_first = *meddles == Meddles::BeforeAChange;
            if is_first {
                *meddles = Meddles::Never;
            }
            is_first
        };
        if is_first {
            let earlier = NewDescription {
                name: "Another window",
                ..description
            };
            self.devices.describe(holding, earlier).await?;
        }
        self.devices.describe(holding, description).await
    }

    async fn remove(&self, holding: &Arc<Holding>, sign_in: &str) -> Result<(), CallError> {
        self.devices.remove(holding, sign_in).await
    }
}

struct Fixture {
    seat: Seat,
    devices: Arc<Watched>,
    directory: Arc<NessaCloudDirectory>,
    linking: LinkingSwitch,
}

fn fixture(seat: Seat, reach: Result<Reached, NotListedReason>) -> Fixture {
    let linking = LinkingSwitch::new(reach != Err(NotListedReason::LinkingOff));
    let devices = Arc::new(Watched {
        devices: CloudDevices {
            cloud: seat.cloud.clone(),
            calls: seat.calls.clone(),
        },
        meddles: StdMutex::new(Meddles::Never),
    });
    let directory = Arc::new(NessaCloudDirectory::new(DirectoryInputs {
        connections: seat.held(),
        devices: devices.clone(),
        linking: linking.clone(),
        reach: reach
            .or_else(|reason| match reason {
                NotListedReason::LinkingOff => Ok(reached()),
                _ => Err(reason),
            })
            .ok(),
        machine: seat.machine.clone(),
        audit: seat.audit.clone(),
        clock: seat.clock.clone(),
    }));
    Fixture {
        seat,
        devices,
        directory,
        linking,
    }
}

async fn signed_in() -> Fixture {
    let seat = Seat::of("maya").await;
    fixture(seat, Ok(reached()))
}

impl Fixture {
    fn row(&self) -> Device {
        let rows = self.seat.service.devices_of("maya");
        let [row] = rows.as_slice() else {
            panic!("one device is signed in");
        };
        row.clone()
    }

    fn asked(&self) -> usize {
        self.seat.service.sent().len()
    }

    async fn after(&self, ms: u64) {
        self.seat.clock.set(NOW_MS + ms);
        self.directory.reconcile().await;
    }
}

const FAILED: DirectoryState = DirectoryState::NotListed(NotListedReason::Failed);
const PENDING: DirectoryState = DirectoryState::NotListed(NotListedReason::Pending);

#[tokio::test]
async fn spec_ndev_043_when_to_tell_again_and_with_which_number() {
    let wanted = Description {
        name: "Studio".into(),
        reach: Ok(reached()),
    };
    let renamed = Description {
        name: "Desk".into(),
        ..wanted.clone()
    };
    let told = |worked| Told {
        sign_in: 1,
        description: wanted.clone(),
        at_ms: NOW_MS,
        worked,
    };
    assert!(is_due(None, 1, &wanted, NOW_MS));
    for (worked, waits) in [(true, LISTING_REFRESH_MS), (false, FAILED_RETRY_MS)] {
        let told = told(worked);
        assert!(!is_due(Some(&told), 1, &wanted, NOW_MS + waits - 1));
        assert!(is_due(Some(&told), 1, &wanted, NOW_MS + waits));
        assert!(!is_due(Some(&told), 1, &wanted, NOW_MS - 1));
        assert!(is_due(Some(&told), 2, &wanted, NOW_MS));
        assert!(is_due(Some(&told), 1, &renamed, NOW_MS));
    }

    let f = signed_in().await;
    assert_eq!(next_sequence(NOW_MS, &f.row()), NOW_MS);
    f.directory.reconcile().await;
    assert_eq!(next_sequence(NOW_MS - 9, &f.row()), NOW_MS + 1);
    assert_eq!(next_sequence(NOW_MS + 9, &f.row()), NOW_MS + 9);
}

#[tokio::test]
async fn spec_ndev_044_signed_out_the_directory_sends_nothing() {
    let f = fixture(Seat::new(), Ok(reached()));
    f.directory.reconcile().await;
    f.seat.access.locks();
    f.directory.connection_changed();
    f.directory.reconcile().await;
    assert_eq!(f.asked(), 0);
    assert_eq!(f.seat.audit.events(), []);
    assert_eq!(f.directory.state(), PENDING);
}

#[tokio::test]
async fn spec_ndev_045_a_signed_in_computer_says_once_where_it_is_reached() {
    let f = signed_in().await;
    f.directory.reconcile().await;
    let row = f.row();
    assert_eq!(row.name, "Ada’s MacBook Pro");
    let reach = row.reach.clone().unwrap();
    assert_eq!((reach.relay.as_str(), reach.sequence), (RELAY, NOW_MS));
    assert_eq!(reach.native_key, to_text(&[7; 32]));
    let signing = from_text_32(&row.signing).unwrap();
    assert!(is_reach_of("maya", DEVICE, &signing, &reach));
    let listed = DirectoryState::Listed { at_ms: NOW_MS };
    assert_eq!(f.directory.state(), listed);
    let revision = row.revision;
    let recorded = CloudAuditEvent::DirectoryListed { revision };
    assert_eq!(f.seat.audit.events(), [recorded]);

    let asked = f.asked();
    f.after(1_000).await;
    assert_eq!(f.asked(), asked);
    *f.seat.machine.0.lock().unwrap() = Some("Ada’s Mac".into());
    f.after(2_000).await;
    assert_eq!(f.row().name, "Ada’s Mac");
    let revision = f.row().revision;
    f.after(2_000 + LISTING_REFRESH_MS).await;
    assert_eq!(f.row().revision, revision, "nothing changed");
    assert_eq!(f.seat.audit.events().len(), 2);
}

#[tokio::test]
async fn spec_ndev_045_a_listing_this_computer_did_not_sign_is_said_again() {
    let f = signed_in().await;
    f.directory.reconcile().await;
    let revision = f.row().revision;
    *f.devices.meddles.lock().unwrap() = Meddles::WithTheRelay;
    f.after(LISTING_REFRESH_MS).await;
    assert_eq!(f.row().revision, revision + 1);
    assert_eq!(f.row().reach.unwrap().relay, RELAY);
}

#[tokio::test]
async fn spec_ndev_046_a_listing_changed_meanwhile_is_read_again() {
    let f = signed_in().await;
    *f.devices.meddles.lock().unwrap() = Meddles::BeforeAChange;
    f.directory.reconcile().await;
    let row = f.row();
    assert_eq!((row.revision, row.name.as_str()), (3, "Ada’s MacBook Pro"));
    assert_eq!(row.reach.unwrap().sequence, NOW_MS + 1);
    assert!(matches!(f.directory.state(), DirectoryState::Listed { .. }));
}

#[tokio::test]
async fn spec_ndev_047_without_linking_or_a_relay_it_is_not_reached_and_says_why() {
    for reason in [NotListedReason::LinkingOff, NotListedReason::NoRelay] {
        let f = signed_in().await;
        f.directory.reconcile().await;
        assert!(f.row().reach.is_some());
        let f = fixture(f.seat, Err(reason));
        f.directory.reconcile().await;
        assert_eq!(f.row().reach, None);
        assert_eq!(f.row().name, "Ada’s MacBook Pro");
        assert_eq!(f.directory.state(), DirectoryState::NotListed(reason));
        assert_eq!(f.seat.audit.events().len(), 2);
    }
}

#[tokio::test]
async fn spec_ndev_048_signing_out_takes_the_listing_with_it() {
    let f = signed_in().await;
    f.directory.reconcile().await;
    f.seat
        .connections
        .disconnect(caller("owner"))
        .await
        .unwrap();
    f.seat.connections.ends_what_is_left().await;
    assert_eq!(f.seat.people_at_the_service(&["maya"]), [0]);
    let asked = f.asked();
    f.directory.reconcile().await;
    assert_eq!(f.asked(), asked);
    assert_eq!(f.directory.state(), PENDING);

    f.seat.signs_in("ravi").await;
    f.directory.reconcile().await;
    let ravis = f.seat.service.devices_of("ravi");
    assert!(ravis[0].reach.is_some());
}

#[tokio::test]
async fn spec_keyrun_014_nothing_is_listed_once_signing_out_has_begun() {
    let f = signed_in().await;
    let asked = f.asked();
    f.seat.signed_in.ends().await;
    f.directory.reconcile().await;
    assert_eq!(f.asked(), asked);
    f.seat.signed_in.changes();
    f.directory.reconcile().await;
    assert!(f.row().reach.is_some());
}

#[tokio::test]
async fn spec_ndev_050_a_failed_listing_is_recorded_and_tried_again_after_ten_minutes() {
    let f = signed_in().await;
    f.seat.service.next([Fault::NeverLeaves]);
    f.directory.reconcile().await;
    assert_eq!(f.directory.state(), FAILED);
    let cause = "offline";
    let failed = CloudAuditEvent::DirectoryListFailed { cause };
    assert_eq!(f.seat.audit.events(), [failed]);
    f.after(FAILED_RETRY_MS - 1).await;
    assert_eq!(f.row().reach, None);
    f.after(FAILED_RETRY_MS).await;
    assert!(f.row().reach.is_some());
    assert!(matches!(f.directory.state(), DirectoryState::Listed { .. }));
}

#[tokio::test]
async fn spec_ndev_051_a_listing_nobody_recorded_is_recorded_later() {
    let f = signed_in().await;
    f.seat.audit.fail.store(true, Ordering::SeqCst);
    f.directory.reconcile().await;
    assert!(f.row().reach.is_some());
    assert_eq!(f.directory.state(), FAILED);
    f.seat.audit.fail.store(false, Ordering::SeqCst);
    f.after(FAILED_RETRY_MS).await;
    let revision = f.row().revision;
    assert_eq!(revision, 2, "it was said already");
    let recorded = CloudAuditEvent::DirectoryListed { revision };
    assert_eq!(f.seat.audit.events(), [recorded]);
    f.after(FAILED_RETRY_MS + LISTING_REFRESH_MS).await;
    assert_eq!(f.seat.audit.events().len(), 1);
}

#[tokio::test]
async fn spec_keyrun_009_a_device_is_named_as_the_accounts_list_names_it() {
    let f = signed_in().await;
    f.directory.reconcile().await;
    let known = KnownDevices::new(
        f.seat.machine.clone(),
        f.devices.clone(),
        f.seat.held(),
        f.seat.clock.clone(),
    );
    let shown = |device: &str, name: &str| NamedDevice {
        device: device.into(),
        name: name.into(),
        kind: NamedKind::Computer,
    };
    let named = known.named(&[DEVICE, "device_unheard_of"]).await;
    let expected = [
        shown(DEVICE, "Ada’s MacBook Pro"),
        shown("device_unheard_of", "Device d_of"),
    ];
    assert_eq!(named, expected);

    f.seat.signs_in("ravi").await;
    f.seat.service.next([Fault::NeverLeaves]);
    let named = known.named(&[DEVICE]).await;
    assert_eq!(named[0].name, "Device cdef", "maya's names are gone");
}

const PHONE: &str = "device_phone";

impl Fixture {
    fn signs_in_a_phone(&self) {
        let card = DeviceCard {
            device: PHONE.into(),
            kind: DeviceKind::Phone,
            name: "Ada’s iPhone".into(),
            signing: [8; 32],
            sealing: [9; 32],
        };
        self.seat.service.sign_in("maya", &card);
    }

    async fn holds(&self) -> Arc<Holding> {
        self.seat.held().holds().await.unwrap().unwrap()
    }

    fn remover(&self) -> DeviceRemover {
        DeviceRemover::new(
            self.devices.clone(),
            self.seat.audit.clone(),
            self.seat.clock.clone(),
        )
    }

    async fn removes(&self, device: &str) -> Result<(), RemovalProblem> {
        let holding = self.holds().await;
        self.remover()
            .remove(caller("owner"), &holding, device)
            .await
    }

    fn has_a_phone(&self) -> bool {
        let rows = self.seat.service.devices_of("maya");
        rows.iter().any(|row| row.device == PHONE)
    }
}

#[tokio::test]
async fn spec_ndev_068_settings_shows_the_one_list_and_who_may_open_the_key() {
    let f = signed_in().await;
    f.signs_in_a_phone();
    let known = KnownDevices::new(
        f.seat.machine.clone(),
        f.devices.clone(),
        f.seat.held(),
        f.seat.clock.clone(),
    );
    let holds_the_key = |device: &str, this: bool| DeviceView {
        device: device.into(),
        this,
        let_in_by_nessa_ms: None,
    };
    let may_open = || {
        vec![
            holds_the_key("device_signed_out", false),
            holds_the_key(DEVICE, true),
        ]
    };
    let holding = f.holds().await;
    let shown = |device: &str, name: &str, kind, is_this_one, opens, is_signed_in| {
        let named = NamedDevice {
            device: device.into(),
            name: name.into(),
            kind,
        };
        AccountDeviceView {
            named,
            is_this_one,
            opens,
            let_in_by_nessa_ms: None,
            is_signed_in,
        }
    };
    let computer = NamedKind::Computer;
    assert_eq!(
        known.all(&holding, Some(may_open())).await.unwrap(),
        [
            shown(
                "device_signed_out",
                "Device _out",
                computer,
                false,
                Some(true),
                false
            ),
            shown(
                DEVICE,
                "Ada’s MacBook Pro",
                computer,
                true,
                Some(true),
                true
            ),
            shown(
                PHONE,
                "Ada’s iPhone",
                NamedKind::Phone,
                false,
                Some(false),
                true
            ),
        ]
    );
    assert_eq!(
        known.all(&holding, None).await.unwrap(),
        [
            shown(DEVICE, "Ada’s MacBook Pro", computer, true, None, true),
            shown(PHONE, "Ada’s iPhone", NamedKind::Phone, false, None, true),
        ]
    );
    f.seat.service.next([Fault::NeverLeaves]);
    assert!(known.all(&holding, Some(may_open())).await.is_err());
}

#[tokio::test]
async fn spec_ndev_069_removing_a_device_ends_its_sign_in_and_is_on_record() {
    let f = signed_in().await;
    f.signs_in_a_phone();
    f.removes(PHONE).await.unwrap();
    assert!(!f.has_a_phone());
    let device = || PHONE.to_owned();
    let recorded = [
        CloudAuditEvent::DeviceRemovalRequested { device: device() },
        CloudAuditEvent::DeviceRemoved { device: device() },
    ];
    assert_eq!(f.seat.audit.events(), recorded);
    f.removes(PHONE).await.unwrap();
    let gone = CloudAuditEvent::DeviceNotSignedIn { device: device() };
    assert_eq!(f.seat.audit.events().last(), Some(&gone));
    let own = f.removes(DEVICE).await;
    assert!(matches!(own, Err(RemovalProblem::ThisDevice)));
    let refused = CloudAuditEvent::DeviceRemovalFailed {
        device: DEVICE.into(),
        cause: "this_device",
    };
    assert_eq!(f.seat.audit.events().last(), Some(&refused));
}

#[tokio::test]
async fn spec_ndev_069_a_removal_nobody_can_record_is_not_done() {
    let f = signed_in().await;
    f.signs_in_a_phone();
    f.seat.audit.fail.store(true, Ordering::SeqCst);
    let refused = f.removes(PHONE).await;
    assert!(matches!(refused, Err(RemovalProblem::AuditUnavailable)));
    assert!(f.has_a_phone());
}

#[tokio::test]
async fn spec_ndev_069_a_removal_without_an_answer_is_on_record_and_can_be_asked_again() {
    let f = signed_in().await;
    f.signs_in_a_phone();
    f.seat.service.next([Fault::None, Fault::LosesTheAnswer]);
    let lost = f.removes(PHONE).await;
    assert!(matches!(lost, Err(RemovalProblem::Unconfirmed)));
    let unconfirmed = |event: &CloudAuditEvent| matches!(event, CloudAuditEvent::DeviceRemovalUnconfirmed { device, .. } if device == PHONE);
    assert!(f.seat.audit.events().last().is_some_and(unconfirmed));
    f.removes(PHONE).await.unwrap();
    assert!(!f.has_a_phone());
    let gone = CloudAuditEvent::DeviceNotSignedIn {
        device: PHONE.into(),
    };
    assert_eq!(f.seat.audit.events().last(), Some(&gone));
}

#[tokio::test]
async fn spec_ndev_069_a_removal_whose_end_nobody_could_record_is_never_told_as_not_made() {
    let f = signed_in().await;
    f.signs_in_a_phone();
    f.seat.audit.fail_removed.store(true, Ordering::SeqCst);
    let unsure = f.removes(PHONE).await;
    assert!(matches!(unsure, Err(RemovalProblem::Unconfirmed)));
    assert!(!f.has_a_phone());
    f.removes(PHONE).await.unwrap();
    let gone = CloudAuditEvent::DeviceNotSignedIn {
        device: PHONE.into(),
    };
    assert_eq!(f.seat.audit.events().last(), Some(&gone));
}

#[test]
fn spec_ndev_072_a_name_from_the_list_always_fits_and_hides_nothing() {
    let long = shown_name(&"é".repeat(60)).unwrap();
    assert_eq!(long, "é".repeat(32));
    let turned = shown_name("  Ada\u{202E}\u{200B}’s\niPhone ").unwrap();
    assert_eq!(turned, "Ada’s iPhone");
    assert_eq!(shown_name("\u{200B}\u{2066} \u{3164}"), None);
    let joined = Some("👩\u{200D}💻 Mac".to_owned());
    assert_eq!(listed_name(joined), "👩💻 Mac");
    assert_eq!(listed_name(Some("\n".into())), "Nessa");
}

struct Follows {
    linking: LinkingSwitch,
    fails: StdMutex<bool>,
    asked: StdMutex<usize>,
}

impl LinkingFollowsSignIn for Follows {
    fn signed_in(
        &self,
        still: StillSignedIn,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<LinkingFollowed, LinkingError>> + Send + '_>,
    > {
        Box::pin(async move {
            assert!(still());
            *self.asked.lock().unwrap() += 1;
            if *self.fails.lock().unwrap() {
                return Err(LinkingError::AddressInUse);
            }
            self.linking.turn_on();
            Ok(LinkingFollowed::TurnedOn)
        })
    }
}

fn follows(f: &Fixture, fails: bool) -> Arc<Follows> {
    let follows = Arc::new(Follows {
        linking: f.linking.clone(),
        fails: StdMutex::new(fails),
        asked: StdMutex::default(),
    });
    f.directory.turns_on(follows.clone());
    follows
}

#[tokio::test]
async fn spec_ndev_077_a_signed_in_computer_turns_linking_on_and_is_reached_at_once() {
    let f = fixture(Seat::of("maya").await, Err(NotListedReason::LinkingOff));
    let follows = follows(&f, false);
    f.directory.reconcile().await;
    assert!(f.row().reach.is_some());
    assert!(matches!(f.directory.state(), DirectoryState::Listed { .. }));
    f.after(LISTING_REFRESH_MS).await;
    assert_eq!(*follows.asked.lock().unwrap(), 1);
}

#[tokio::test]
async fn spec_ndev_077_signed_out_nothing_turns_linking_on() {
    let f = fixture(Seat::new(), Err(NotListedReason::LinkingOff));
    let follows = follows(&f, false);
    f.directory.reconcile().await;
    assert_eq!(*follows.asked.lock().unwrap(), 0);
    assert!(!f.linking.is_on());
}

#[tokio::test]
async fn spec_ndev_077_linking_that_could_not_be_turned_on_is_asked_again_later() {
    let f = fixture(Seat::of("maya").await, Err(NotListedReason::LinkingOff));
    let follows = follows(&f, true);
    f.directory.reconcile().await;
    f.after(FAILED_RETRY_MS - 1).await;
    assert_eq!(*follows.asked.lock().unwrap(), 1);
    assert_eq!(
        f.directory.state(),
        DirectoryState::NotListed(NotListedReason::LinkingOff)
    );
    *follows.fails.lock().unwrap() = false;
    f.after(FAILED_RETRY_MS).await;
    assert_eq!(*follows.asked.lock().unwrap(), 2);
    assert!(f.row().reach.is_some());
}

#[tokio::test]
async fn spec_ndev_076_linking_started_later_is_told_without_another_reason() {
    let f = fixture(Seat::of("maya").await, Err(NotListedReason::LinkingOff));
    let run = tokio::spawn(NessaCloudDirectory::run(Arc::downgrade(&f.directory)));
    for _ in 0..200 {
        if f.directory.state() == DirectoryState::NotListed(NotListedReason::LinkingOff) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    f.linking.turn_on();
    for _ in 0..200 {
        if matches!(f.directory.state(), DirectoryState::Listed { .. }) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    run.abort();
    assert!(f.row().reach.is_some());
}
