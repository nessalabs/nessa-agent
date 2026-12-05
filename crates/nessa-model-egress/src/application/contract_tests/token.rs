use std::sync::Arc;

use nessa_agent_launch::protocol::{
    OriginKind, Payer, PayerKind, TokenRefusal, TurnAccounts, TurnTokenClaims,
};
use nessa_agent_launch::spec::EgressProvider;
use nessa_deployment::{Epoch, LeaseTerm};

use super::incarnation;
use crate::application::{TurnTokenMint, TurnTokenVerifier};

pub const DEPLOYMENT: &str = "dep-acme";
pub const PEER: &str = "sbx-01-0a0a0a0a-g1.sandboxes.dep-acme.nessa.internal";
pub const NOW: u64 = 1_764_979_200_000;

pub fn claims() -> TurnTokenClaims {
    TurnTokenClaims {
        deployment: DEPLOYMENT.into(),
        org: "org_acme".into(),
        conversation: "conv_1".into(),
        turn: "turn_1".into(),
        store_incarnation: incarnation(1).to_string(),
        run_epoch: 2,
        initiator: "user_alice".into(),
        origin_kind: OriginKind::Person,
        owning_group: "grp_red".into(),
        payer: Payer {
            kind: PayerKind::Team,
            group: "grp_red".into(),
            fallback: false,
        },
        accounts: TurnAccounts {
            organization: "org_acme".into(),
            team: Some("grp_red".into()),
            person: "user_alice".into(),
        },
        provider: EgressProvider::Anthropic,
        workload: PEER.into(),
        exp: NOW + 5_000,
    }
}

pub fn cached(store: u8, epoch: u64) -> LeaseTerm {
    LeaseTerm {
        store: incarnation(store),
        epoch: Epoch::new(epoch).unwrap(),
    }
}

pub fn verifier_suite(
    mint: Arc<dyn TurnTokenMint>,
    other: Arc<dyn TurnTokenMint>,
    verifier: Arc<dyn TurnTokenVerifier>,
) {
    let good = mint.mint(&claims()).unwrap();
    assert_eq!(
        verifier.verify(&good, PEER, NOW, &cached(1, 2)).unwrap(),
        claims()
    );
    assert_eq!(
        verifier.verify(&good, PEER, NOW, &cached(1, 1)).unwrap(),
        claims()
    );
    let refused = |token: &str, peer: &str, now: u64, term: LeaseTerm| {
        verifier.verify(token, peer, now, &term).unwrap_err()
    };
    assert_eq!(
        refused("nt1.e30", PEER, NOW, cached(1, 2)),
        TokenRefusal::Malformed
    );
    assert_eq!(
        refused("nt2.e30.AA", PEER, NOW, cached(1, 2)),
        TokenRefusal::Malformed
    );
    assert_eq!(
        refused(&other.mint(&claims()).unwrap(), PEER, NOW, cached(1, 2)),
        TokenRefusal::BadSignature
    );
    let mut tampered: Vec<&str> = good.split('.').collect();
    let forged = other
        .mint(&TurnTokenClaims {
            run_epoch: 9,
            ..claims()
        })
        .unwrap();
    let forged_body = forged.split('.').nth(1).unwrap().to_owned();
    tampered[1] = &forged_body;
    assert_eq!(
        refused(&tampered.join("."), PEER, NOW, cached(1, 2)),
        TokenRefusal::BadSignature
    );
    assert_eq!(
        refused(&good, PEER, NOW + 5_000, cached(1, 2)),
        TokenRefusal::Expired
    );
    let foreign = mint
        .mint(&TurnTokenClaims {
            deployment: "dep-other".into(),
            ..claims()
        })
        .unwrap();
    assert_eq!(
        refused(&foreign, PEER, NOW, cached(1, 2)),
        TokenRefusal::ForeignDeployment
    );
    let mismatched_name = mint
        .mint(&TurnTokenClaims {
            workload: "sbx-01-0a0a0a0a-g1.sandboxes.dep-other.nessa.internal".into(),
            ..claims()
        })
        .unwrap();
    assert_eq!(
        refused(&mismatched_name, PEER, NOW, cached(1, 2)),
        TokenRefusal::ForeignDeployment
    );
    assert_eq!(
        refused(
            &good,
            "sbx-02-0a0a0a0a-g1.sandboxes.dep-acme.nessa.internal",
            NOW,
            cached(1, 2)
        ),
        TokenRefusal::WorkloadMismatch
    );
    assert_eq!(
        refused(&good, PEER, NOW, cached(2, 2)),
        TokenRefusal::IncarnationMismatch
    );
    assert_eq!(
        refused(&good, PEER, NOW, cached(1, 3)),
        TokenRefusal::StaleEpoch
    );
}
