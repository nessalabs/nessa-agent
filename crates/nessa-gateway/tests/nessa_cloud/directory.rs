use std::sync::{atomic::Ordering, Arc, Mutex as StdMutex};

use async_trait::async_trait;
use nessa_account_key::application::Holding;
use nessa_cloud_client::{is_reach_of, stand_in::Fault, CallError};
use nessa_cloud_contract::{Device, DeviceList};
use nessa_cloud_sealing::{from_text_32, to_text};

use super::seat::{caller, Seat, DEVICE, NOW_MS};
use crate::nessa_cloud::{
    account_key::application::{KnownDevices, NamedDevice, NamedKind, ThisDevice},
    application::{CloudAuditEvent, CloudConnectionWatcher},
    directory::{
        application::{AccountDevices, DirectoryInputs, NessaCloudDirectory, NewDescription},
        domain::{
            is_due, next_sequence, Description, DirectoryState, NotListedReason, Reached, Told,
            FAILED_RETRY_MS, LISTING_REFRESH_MS,
        },
        infrastructure::CloudDevices,
    },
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
}

struct Fixture {
    seat: Seat,
    devices: Arc<Watched>,
    directory: Arc<NessaCloudDirectory>,
}

fn fixture(seat: Seat, reach: Result<Reached, NotListedReason>) -> Fixture {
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
        reach,
        machine: seat.machine.clone(),
        audit: seat.audit.clone(),
        clock: seat.clock.clone(),
    }));
    Fixture {
        seat,
        devices,
        directory,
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
    assert!(matches!(
        f.directory.state(),
        DirectoryState::Listed { .. }
    ));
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
    assert!(matches!(
        f.directory.state(),
        DirectoryState::Listed { .. }
    ));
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
        ThisDevice {
            machine: f.seat.machine.clone(),
            platform: "macos",
        },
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
