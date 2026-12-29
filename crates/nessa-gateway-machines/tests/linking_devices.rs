use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

use async_trait::async_trait;
use nessa_auth_pairing::{
    application::pairing::{OwnerDecision, PairingStoreError},
    domain::pairing::{
        ConsentClass, DeviceKey, InvitationId, OwnerPhoneRequest, OwnerPhoneRequestId,
        OwnerPhoneSource, PairingError, PairingRecord,
    },
};
use nessa_auth_ports::{
    application::{ports::AccessError, session::AuthenticatedSession},
    domain::{OrganizationId, Resource, ResourceId},
};
use nessa_contract_machines::methods::{
    PairingsApprove, PairingsCancel, PairingsCreate, PairingsDeny, PairingsGet,
    PairingsGetAccountDevices, PairingsGetTunnel, PairingsList, PairingsSetAccountDevices,
    PairingsSetLinking, PairingsSetTunnel, PhonesGetEndpoint,
};
use nessa_device_pairing::application::{
    AccountDevices, Approval, LinkingApply, LinkingCaller, LinkingChange, LinkingError,
    LinkingSwitch, NativeLinking, OwnerError, ReceiverError, SavedTunnel, TunnelChange,
    TunnelRequest,
};
use nessa_device_pairing::infrastructure::{PairingRuntimeError, PhoneAuthorization};
use nessa_device_pairing::tunnel::application::TunnelMode;
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_machines::{DeviceLinkingArea, Invited, OwnersPairing};
use serde_json::json;

type Why = fn() -> PairingRuntimeError;

struct Refusing {
    why: Why,
    asked: Mutex<Vec<String>>,
    told_again: AtomicUsize,
}

impl Refusing {
    fn asked<T>(&self, what: &str, by: &AuthenticatedSession) -> Result<T, PairingRuntimeError> {
        let who = by.context().principal_id().as_str();
        self.asked.lock().unwrap().push(format!("{what} by {who}"));
        Err((self.why)())
    }
}

#[async_trait]
impl OwnersPairing for Refusing {
    async fn create(
        &self,
        session: &AuthenticatedSession,
        class: ConsentClass,
        same_person: bool,
    ) -> Result<Invited, PairingRuntimeError> {
        self.asked(&format!("{class:?} same {same_person}"), session)
    }

    async fn pending(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Box<[PairingRecord]>, PairingRuntimeError> {
        self.asked("pending", session)
    }

    async fn status(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        self.asked(&format!("status {}", invitation.bytes()[0]), session)
    }

    async fn approve(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
        device: DeviceKey,
    ) -> Result<Approval, PairingRuntimeError> {
        let (invitation, device) = (invitation.bytes()[0], device.bytes()[0]);
        self.asked(&format!("approve {invitation} {device}"), session)
    }

    async fn decide(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
        decision: OwnerDecision,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        let decided = match decision {
            OwnerDecision::Deny => "deny",
            OwnerDecision::Cancel => "cancel",
            _ => "another decision",
        };
        self.asked(&format!("{decided} {}", invitation.bytes()[0]), session)
    }

    async fn authorize_phone(
        &self,
        session: &AuthenticatedSession,
        _: OwnerPhoneRequest,
        _: [u8; 64],
    ) -> Result<PhoneAuthorization, PairingRuntimeError> {
        self.asked("authorize", session)
    }

    async fn phone_status(
        &self,
        session: &AuthenticatedSession,
        _: OwnerPhoneSource,
        _: OwnerPhoneRequestId,
        _: [u8; 32],
    ) -> Result<PhoneAuthorization, PairingRuntimeError> {
        self.asked("phone", session)
    }

    fn native_endpoint(&self) -> Option<(std::net::SocketAddr, [u8; 44])> {
        None
    }

    fn tell_introductions_again(&self) {
        self.told_again.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct Linking {
    fails: Mutex<Option<LinkingError>>,
    callers: Mutex<Vec<LinkingCaller>>,
    asked: Mutex<Vec<TunnelRequest>>,
}

impl Linking {
    fn answered<T>(&self, value: T) -> Result<T, LinkingError> {
        let fails = *self.fails.lock().unwrap();
        fails.map_or(Ok(value), Err)
    }
}

type Answer<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, LinkingError>> + Send + 'a>>;

impl NativeLinking for Linking {
    fn set(&self, caller: LinkingCaller, enabled: bool) -> Answer<'_, LinkingChange> {
        self.callers.lock().unwrap().push(caller);
        let applies = LinkingApply::Restarting;
        Box::pin(async move { self.answered(LinkingChange { enabled, applies }) })
    }

    fn set_tunnel(
        &self,
        caller: LinkingCaller,
        request: TunnelRequest,
    ) -> Answer<'_, TunnelChange> {
        self.callers.lock().unwrap().push(caller);
        let change = TunnelChange {
            enabled: request.enabled,
            mode: request.mode.unwrap_or(TunnelMode::Quick),
            applies: LinkingApply::Unchanged,
        };
        self.asked.lock().unwrap().push(request);
        Box::pin(async move { self.answered(change) })
    }

    fn tunnel(&self) -> Answer<'_, SavedTunnel> {
        let saved = SavedTunnel {
            enabled: true,
            mode: TunnelMode::Named,
            hostname: None,
            has_token: true,
            ingress: "127.0.0.1:4100".parse().unwrap(),
        };
        Box::pin(async move { self.answered(saved) })
    }

    fn account_devices(&self) -> AccountDevices {
        AccountDevices::Ask
    }

    fn set_account_devices(
        &self,
        caller: LinkingCaller,
        _request_id: String,
        devices: AccountDevices,
    ) -> Answer<'_, AccountDevices> {
        self.callers.lock().unwrap().push(caller);
        Box::pin(async move { self.answered(devices) })
    }
}

fn area(
    pairing: Option<Arc<dyn OwnersPairing>>,
    linking: Option<Arc<dyn NativeLinking>>,
) -> DeviceLinkingArea {
    DeviceLinkingArea {
        gateway: Resource::new(
            OrganizationId::new("acme").unwrap(),
            ResourceId::new("gateway").unwrap(),
        ),
        pairing,
        linking,
        served: LinkingSwitch::new(true),
        tunnel: None,
        relay: None,
    }
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

fn unknown(code: &'static str) -> Said {
    (Happened::Unknown, code, None)
}

async fn refusals(area: &DeviceLinkingArea) -> [Said; 6] {
    let ada = owner(person("ada", "acme"));
    let invited = json!({"invitationId": vec![3; 16]});
    let approve = json!({"invitationId": vec![3; 16], "deviceKey": vec![7; 32]});
    [
        ask::<PairingsCreate>(
            area,
            &ada,
            json!({"enrollee": "gateway", "samePerson": true}),
        )
        .await
        .unwrap_err(),
        ask::<PairingsList>(area, &ada, json!({}))
            .await
            .unwrap_err(),
        ask::<PairingsGet>(area, &ada, invited.clone())
            .await
            .unwrap_err(),
        ask::<PairingsApprove>(area, &ada, approve)
            .await
            .unwrap_err(),
        ask::<PairingsDeny>(area, &ada, invited.clone())
            .await
            .unwrap_err(),
        ask::<PairingsCancel>(area, &ada, invited)
            .await
            .unwrap_err(),
    ]
}

async fn refused(why: Why) -> [Said; 6] {
    let pairing = Arc::new(Refusing {
        why,
        asked: Mutex::default(),
        told_again: AtomicUsize::default(),
    });
    let said = refusals(&area(Some(pairing.clone()), None)).await;
    let asked = pairing.asked.lock().unwrap();
    assert_eq!(
        *asked,
        [
            "PeerRead same true by ada",
            "pending by ada",
            "status 3 by ada",
            "approve 3 7 by ada",
            "deny 3 by ada",
            "cancel 3 by ada",
        ]
    );
    said
}

#[tokio::test]
async fn a_refusal_the_pairing_rules_made_changed_nothing() {
    let rules: [(Why, &str); 5] = [
        (|| PairingRuntimeError::Busy, "busy"),
        (|| PairingRuntimeError::NoInvitation, "pairing_not_found"),
        (
            || PairingRuntimeError::Owner(OwnerError::Domain(PairingError::Conflict)),
            "pairing_conflict",
        ),
        (
            || PairingRuntimeError::Owner(OwnerError::Domain(PairingError::Expired)),
            "pairing_ineligible",
        ),
        (
            || PairingRuntimeError::Owner(OwnerError::Authorization(AccessError::Denied)),
            "not_allowed",
        ),
    ];
    for (why, code) in rules {
        for said in refused(why).await {
            assert_eq!(said, nothing(code));
        }
    }
}

#[tokio::test]
async fn a_change_the_registry_did_not_answer_may_have_happened() {
    let lost: [Why; 3] = [
        || PairingRuntimeError::Enrollment(PairingStoreError::Unavailable),
        || PairingRuntimeError::Owner(OwnerError::Authorization(AccessError::Unavailable)),
        || PairingRuntimeError::Receiver(ReceiverError::Unavailable),
    ];
    for why in lost {
        for said in refused(why).await {
            assert_eq!(said, unknown("unavailable"));
        }
    }
}

#[tokio::test]
async fn only_a_new_invitation_can_be_one_too_many() {
    let full: Why = || PairingRuntimeError::Owner(OwnerError::Domain(PairingError::Capacity));
    let [create, rest @ ..] = refused(full).await;
    assert_eq!(create, nothing("pairing_limit_reached"));
    for said in rest {
        assert_eq!(said, unknown("unavailable"));
    }
}

#[tokio::test]
async fn a_gateway_that_pairs_nothing_says_so() {
    let bare = area(None, None);
    for said in refusals(&bare).await {
        assert_eq!(said, nothing("not_supported"));
    }
    let ada = owner(person("ada", "acme"));
    let endpoint = ask::<PhonesGetEndpoint>(&bare, &ada, json!({})).await;
    assert_eq!(endpoint.unwrap_err(), nothing("not_supported"));
    let linking = ask::<PairingsSetLinking>(&bare, &ada, json!({"enabled": true})).await;
    assert_eq!(linking.unwrap_err(), nothing("unavailable"));
    let tunnel = ask::<PairingsGetTunnel>(&bare, &ada, json!({})).await;
    assert_eq!(tunnel.unwrap_err(), nothing("unavailable"));
}

#[tokio::test]
async fn spec_ndev_076_while_linking_is_off_nothing_is_linked() {
    let why: Why = || PairingRuntimeError::Busy;
    let pairing = Arc::new(Refusing {
        why,
        asked: Mutex::default(),
        told_again: AtomicUsize::default(),
    });
    let mut off = area(Some(pairing.clone()), None);
    off.served = LinkingSwitch::new(false);
    for said in refusals(&off).await {
        assert_eq!(said, nothing("not_supported"));
    }
    assert!(pairing.asked.lock().unwrap().is_empty());
    off.served.turn_on();
    for said in refusals(&off).await {
        assert_eq!(said, nothing("busy"));
    }
}

#[tokio::test]
async fn linking_and_the_tunnel_change_in_the_callers_name() {
    let linking = Arc::new(Linking::default());
    let area = area(None, Some(linking.clone()));
    let ada = owner(person("ada", "acme"));
    let set = ask::<PairingsSetLinking>(&area, &ada, json!({"enabled": true})).await;
    assert_eq!(
        set.unwrap(),
        json!({"enabled": true, "applies": "restarting"})
    );
    let request = json!({"enabled": true, "mode": "named", "hostname": "https://box.example"});
    let tunnel = ask::<PairingsSetTunnel>(&area, &ada, request).await;
    assert_eq!(
        tunnel.unwrap(),
        json!({"enabled": true, "mode": "named", "applies": "unchanged"})
    );
    let saved = ask::<PairingsGetTunnel>(&area, &ada, json!({}))
        .await
        .unwrap();
    assert_eq!(saved["hasToken"], true);
    assert_eq!(saved["status"], "off");
    assert_eq!(saved["ingress"], "127.0.0.1:4100");
    for caller in linking.callers.lock().unwrap().iter() {
        assert_eq!(caller.principal_id, "ada");
        assert_eq!(caller.organization_id, "acme");
        assert_eq!(caller.credential_id, "credential-ada");
    }
    for wrong in [
        json!({"enabled": true, "hostname": "not an address"}),
        json!({"enabled": true, "token": "two words"}),
    ] {
        let refused = ask::<PairingsSetTunnel>(&area, &ada, wrong).await;
        assert_eq!(refused.unwrap_err(), nothing("invalid_request"));
    }
    assert_eq!(linking.asked.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_refused_tunnel_says_whether_the_choice_may_be_saved() {
    let linking = Arc::new(Linking::default());
    let area = area(None, Some(linking.clone()));
    let ada = owner(person("ada", "acme"));
    for (failure, said) in [
        (LinkingError::Busy, nothing("busy")),
        (
            LinkingError::AddressInUse,
            nothing("pairing_address_in_use"),
        ),
        (LinkingError::LinkingOff, nothing("pairing_linking_off")),
        (
            LinkingError::TunnelIncomplete,
            nothing("pairing_tunnel_incomplete"),
        ),
        (LinkingError::Unavailable, unknown("unavailable")),
        (LinkingError::AuditUnavailable, unknown("audit_unavailable")),
    ] {
        *linking.fails.lock().unwrap() = Some(failure);
        let refused = ask::<PairingsSetTunnel>(&area, &ada, json!({"enabled": false})).await;
        assert_eq!(refused.unwrap_err(), said, "{failure:?}");
    }
    *linking.fails.lock().unwrap() = Some(LinkingError::Unavailable);
    let read = ask::<PairingsGetTunnel>(&area, &ada, json!({})).await;
    assert_eq!(read.unwrap_err(), nothing("unavailable"));
}

#[tokio::test]
async fn spec_ndev_079_the_choice_for_the_accounts_devices_looks_at_who_waits_again() {
    let why: Why = || PairingRuntimeError::Busy;
    let pairing = Arc::new(Refusing {
        why,
        asked: Mutex::default(),
        told_again: AtomicUsize::default(),
    });
    let linking = Arc::new(Linking::default());
    let area = area(Some(pairing.clone()), Some(linking.clone()));
    let ada = owner(person("ada", "acme"));
    let always = json!({"requestId": "r", "allow": "always"});
    let read = ask::<PairingsGetAccountDevices>(&area, &ada, json!({})).await;
    assert_eq!(read.unwrap(), json!({"allow": "ask"}));
    for request_id in [String::new(), "r".repeat(257)] {
        let params = json!({"requestId": request_id, "allow": "always"});
        let refused = ask::<PairingsSetAccountDevices>(&area, &ada, params).await;
        assert_eq!(refused.unwrap_err(), nothing("invalid_request"));
    }
    assert!(linking.callers.lock().unwrap().is_empty());
    let set = ask::<PairingsSetAccountDevices>(&area, &ada, always.clone()).await;
    assert_eq!(set.unwrap(), json!({"allow": "always"}));
    assert_eq!(pairing.told_again.load(Ordering::SeqCst), 1);
    assert_eq!(linking.callers.lock().unwrap()[0].principal_id, "ada");
    for (failure, said) in [
        (LinkingError::Busy, nothing("busy")),
        (LinkingError::LinkingOff, nothing("pairing_linking_off")),
        (LinkingError::Unavailable, unknown("unavailable")),
        (LinkingError::AuditUnavailable, unknown("audit_unavailable")),
    ] {
        *linking.fails.lock().unwrap() = Some(failure);
        let refused = ask::<PairingsSetAccountDevices>(&area, &ada, always.clone()).await;
        assert_eq!(refused.unwrap_err(), said, "{failure:?}");
    }
    assert_eq!(pairing.told_again.load(Ordering::SeqCst), 1);
}
