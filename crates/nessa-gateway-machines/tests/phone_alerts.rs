use std::sync::{Arc, Mutex};

use nessa_auth_pairing::application::pairing::{CredentialDevice, CredentialDeviceSource};
use nessa_auth_ports::application::ports::{AccessError, PortFuture};
use nessa_auth_ports::domain::{CredentialId, MembershipRole};
use nessa_contract_machines::methods::{PhoneAlertsRemove, PhoneAlertsSet};
use nessa_device_pairing::alerts::application::{
    AlertChange, AlertsRefused, DeviceToken, Forgotten, PhoneAlerts, WantedAlerts,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said, SignedIn};
use nessa_gateway_frame::Caller;
use nessa_gateway_machines::PhoneAlertsArea;
use serde_json::{json, Value};

#[derive(Default)]
struct Kept {
    asked: Mutex<Vec<String>>,
    refuses: Mutex<Option<AlertsRefused>>,
    keeps: Mutex<Option<AlertsRefused>>,
}

impl Kept {
    fn note(&self, change: AlertChange<'_>, what: String) -> Result<(), AlertsRefused> {
        let AlertChange {
            credential,
            request,
            by,
        } = change;
        let said = format!("{what} {credential} {request} {by}");
        self.asked.lock().unwrap().push(said);
        self.refuses.lock().unwrap().map_or(Ok(()), Err)
    }
}

impl PhoneAlerts for Kept {
    fn set(&self, change: AlertChange<'_>, wanted: WantedAlerts) -> Result<(), AlertsRefused> {
        let kinds = format!("{:?} {:?}", wanted.service, wanted.kinds);
        self.note(change, kinds)
    }

    fn forget(&self, change: AlertChange<'_>, cause: Forgotten) -> Result<(), AlertsRefused> {
        self.note(change, format!("{cause:?}"))?;
        self.keeps.lock().unwrap().map_or(Ok(()), Err)
    }

    fn forget_gone(&self, change: AlertChange<'_>, _: &DeviceToken) -> Result<(), AlertsRefused> {
        self.note(change, "gone".into())
    }

    fn kept(&self) -> Result<Vec<(String, WantedAlerts)>, AlertsRefused> {
        Ok(Vec::new())
    }
}

type Read = Result<Option<CredentialDevice>, AccessError>;

struct Devices(Read);

impl CredentialDeviceSource for Devices {
    fn credential_device<'a>(
        &'a self,
        _: &'a CredentialId,
    ) -> PortFuture<'a, Option<CredentialDevice>> {
        Box::pin(async { self.0 })
    }
}

const PHONE: Read = Ok(Some(CredentialDevice::Phone));

fn ada() -> Caller {
    owner(person("ada", "acme"))
}

fn signed_in() -> Arc<SignedIn> {
    Arc::new(SignedIn::now("ada", "acme", MembershipRole::Member))
}

fn area(kept: &Arc<Kept>, device: Read) -> PhoneAlertsArea {
    PhoneAlertsArea {
        alerts: Some(kept.clone()),
        devices: Arc::new(Devices(device)),
        access: signed_in(),
    }
}

fn wants(token: &str) -> Value {
    json!({
        "requestId": "r1", "deviceToken": token, "environment": "development",
        "kinds": ["handoff", "needsYou"],
    })
}

async fn both(area: &PhoneAlertsArea) -> [Result<Value, Said>; 2] {
    let set = ask::<PhoneAlertsSet>(area, &ada(), wants(&"ab".repeat(32))).await;
    let removed = ask::<PhoneAlertsRemove>(area, &ada(), json!({"requestId": "r2"})).await;
    [set, removed]
}

#[tokio::test]
async fn spec_phonealerts_001_a_phone_asks_for_itself() {
    let kept = Arc::<Kept>::default();
    let area = area(&kept, PHONE);
    assert_eq!(both(&area).await, [Ok(json!({})), Ok(json!({}))]);
    let (caller, asked) = (ada(), kept.asked.lock().unwrap());
    let credential = caller.credential().as_str();
    assert_eq!(
        *asked,
        [
            format!("Development {{NeedsYou, Handoff}} {credential} r1 ada"),
            format!("Asked {credential} r2 ada"),
        ]
    );
}

#[tokio::test]
async fn spec_phonealerts_001_who_is_not_a_paired_phone() {
    let kept = Arc::<Kept>::default();
    for (device, code) in [
        (Ok(None), "device_not_paired"),
        (
            Ok(Some(CredentialDevice::PairedDevice)),
            "device_not_paired",
        ),
        (Ok(Some(CredentialDevice::Peer)), "device_not_paired"),
        (Ok(Some(CredentialDevice::Token)), "device_not_paired"),
        (Err(AccessError::Unavailable), "unavailable"),
    ] {
        let refused = Err((Happened::Nothing, code, None));
        assert!(both(&area(&kept, device))
            .await
            .iter()
            .all(|said| *said == refused));
    }
    let without = PhoneAlertsArea {
        alerts: None,
        devices: Arc::new(Devices(PHONE)),
        access: signed_in(),
    };
    let refused = Err((Happened::Nothing, "not_supported", None));
    assert!(both(&without).await.iter().all(|said| *said == refused));
    assert!(kept.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_phonealerts_005_a_change_that_was_not_made_says_so() {
    let kept = Arc::<Kept>::default();
    for (why, happened, code) in [
        (AlertsRefused::NotKept, Happened::Nothing, "unavailable"),
        (
            AlertsRefused::NotConfirmed,
            Happened::Unknown,
            "unavailable",
        ),
        (
            AlertsRefused::NotRecorded,
            Happened::Nothing,
            "audit_unavailable",
        ),
    ] {
        *kept.refuses.lock().unwrap() = Some(why);
        let refused = Err((happened, code, None));
        let area = area(&kept, PHONE);
        assert!(both(&area).await.iter().all(|said| *said == refused));
    }
}

#[tokio::test]
async fn spec_phonealerts_006_what_is_no_token_is_refused() {
    let kept = Arc::<Kept>::default();
    let area = area(&kept, PHONE);
    let refused = ask::<PhoneAlertsSet>(&area, &ada(), wants(&"zz".repeat(32))).await;
    assert_eq!(refused, Err((Happened::Nothing, "invalid_request", None)));
    assert!(kept.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_phonealerts_006_a_token_is_as_long_as_the_contract_says() {
    let schema: Value = serde_json::from_str(nessa_contract_machines::schema::SCHEMA_JSON).unwrap();
    let token = &schema["$defs"]["PhoneAlertsSetParams"]["properties"]["deviceToken"];
    let length = |bound: &str| usize::try_from(token[bound].as_u64().unwrap()).unwrap();
    let (least, most) = (length("minLength"), length("maxLength"));
    let area = area(&Arc::default(), PHONE);
    for (digits, taken) in [
        (least - 2, false),
        (least, true),
        (most, true),
        (most + 2, false),
    ] {
        let said = ask::<PhoneAlertsSet>(&area, &ada(), wants(&"a".repeat(digits))).await;
        assert_eq!(said.is_ok(), taken, "{digits}");
    }
}

#[tokio::test]
async fn spec_phonealerts_004_a_phone_that_changes_while_it_asks() {
    for (why, happened, code, last) in [
        (
            AccessError::CredentialRevoked,
            Happened::Nothing,
            "not_signed_in",
            "CredentialRevoked",
        ),
        (
            AccessError::Unavailable,
            Happened::Unknown,
            "unavailable",
            "Development",
        ),
    ] {
        let kept = Arc::<Kept>::default();
        let mut area = area(&kept, PHONE);
        area.access = Arc::new(SignedIn::unreadable(why));
        let set = ask::<PhoneAlertsSet>(&area, &ada(), wants(&"ab".repeat(32))).await;
        assert_eq!(set, Err((happened, code, None)));
        let asked = kept.asked.lock().unwrap();
        assert!(asked.last().unwrap().starts_with(last), "{asked:?}");
    }
}

#[tokio::test]
async fn spec_phonealerts_005_a_revoked_phone_that_can_not_be_forgotten() {
    for why in [AlertsRefused::NotRecorded, AlertsRefused::NotKept] {
        let kept = Arc::<Kept>::default();
        *kept.keeps.lock().unwrap() = Some(why);
        let mut area = area(&kept, PHONE);
        area.access = Arc::new(SignedIn::unreadable(AccessError::CredentialRevoked));
        let set = ask::<PhoneAlertsSet>(&area, &ada(), wants(&"ab".repeat(32))).await;
        assert_eq!(set, Err((Happened::Unknown, "unavailable", None)));
    }
}

#[tokio::test]
async fn spec_phonealerts_006_a_request_id_is_bounded() {
    let kept = Arc::<Kept>::default();
    let area = area(&kept, PHONE);
    for (length, taken) in [(0, false), (1, true), (256, true), (257, false)] {
        let mut set = wants(&"ab".repeat(32));
        set["requestId"] = json!("r".repeat(length));
        let remove = json!({"requestId": "r".repeat(length)});
        let said = [
            ask::<PhoneAlertsSet>(&area, &ada(), set).await,
            ask::<PhoneAlertsRemove>(&area, &ada(), remove).await,
        ];
        assert!(said.iter().all(|said| said.is_ok() == taken), "{length}");
    }
}
