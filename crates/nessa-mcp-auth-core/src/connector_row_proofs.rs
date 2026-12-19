use crate::connector_row::{
    ConnectorGrantCore, ConnectorRowCore, CredentialState, RefreshClaim, RefreshOutcomeCore,
};
use crate::token_material::TokenMaterialCore;

fn symbolic_grant() -> ConnectorGrantCore<u8> {
    ConnectorGrantCore {
        resource: kani::any(),
        issuer: kani::any(),
        token_endpoint: kani::any(),
        revocation_endpoint: kani::any(),
        client_id: kani::any(),
        account: kani::any(),
    }
}

fn symbolic_material() -> TokenMaterialCore<u8> {
    TokenMaterialCore {
        access_token: kani::any(),
        refresh_token: kani::any(),
        generation: kani::any(),
    }
}

fn symbolic_row() -> ConnectorRowCore<u8> {
    ConnectorRowCore {
        grant: if kani::any() {
            Some(symbolic_grant())
        } else {
            None
        },
        material: if kani::any() {
            Some(symbolic_material())
        } else {
            None
        },
        expires_at_ms: kani::any(),
        claim: kani::any(),
        state: kani::any(),
        floor: kani::any(),
    }
}

#[kani::proof]
fn proof_connector_row_usable_overflow_free_expiry() {
    let row = symbolic_row();
    let now_ms: u64 = kani::any();
    let skew_ms: u64 = kani::any();

    let usable = row.usable(now_ms, skew_ms);

    if usable {
        assert_eq!(row.state, CredentialState::Ready);
        assert!(row.claim.is_none());
        assert!(row.material.is_some());
        if let Some(expires) = row.expires_at_ms {
            assert!(now_ms.saturating_add(skew_ms) < expires);
            assert!(now_ms < expires);
        }
    }

    if let Some(expires) = row.expires_at_ms {
        if now_ms >= expires || now_ms.saturating_add(skew_ms) >= expires {
            assert!(!usable);
        }
    }

    kani::cover!(usable && row.expires_at_ms.is_some());
    kani::cover!(usable && row.expires_at_ms.is_none());
    kani::cover!(!usable && now_ms == u64::MAX && row.expires_at_ms.is_some());
    kani::cover!(
        !usable
            && row.state == CredentialState::Ready
            && row.claim.is_none()
            && row.material.is_some()
            && row.expires_at_ms.is_some()
            && now_ms.checked_add(skew_ms).is_none()
    );
}

#[kani::proof]
fn proof_connector_row_generation_monotonic_and_claim_bound() {
    let prev = symbolic_row();
    let prev_issued = prev.issued();

    let consented = ConnectorRowCore::consented(
        Some(&prev),
        symbolic_grant(),
        kani::any(),
        kani::any(),
        kani::any(),
    );
    assert!(consented.issued() >= prev_issued);
    if prev_issued < u64::MAX {
        assert_eq!(consented.generation(), Some(prev_issued + 1));
    } else {
        assert_eq!(consented.generation(), Some(u64::MAX));
    }

    let epoch: u64 = kani::any();
    let claimed = consented.claim(epoch);
    let foreign_claim: RefreshClaim = kani::any();

    if let Some(claimed_row) = claimed {
        let active_claim = claimed_row.claim.unwrap();
        assert_eq!(active_claim.epoch, epoch);
        assert_eq!(active_claim.generation, consented.generation().unwrap());
        // Cannot claim twice while a claim is active.
        assert!(claimed_row.claim(epoch).is_none());

        // Foreign claim cannot publish.
        if foreign_claim != active_claim {
            let rejected = claimed_row.publish(
                foreign_claim,
                RefreshOutcomeCore::Rotated {
                    access_token: kani::any(),
                    refresh_token: kani::any(),
                    expires_at_ms: kani::any(),
                },
            );
            assert!(rejected.is_none());
        }

        // Valid claim rotated advances generation strictly or refuses at u64::MAX.
        let rotated = claimed_row.publish(
            active_claim,
            RefreshOutcomeCore::Rotated {
                access_token: kani::any(),
                refresh_token: kani::any(),
                expires_at_ms: kani::any(),
            },
        );
        if active_claim.generation < u64::MAX {
            let next = rotated.unwrap();
            assert_eq!(next.generation(), Some(active_claim.generation + 1));
            assert!(next.claim.is_none());
            assert_eq!(next.state, CredentialState::Ready);
        } else {
            assert!(rotated.is_none());
        }

        kani::cover!(active_claim.generation < u64::MAX);
        kani::cover!(active_claim.generation == u64::MAX);
        kani::cover!(foreign_claim != active_claim);
    } else {
        assert!(consented.material.as_ref().unwrap().refresh_token.is_none());
        kani::cover!(true);
    }
}
