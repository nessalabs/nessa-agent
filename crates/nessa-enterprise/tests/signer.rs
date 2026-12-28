mod common;

use common::*;
use nessa_deployment_core::Epoch;
use nessa_enterprise::application::Answer;
use nessa_enterprise::application::{EnterpriseSigner, SignedView};
use nessa_enterprise::domain::AuthorityRotation;
use nessa_enterprise::domain::{
    view_for, Dropped, EnterpriseView, PinnedKeys, Revision, ViewApplied, DEFAULT_MAX_AGE_MS,
    MAX_KEPT_ROTATIONS,
};
use nessa_enterprise::infrastructure::signer::{receive, AuthoritySigner};
use nessa_enterprise::infrastructure::wire::{decode_response, encode_response, Response};
use nessa_secrets::application::{
    rotating_signer_key, KeyWraps, SealedReads, SealedRow, SealedRows, SecretError, SecretStore,
    SignerError,
};
use nessa_secrets::infrastructure::{MemoryKeyWrap, MemorySealedRows};
use nessa_secrets::{ScopeClass, SecretApplied, SecretRef, SecretRevision};
use std::sync::{Arc, Mutex};

fn epoch(value: u64) -> Epoch {
    Epoch::new(value).unwrap()
}

fn wraps() -> KeyWraps {
    KeyWraps::new(
        "org-1",
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Org).unwrap()),
        "cell-1",
        Arc::new(MemoryKeyWrap::generate(ScopeClass::Cell).unwrap()),
    )
    .unwrap()
}

struct Vault {
    rows: MemorySealedRows,
    wraps: KeyWraps,
}

impl Vault {
    fn new() -> Self {
        let rows = MemorySealedRows::new();
        rows.raise(epoch(1));
        Self {
            rows,
            wraps: wraps(),
        }
    }

    fn store(&self) -> SecretStore {
        SecretStore::new(Arc::new(self.rows.clone()), self.wraps.clone())
    }

    fn signer(&self) -> AuthoritySigner {
        AuthoritySigner::ensure(self.store(), epoch(1)).unwrap()
    }

    fn copy(&self) -> Vault {
        let copy = Vault {
            rows: MemorySealedRows::new(),
            wraps: self.wraps.clone(),
        };
        copy.rows.raise(epoch(1));
        let (_, row) = self.rows.load(&rotating_signer_key()).unwrap().unwrap();
        copy.rows
            .apply(
                epoch(1),
                &rotating_signer_key(),
                SecretRevision::ABSENT,
                Some(&row),
            )
            .unwrap();
        copy
    }
}

type Interleaved = Box<dyn FnOnce() + Send>;

struct Racing {
    rows: MemorySealedRows,
    before_write: Mutex<Option<Interleaved>>,
}

impl SealedReads for Racing {
    fn load(&self, at: &SecretRef) -> Result<Option<(SecretRevision, SealedRow)>, SecretError> {
        self.rows.load(at)
    }
}

impl SealedRows for Racing {
    fn apply(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
        row: Option<&SealedRow>,
    ) -> Result<SecretApplied, SecretError> {
        let interleaved = self.before_write.lock().unwrap().take();
        if let Some(interleaved) = interleaved {
            interleaved();
        }
        self.rows.apply(epoch, at, expected, row)
    }

    fn reads(self: Arc<Self>) -> Arc<dyn SealedReads> {
        self
    }
}

fn view(revision: u64, issued_at_ms: u64) -> EnterpriseView {
    let record = of_one("solo-o1", &org("o1"), 1);
    let mut parts = view_for(&record, &org("o1"), issued_at_ms, DEFAULT_MAX_AGE_MS)
        .unwrap()
        .into_parts();
    parts.revision = Revision::new(revision).unwrap();
    EnterpriseView::new(parts)
}

fn pinned(signer: &AuthoritySigner) -> PinnedKeys {
    PinnedKeys::new(enterprise("solo-o1"), org("o1"), [signer.key().unwrap()])
}

fn rotate(signer: &AuthoritySigner) -> nessa_auth_pairing::domain::pairing::DeviceKey {
    let from = signer.key().unwrap();
    let rotated = signer
        .rotate(epoch(1), &from)
        .unwrap()
        .expect("nobody else rotated");
    assert_eq!((rotated.epoch, rotated.rotation.from), (epoch(1), from));
    assert!(rotated.before < rotated.after);
    rotated.rotation.to
}

fn applied(received: &ViewApplied) -> bool {
    matches!(received, ViewApplied::Applied(_))
}

#[test]
fn spec_entorg_014_signed_view_applies() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    let signed = signer.sign_view(view(1, 10)).unwrap();
    let received = receive(None, &signed, &pins);
    assert!(applied(&received.view));
    assert_eq!(received.pinned, pins);
}

#[test]
fn spec_entorg_014_altered_view_dropped() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    let signed = signer.sign_view(view(1, 10)).unwrap();
    let altered = SignedView {
        view: Box::new(view(2, 10)),
        ..signed.clone()
    };
    assert_eq!(
        receive(None, &altered, &pins).view,
        ViewApplied::Dropped(Dropped::UnknownKey)
    );
    let mut flipped = signed;
    flipped.signature[0] ^= 1;
    assert_eq!(
        receive(None, &flipped, &pins).view,
        ViewApplied::Dropped(Dropped::UnknownKey)
    );
}

#[test]
fn spec_entorg_014_unpinned_key_dropped() {
    let signer = Vault::new().signer();
    let stranger = Vault::new().signer();
    let signed = stranger.sign_view(view(1, 10)).unwrap();
    let received = receive(None, &signed, &pinned(&signer));
    assert_eq!(received.view, ViewApplied::Dropped(Dropped::UnknownKey));
}

#[test]
fn spec_entorg_014_rotation_followed() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    rotate(&signer);
    let newest = rotate(&signer);
    let signed = signer.sign_view(view(1, 10)).unwrap();
    assert_eq!(signed.rotations.len(), 2);
    let received = receive(None, &signed, &pins);
    assert!(applied(&received.view));
    assert_eq!(
        received.pinned.keys().cloned().collect::<Vec<_>>(),
        [newest]
    );
}

#[test]
fn spec_entorg_014_dropped_key_refused() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    let old = vault.copy();
    let old_signer = old.signer();
    rotate(&signer);
    let held = receive(None, &signer.sign_view(view(1, 10)).unwrap(), &pins);
    assert!(applied(&held.view));

    let forged_view = old_signer.sign_view(view(2, 20)).unwrap();
    let after_view = receive(None, &forged_view, &held.pinned);
    assert_eq!(after_view.view, ViewApplied::Dropped(Dropped::UnknownKey));
    assert_eq!(after_view.pinned, held.pinned);

    rotate(&old_signer);
    let forged_rotation = old_signer.sign_view(view(2, 20)).unwrap();
    let after_rotation = receive(None, &forged_rotation, &held.pinned);
    assert_eq!(after_rotation.pinned, held.pinned);
    assert!(after_rotation.rotated.is_empty());
    assert_eq!(
        after_rotation.view,
        ViewApplied::Dropped(Dropped::UnknownKey)
    );
}

#[test]
fn spec_entorg_014_stale_view_after_rotation() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    let before = signer.sign_view(view(1, 10)).unwrap();
    rotate(&signer);
    let middle = signer.sign_view(view(2, 20)).unwrap();
    rotate(&signer);
    let newest = signer.sign_view(view(3, 30)).unwrap();
    let held = receive(None, &newest, &pins);
    assert!(applied(&held.view));
    assert_eq!(held.pinned.dropped().count(), 2);
    for late in [&before, &middle] {
        let received = receive(None, late, &held.pinned);
        assert_eq!(received.view, ViewApplied::Dropped(Dropped::UnknownKey));
        assert_eq!(received.pinned, held.pinned);
    }
}

#[test]
fn spec_entorg_014_replayed_rotation_changes_nothing() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    rotate(&signer);
    let first = signer.sign_view(view(1, 10)).unwrap();
    rotate(&signer);
    let second = signer.sign_view(view(2, 20)).unwrap();
    let held = receive(None, &second, &pins);
    let replay = SignedView {
        rotations: first.rotations.clone(),
        ..second
    };
    assert_eq!(receive(None, &replay, &held.pinned).pinned, held.pinned);
}

#[test]
fn a_rotation_from_a_key_already_replaced_is_moved() {
    let vault = Vault::new();
    let one = vault.signer();
    let two = vault.signer();
    let from = one.key().unwrap();
    assert_eq!(two.key().unwrap(), from);
    let next = one
        .rotate(epoch(1), &from)
        .unwrap()
        .expect("the first rotation wins")
        .rotation
        .to;
    assert_eq!(two.rotate(epoch(1), &from).unwrap(), None);
    assert_eq!(two.key().unwrap(), next);
    let signed = two.sign_view(view(1, 10)).unwrap();
    assert_eq!(signed.rotations.len(), 1);
}

#[test]
fn spec_entorg_014_rotation_race_once() {
    let vault = Vault::new();
    let two = Arc::new(vault.signer());
    let from = two.key().unwrap();
    let racing = Arc::new(Racing {
        rows: vault.rows.clone(),
        before_write: Mutex::new(None),
    });
    let one = AuthoritySigner::ensure(
        SecretStore::new(
            Arc::clone(&racing) as Arc<dyn SealedRows>,
            vault.wraps.clone(),
        ),
        epoch(1),
    )
    .unwrap();
    let winner = Arc::new(Mutex::new(None));
    let (two_rotates, won) = (Arc::clone(&two), Arc::clone(&winner));
    *racing.before_write.lock().unwrap() = Some(Box::new(move || {
        *won.lock().unwrap() = Some(rotate(&two_rotates));
    }));
    assert_eq!(one.rotate(epoch(1), &from).unwrap(), None);
    let next = (*winner.lock().unwrap()).unwrap();
    assert_eq!(one.key().unwrap(), next);
    assert_eq!(one.sign_view(view(1, 10)).unwrap().rotations.len(), 1);
}

#[test]
fn spec_entorg_014_deposed_rotation_refused() {
    let vault = Vault::new();
    let signer = vault.signer();
    let from = signer.key().unwrap();
    vault.rows.raise(epoch(2));
    assert_eq!(signer.rotate(epoch(1), &from), Err(SignerError::Deposed));
    assert_eq!(signer.key().unwrap(), from);
}

#[test]
fn spec_entorg_014_kept_rotations_bounded() {
    let vault = Vault::new();
    let signer = vault.signer();
    for _ in 0..2 {
        rotate(&signer);
    }
    let lagging = pinned(&signer);
    for _ in 0..MAX_KEPT_ROTATIONS {
        rotate(&signer);
    }
    let signed = signer.sign_view(view(1, 10)).unwrap();
    assert_eq!(signed.rotations.len(), MAX_KEPT_ROTATIONS);
    let received = receive(None, &signed, &lagging);
    assert!(applied(&received.view));
    assert_eq!(
        received.pinned.keys().cloned().collect::<Vec<_>>(),
        [signer.key().unwrap()]
    );
}

#[test]
fn spec_entorg_014_behind_rotations_reported() {
    let vault = Vault::new();
    let signer = vault.signer();
    let lagging = pinned(&signer);
    for _ in 0..=MAX_KEPT_ROTATIONS {
        rotate(&signer);
    }
    let signed = signer.sign_view(view(1, 10)).unwrap();
    assert_eq!(signed.rotations.len(), MAX_KEPT_ROTATIONS);
    let received = receive(None, &signed, &lagging);
    assert_eq!(
        received.view,
        ViewApplied::Dropped(Dropped::BehindRotations)
    );
    assert_eq!(received.pinned, lagging);
    assert!(received.rotated.is_empty());
}

#[test]
fn spec_entorg_014_altered_rotation_dropped() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    let first = signer.key().unwrap();
    rotate(&signer);
    let signed = signer.sign_view(view(1, 10)).unwrap();
    let stranger = Vault::new().signer().key().unwrap();
    let mut swapped = signed.clone();
    swapped.rotations[0].rotation = AuthorityRotation {
        from: first,
        to: stranger,
    };
    let mut flipped = signed;
    flipped.rotations[0].signature[0] ^= 1;
    for altered in [swapped, flipped] {
        let received = receive(None, &altered, &pins);
        assert_eq!(received.pinned, pins);
        assert!(received.rotated.is_empty());
        assert_eq!(received.view, ViewApplied::Dropped(Dropped::UnknownKey));
    }
}

#[test]
fn a_view_changed_in_any_field_is_dropped() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    let signed = signer.sign_view(view(1, 10)).unwrap();
    let changes: [fn(&mut nessa_enterprise::domain::ViewParts); 4] = [
        |parts| parts.issued_at_ms += 1,
        |parts| parts.max_age_ms += 1,
        |parts| parts.orgs.clear(),
        |parts| parts.organization = org("o2"),
    ];
    for change in changes {
        let mut parts = (*signed.view).clone().into_parts();
        change(&mut parts);
        let altered = SignedView {
            view: Box::new(EnterpriseView::new(parts)),
            ..signed.clone()
        };
        assert_eq!(
            receive(None, &altered, &pins).view,
            ViewApplied::Dropped(Dropped::UnknownKey)
        );
    }
}

#[test]
fn a_rotation_by_another_replica_reaches_the_next_signature() {
    let vault = Vault::new();
    let one = vault.signer();
    let two = vault.signer();
    let pins = pinned(&one);
    one.sign_view(view(1, 10)).unwrap();
    let next = rotate(&two);
    let signed = one.sign_view(view(2, 20)).unwrap();
    let received = receive(None, &signed, &pins);
    assert!(applied(&received.view));
    assert_eq!(received.pinned.keys().cloned().collect::<Vec<_>>(), [next]);
}

#[test]
fn ensure_keeps_the_keyring_it_finds() {
    let vault = Vault::new();
    let first = vault.signer().key().unwrap();
    assert_eq!(vault.signer().key().unwrap(), first);
}

#[test]
fn a_signed_view_crosses_the_wire_with_its_rotations() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    rotate(&signer);
    let signed = signer.sign_view(view(1, 10)).unwrap();
    let response = Response {
        id: "1".into(),
        answer: Answer::View(SignedView {
            view: signed.view.clone(),
            signature: signed.signature,
            rotations: signed.rotations.clone(),
        }),
    };
    let decoded = decode_response(&encode_response(&response).unwrap().to_string()).unwrap();
    assert_eq!(decoded, response);
    let Answer::View(signed) = decoded.answer else {
        panic!("a view answer");
    };
    let received = receive(None, &signed, &pins);
    assert!(applied(&received.view));
}

#[tokio::test]
async fn the_port_signs_off_the_async_runtime() {
    let vault = Vault::new();
    let signer = Arc::new(vault.signer());
    let pins = pinned(&signer);
    let signed = signer.sign(view(1, 10)).await.unwrap();
    assert!(applied(&receive(None, &signed, &pins).view));
    assert_eq!(signer.current_key().await.unwrap(), signer.key().unwrap());
    let rotated = rotate(&signer);
    assert_eq!(signer.current_key().await.unwrap(), rotated);
}

fn behind_view(signer: &AuthoritySigner) -> SignedView {
    for _ in 0..=MAX_KEPT_ROTATIONS {
        rotate(signer);
    }
    signer.sign_view(view(1, 10)).unwrap()
}

#[test]
fn spec_entorg_014_behind_rotations_need_every_check() {
    let vault = Vault::new();
    let signer = vault.signer();
    let lagging = pinned(&signer);
    let honest = behind_view(&signer);
    assert_eq!(
        receive(None, &honest, &lagging).view,
        ViewApplied::Dropped(Dropped::BehindRotations)
    );
    let mut flipped = honest.clone();
    flipped.rotations[3].signature[0] ^= 1;
    let mut swapped = honest.clone();
    swapped.rotations.swap(2, 3);
    let mut other_signer = honest.clone();
    other_signer.signature = Vault::new()
        .signer()
        .sign_view(view(1, 10))
        .unwrap()
        .signature;
    for altered in [flipped, swapped, other_signer] {
        let received = receive(None, &altered, &lagging);
        assert_eq!(received.view, ViewApplied::Dropped(Dropped::UnknownKey));
        assert_eq!(received.pinned, lagging);
    }
}

#[test]
fn spec_entorg_014_forged_chain_pins_nothing() {
    let vault = Vault::new();
    let signer = vault.signer();
    let pins = pinned(&signer);
    let forger = Vault::new().signer();
    rotate(&forger);
    let forged = forger.sign_view(view(9, 90)).unwrap();
    let received = receive(None, &forged, &pins);
    assert_eq!(
        received.view,
        ViewApplied::Dropped(Dropped::BehindRotations)
    );
    assert_eq!(received.pinned, pins);
    assert!(received.rotated.is_empty());
}
