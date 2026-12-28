use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use nessa_auth_ports::application::ports::{AccessError, AccessReader};
use nessa_auth_ports::domain::{CredentialId, MembershipRole, OrganizationId, PrincipalId};
use nessa_contract_machines::methods::{PhoneAlertsRemove, PhoneAlertsSet};
use nessa_conversation::{application::ReceiverAuthority, domain::ReceiverBinding};
use nessa_device_pairing::alerts::application::{
    AlertChange, AlertsRefused, Forgotten, PhoneAlerts, WantedAlerts,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said, SignedIn};
use nessa_gateway_frame::Caller;
use nessa_gateway_machines::PhoneAlertsArea;
use nessa_session_view::read_scope::ReadRefusal;
use serde_json::{json, Value};

#[derive(Default)]
struct Kept {
    asked: Mutex<Vec<String>>,
    refuses: Mutex<Option<AlertsRefused>>,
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
        self.note(change, format!("{cause:?}"))
    }
}

type Read = Result<Option<ReceiverBinding>, ReadRefusal>;

struct Devices {
    first: Mutex<Option<Read>>,
    then: Read,
}

impl ReceiverAuthority for Devices {
    fn resolve<'a>(
        &'a self,
        _: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        let first = self.first.lock().unwrap().take();
        Box::pin(async { first.unwrap_or_else(|| self.then.clone()) })
    }
}

fn ada() -> Caller {
    owner(person("ada", "acme"))
}

fn paired(active: bool) -> ReceiverBinding {
    ReceiverBinding {
        receiver_id: "phone".into(),
        credential_id: ada().credential().clone(),
        organization_id: OrganizationId::new("acme").unwrap(),
        owner_id: PrincipalId::new("ada").unwrap(),
        access_epoch: 1,
        active,
    }
}

fn signed_in() -> Arc<SignedIn> {
    Arc::new(SignedIn::now("ada", "acme", MembershipRole::Member))
}

fn area(kept: &Arc<Kept>, device: Read) -> PhoneAlertsArea {
    PhoneAlertsArea {
        alerts: Some(kept.clone()),
        devices: Some(Arc::new(Devices {
            first: Mutex::new(None),
            then: device,
        })),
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
    let area = area(&kept, Ok(Some(paired(true))));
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
        (Ok(Some(paired(false))), "not_signed_in"),
        (Err(ReadRefusal::Unverifiable), "unavailable"),
    ] {
        let refused = Err((Happened::Nothing, code, None));
        assert!(both(&area(&kept, device))
            .await
            .iter()
            .all(|said| *said == refused));
    }
    let without = PhoneAlertsArea {
        alerts: Some(kept.clone()),
        devices: None,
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
        let area = area(&kept, Ok(Some(paired(true))));
        assert!(both(&area).await.iter().all(|said| *said == refused));
    }
}

#[tokio::test]
async fn spec_phonealerts_006_what_is_no_token_is_refused() {
    let kept = Arc::<Kept>::default();
    let area = area(&kept, Ok(Some(paired(true))));
    let refused = ask::<PhoneAlertsSet>(&area, &ada(), wants(&"zz".repeat(32))).await;
    assert_eq!(refused, Err((Happened::Nothing, "invalid_request", None)));
    assert!(kept.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_phonealerts_006_a_token_is_as_long_as_the_contract_says() {
    let schema: Value = serde_json::from_str(nessa_product_values::schema::V1_JSON).unwrap();
    let token = &schema["$defs"]["PhoneAlertsSetParams"]["properties"]["deviceToken"];
    let length = |bound: &str| usize::try_from(token[bound].as_u64().unwrap()).unwrap();
    let (least, most) = (length("minLength"), length("maxLength"));
    let area = area(&Arc::default(), Ok(Some(paired(true))));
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

async fn set_and_then(
    access: Arc<dyn AccessReader>,
    then: Read,
) -> (Result<Value, Said>, Vec<String>) {
    let kept = Arc::<Kept>::default();
    let area = PhoneAlertsArea {
        alerts: Some(kept.clone()),
        devices: Some(Arc::new(Devices {
            first: Mutex::new(Some(Ok(Some(paired(true))))),
            then,
        })),
        access,
    };
    let set = ask::<PhoneAlertsSet>(&area, &ada(), wants(&"ab".repeat(32))).await;
    let asked = kept.asked.lock().unwrap().clone();
    (set, asked)
}

#[tokio::test]
async fn spec_phonealerts_004_a_phone_revoked_while_it_asks_is_forgotten() {
    let revoked = Arc::new(SignedIn::unreadable(AccessError::CredentialRevoked));
    let still = || Ok(Some(paired(true)));
    for (access, then, cause, code) in [
        (revoked, still(), "CredentialRevoked", "not_signed_in"),
        (
            signed_in(),
            Ok(Some(paired(false))),
            "CredentialRevoked",
            "not_signed_in",
        ),
        (signed_in(), Ok(None), "Unpaired", "device_not_paired"),
    ] {
        let (set, asked) = set_and_then(access, then).await;
        assert_eq!(set, Err((Happened::Nothing, code, None)));
        assert!(asked.last().unwrap().starts_with(cause), "{asked:?}");
        assert_eq!(asked.len(), 2);
    }
}

#[tokio::test]
async fn spec_phonealerts_004_a_phone_that_can_not_be_asked_about_is_kept() {
    let unread = Arc::new(SignedIn::unreadable(AccessError::Unavailable));
    for (access, then) in [
        (unread, Ok(Some(paired(true)))),
        (signed_in(), Err(ReadRefusal::Unverifiable)),
    ] {
        let (set, asked) = set_and_then(access, then).await;
        assert_eq!(set, Err((Happened::Unknown, "unavailable", None)));
        assert_eq!(asked.len(), 1);
    }
}

#[tokio::test]
async fn spec_phonealerts_006_a_request_id_is_bounded() {
    let kept = Arc::<Kept>::default();
    let area = area(&kept, Ok(Some(paired(true))));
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
