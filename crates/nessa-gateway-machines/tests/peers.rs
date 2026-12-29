use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth_pairing::{adapters::pairing::ManualCode, domain::pairing::DeviceKey};
use nessa_auth_ports::domain::PrincipalId;
use nessa_client_core::retained::FollowRule;
use nessa_contract_machines::methods::{
    PeerGatewaysAdd, PeerGatewaysList, PeerGatewaysRemove, PeerGatewaysSetCopied,
    PeerGatewaysSetRelay,
};
use nessa_device_pairing::application::LinkingSwitch;
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_machines::{OwnersPeers, PeersArea};
use nessa_peer_gateways::infrastructure::{FollowChoice, PeerEntry, PeerError, PeerSync};
use nessa_protocol::relay::RelayAddress;
use serde_json::{json, Value};

struct Peers {
    refuses: Mutex<PeerError>,
    asked: Mutex<Vec<String>>,
}

impl Peers {
    fn asked(&self, what: &str, by: &PrincipalId) -> PeerError {
        let who = by.as_str();
        self.asked.lock().unwrap().push(format!("{what} by {who}"));
        *self.refuses.lock().unwrap()
    }
}

#[async_trait]
impl OwnersPeers for Peers {
    async fn enroll(
        &self,
        address: SocketAddr,
        relay: Option<RelayAddress>,
        _: ManualCode,
        by: &PrincipalId,
    ) -> Result<PeerEntry, PeerError> {
        let relayed = relay.is_some();
        Err(self.asked(&format!("enroll {address} relay {relayed}"), by))
    }

    async fn list(&self) -> Result<Vec<(PeerEntry, Option<PeerSync>)>, PeerError> {
        Err(*self.refuses.lock().unwrap())
    }

    async fn relay(
        &self,
        peer: DeviceKey,
        _: Option<RelayAddress>,
        by: &PrincipalId,
    ) -> Result<PeerEntry, PeerError> {
        Err(self.asked(&format!("relay {}", peer.bytes()[0]), by))
    }

    async fn forget(&self, peer: DeviceKey, by: &PrincipalId) -> Result<PeerEntry, PeerError> {
        Err(self.asked(&format!("forget {}", peer.bytes()[0]), by))
    }

    async fn follow(
        &self,
        peer: DeviceKey,
        rule: FollowRule,
        by: &PrincipalId,
    ) -> Result<FollowChoice, PeerError> {
        let kept = rule.keep_bytes();
        let refused = self.asked(&format!("follow {} keep {kept}", peer.bytes()[0]), by);
        if refused == PeerError::Capacity {
            return Ok(FollowChoice {
                rule,
                replica_reset: true,
            });
        }
        Err(refused)
    }
}

const KEPT: u64 = 64 * 1024 * 1024;

fn key() -> Vec<u8> {
    vec![7; 32]
}

const CODE: &str = "ABCD-EFGH";

async fn every_refusal(error: PeerError) -> [Said; 5] {
    let peers = Arc::new(Peers {
        refuses: Mutex::new(error),
        asked: Mutex::default(),
    });
    let area = PeersArea {
        peers: Some(peers),
        served: LinkingSwitch::new(true),
    };
    let ada = owner(person("ada", "acme"));
    let enroll = json!({"address": "10.0.0.2:4000", "code": CODE});
    let follow = json!({"peerKey": key(), "sessions": [], "keepBytes": KEPT});
    [
        ask::<PeerGatewaysList>(&area, &ada, json!({}))
            .await
            .unwrap_err(),
        ask::<PeerGatewaysAdd>(&area, &ada, enroll)
            .await
            .unwrap_err(),
        ask::<PeerGatewaysSetRelay>(&area, &ada, json!({"peerKey": key(), "relay": null}))
            .await
            .unwrap_err(),
        ask::<PeerGatewaysRemove>(&area, &ada, json!({"peerKey": key()}))
            .await
            .unwrap_err(),
        ask::<PeerGatewaysSetCopied>(&area, &ada, follow)
            .await
            .unwrap_err(),
    ]
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

fn unknown(code: &'static str) -> Said {
    (Happened::Unknown, code, None)
}

#[tokio::test]
async fn each_refusal_says_whether_the_change_may_have_happened() {
    let never = || unknown("unavailable");
    let busy = every_refusal(PeerError::Busy).await;
    let expected = || nothing("busy");
    assert_eq!(
        busy,
        [never(), expected(), expected(), expected(), expected()]
    );
    let lost = every_refusal(PeerError::Unavailable).await;
    let expected = || unknown("unavailable");
    assert_eq!(
        lost,
        [
            nothing("unavailable"),
            expected(),
            expected(),
            expected(),
            expected()
        ]
    );
    let unrecorded = every_refusal(PeerError::AuditUnavailable).await;
    let expected = || unknown("audit_unavailable");
    assert_eq!(
        unrecorded,
        [never(), expected(), expected(), expected(), expected()]
    );
    let missing = every_refusal(PeerError::NotFound).await;
    let expected = || nothing("peer_not_found");
    assert_eq!(
        missing,
        [never(), never(), expected(), expected(), expected()]
    );
    for (error, said) in [
        (PeerError::Unreachable, unknown("peer_unreachable")),
        (
            PeerError::InvitationRefused,
            unknown("peer_invitation_refused"),
        ),
        (PeerError::WrongInvitation, nothing("peer_wrong_invitation")),
        (PeerError::OwnGateway, unknown("peer_own_gateway")),
        (PeerError::Exists, unknown("peer_exists")),
        (PeerError::Capacity, unknown("peer_limit_reached")),
    ] {
        assert_eq!(every_refusal_of_enrolling(error).await, said);
    }
}

async fn every_refusal_of_enrolling(error: PeerError) -> Said {
    let peers = Arc::new(Peers {
        refuses: Mutex::new(error),
        asked: Mutex::default(),
    });
    let area = PeersArea {
        peers: Some(peers),
        served: LinkingSwitch::new(true),
    };
    let ada = owner(person("ada", "acme"));
    let enroll = json!({"address": "10.0.0.2:4000", "code": CODE});
    ask::<PeerGatewaysAdd>(&area, &ada, enroll)
        .await
        .unwrap_err()
}

#[tokio::test]
async fn a_choice_is_kept_in_the_callers_name_and_told_back() {
    let peers = Arc::new(Peers {
        refuses: Mutex::new(PeerError::Capacity),
        asked: Mutex::default(),
    });
    let area = PeersArea {
        peers: Some(peers.clone()),
        served: LinkingSwitch::new(true),
    };
    let ada = owner(person("ada", "acme"));
    let follow = json!({"peerKey": key(), "sessions": [], "keepBytes": KEPT});
    let told = ask::<PeerGatewaysSetCopied>(&area, &ada, follow)
        .await
        .unwrap();
    assert_eq!(told["keepBytes"], KEPT);
    assert_eq!(told["replicaReset"], true);
    assert_eq!(told["peerKey"], json!(key()));
    let asked = peers.asked.lock().unwrap();
    assert_eq!(*asked, [format!("follow 7 keep {KEPT} by ada")]);
}

#[tokio::test]
async fn an_address_a_code_or_a_relay_that_can_not_be_read_asks_nobody() {
    let peers = Arc::new(Peers {
        refuses: Mutex::new(PeerError::Busy),
        asked: Mutex::default(),
    });
    let area = PeersArea {
        peers: Some(peers.clone()),
        served: LinkingSwitch::new(true),
    };
    let ada = owner(person("ada", "acme"));
    let wrong: [Value; 3] = [
        json!({"address": "box.local", "code": CODE}),
        json!({"address": "10.0.0.2:4000", "code": "short"}),
        json!({"address": "10.0.0.2:4000", "code": CODE, "relay": "not a relay"}),
    ];
    for params in wrong {
        let refused = ask::<PeerGatewaysAdd>(&area, &ada, params)
            .await
            .unwrap_err();
        assert_eq!(refused, nothing("invalid_request"));
    }
    let relay = json!({"peerKey": key(), "relay": "not a relay"});
    let refused = ask::<PeerGatewaysSetRelay>(&area, &ada, relay)
        .await
        .unwrap_err();
    assert_eq!(refused, nothing("invalid_request"));
    assert!(peers.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_gateway_that_links_no_gateways_says_so() {
    let area = PeersArea {
        peers: None,
        served: LinkingSwitch::new(true),
    };
    let ada = owner(person("ada", "acme"));
    let list = ask::<PeerGatewaysList>(&area, &ada, json!({}))
        .await
        .unwrap_err();
    assert_eq!(list, nothing("not_supported"));
    let forget = ask::<PeerGatewaysRemove>(&area, &ada, json!({"peerKey": key()})).await;
    assert_eq!(forget.unwrap_err(), nothing("not_supported"));
}
