use std::{num::NonZeroUsize, sync::Arc};

use nessa_deployment_core::Epoch;

use super::{
    rotating_signer_key, signer, signer_key, signer_public_key, wrap::bound, DataKey,
    DeploymentSigner, KeyWrap, KeyWraps, Rotated, RotatingSigner, RotationEvidence, RotationPolicy,
    SealedRows, SecretError, SecretReader, SecretStore, SignerError, SignerPublic, SigningDomain,
    WrapContext, WrapError,
};
use crate::domain::{
    ScopeClass, SecretApplied, SecretBody, SecretRef, SecretRevision, SecretScope,
};

pub trait StoreHarness {
    fn open(&self, epoch: Epoch) -> (SecretStore, Arc<dyn SealedRows>);

    fn reader(&self) -> SecretReader;
}

const DOMAIN: SigningDomain = SigningDomain::new(b"nessa-contract/v1");
const OTHER_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-contract-other/v1");
const SHORT_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-contract/short");
const LONG_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-contract/short-long");

fn at(scope: SecretScope, subject: &str) -> SecretRef {
    SecretRef::new(scope, subject).expect("a contract subject")
}

fn applied(answer: Result<SecretApplied, SecretError>) -> SecretRevision {
    match answer.expect("the store answers") {
        SecretApplied::Applied(revision) => revision,
        other => panic!("expected the write to land, got {other:?}"),
    }
}

fn read(store: &SecretStore, place: &SecretRef) -> Option<(SecretRevision, Vec<u8>)> {
    store
        .load(place)
        .expect("reads")
        .map(|stored| (stored.revision, stored.body.expose().to_vec()))
}

pub fn key_wrap_contract(org: Arc<dyn KeyWrap>, cell: Arc<dyn KeyWrap>) {
    assert_eq!(org.class(), ScopeClass::Org);
    assert_eq!(cell.class(), ScopeClass::Cell);
    let key = DataKey::generate().expect("a data key");
    for scope in SecretScope::ALL {
        let place = at(scope, "contract:wrap");
        let context = WrapContext::new("principal-1", &place);
        let (owner, other) = match scope.class() {
            ScopeClass::Org => (&org, &cell),
            ScopeClass::Cell => (&cell, &org),
        };
        let wrapped = owner.wrap(&context, &key).expect("its own class wraps");
        assert!(!wrapped
            .windows(key.expose().len())
            .any(|window| window == key.expose()));
        assert_eq!(
            owner.unwrap(&context, &wrapped).expect("unwraps").expose(),
            key.expose()
        );
        assert!(matches!(
            other.wrap(&context, &key),
            Err(WrapError::WrongClass { .. })
        ));
        assert!(matches!(
            other.unwrap(&context, &wrapped),
            Err(WrapError::WrongClass { .. })
        ));
        let subject = at(scope, "contract:other");
        assert!(
            owner
                .unwrap(&WrapContext::new("principal-1", &subject), &wrapped)
                .is_err(),
            "{scope}: a wrap opened under another subject"
        );
        assert!(
            owner
                .unwrap(&WrapContext::new("principal-2", &place), &wrapped)
                .is_err(),
            "{scope}: a wrap opened under another principal"
        );
        for moved in SecretScope::ALL
            .into_iter()
            .filter(|moved| *moved != scope && moved.class() == scope.class())
        {
            let moved = at(moved, "contract:wrap");
            assert!(
                owner
                    .unwrap(&WrapContext::new("principal-1", &moved), &wrapped)
                    .is_err(),
                "{scope}: a wrap opened under {moved}"
            );
        }
        for index in 0..wrapped.len() {
            let mut damaged = wrapped.clone();
            damaged[index] ^= 1;
            assert!(
                owner
                    .unwrap(&context, &damaged)
                    .map(|opened| opened.expose() != key.expose())
                    .unwrap_or(true),
                "{scope}: a wrap damaged at byte {index} opened to the key"
            );
        }
    }
    assert!(KeyWraps::new("org-1", Arc::clone(&cell), "cell-1", Arc::clone(&org)).is_err());
    assert!(KeyWraps::new("org-1", org, "cell-1", cell).is_ok());
}

pub fn secret_store_contract(harness: &dyn StoreHarness) {
    let token = at(SecretScope::Org, "connector:contract");
    assert!(
        harness.reader().load(&token).expect("reads").is_none(),
        "a reader of a store no leader has opened finds no row"
    );
    assert_eq!(
        SignerPublic::read(&harness.reader()).err(),
        Some(SignerError::Missing)
    );

    let first_epoch = Epoch::new(3).expect("an epoch");
    let (first, rows) = harness.open(first_epoch);

    assert!(read(&first, &token).is_none());
    assert_eq!(
        first
            .remove(first_epoch, &token, SecretRevision::new(7))
            .expect("answers"),
        SecretApplied::Stale(SecretRevision::ABSENT)
    );
    assert_eq!(
        first
            .remove(first_epoch, &token, SecretRevision::ABSENT)
            .expect("answers"),
        SecretApplied::Applied(SecretRevision::ABSENT)
    );
    let one = applied(first.apply(
        first_epoch,
        &token,
        SecretRevision::ABSENT,
        &SecretBody::new(b"first"),
    ));
    assert!(one > SecretRevision::ABSENT);
    assert_eq!(read(&first, &token), Some((one, b"first".to_vec())));
    assert_eq!(
        first
            .apply(
                first_epoch,
                &token,
                SecretRevision::ABSENT,
                &SecretBody::new(b"again")
            )
            .expect("answers"),
        SecretApplied::Stale(one)
    );
    let two = applied(first.apply(first_epoch, &token, one, &SecretBody::new(b"second")));
    assert!(two > one);
    assert_eq!(
        first
            .apply(first_epoch, &token, one, &SecretBody::new(b"late"))
            .expect("answers"),
        SecretApplied::Stale(two)
    );
    assert_eq!(
        first.remove(first_epoch, &token, one).expect("answers"),
        SecretApplied::Stale(two)
    );
    assert_eq!(read(&first, &token), Some((two, b"second".to_vec())));
    assert_eq!(
        first.remove(first_epoch, &token, two).expect("answers"),
        SecretApplied::Applied(SecretRevision::ABSENT)
    );
    assert!(read(&first, &token).is_none());
    assert_eq!(
        first
            .apply(first_epoch, &token, two, &SecretBody::new(b"gone"))
            .expect("answers"),
        SecretApplied::Stale(SecretRevision::ABSENT)
    );
    let three = applied(first.apply(
        first_epoch,
        &token,
        SecretRevision::ABSENT,
        &SecretBody::new(b"third"),
    ));
    assert!(
        three > two,
        "a row made again never gets an earlier revision"
    );
    assert_eq!(
        first
            .apply(first_epoch, &token, two, &SecretBody::new(b"lost"))
            .expect("answers"),
        SecretApplied::Stale(three)
    );

    let mut seen = vec![one, two, three];
    for scope in SecretScope::ALL {
        let place = at(scope, "contract:every-scope");
        let body = scope.as_str().as_bytes();
        let revision = applied(first.apply(
            first_epoch,
            &place,
            SecretRevision::ABSENT,
            &SecretBody::new(body),
        ));
        assert!(!seen.contains(&revision), "a revision was given twice");
        seen.push(revision);
        assert_eq!(read(&first, &place), Some((revision, body.to_vec())));
        let (_, sealed) = rows.load(&place).expect("reads").expect("a sealed row");
        for stored in [&sealed.ciphertext, &sealed.wrapped] {
            assert!(!stored.windows(body.len()).any(|window| window == body));
        }
    }

    for scope in SecretScope::ALL {
        let (_, sealed) = rows
            .load(&at(scope, "contract:every-scope"))
            .expect("reads")
            .expect("a sealed row");
        let elsewhere = SecretScope::ALL
            .into_iter()
            .map(|other| at(other, "contract:moved"));
        for moved in elsewhere {
            let current = rows
                .load(&moved)
                .expect("reads")
                .map_or(SecretRevision::ABSENT, |(revision, _)| revision);
            applied(rows.apply(first_epoch, &moved, current, Some(&sealed)));
            assert!(
                matches!(first.load(&moved), Err(SecretError::Wrap(_))),
                "a {scope} row copied to {moved} must not open"
            );
            let current = rows.load(&moved).expect("reads").expect("a row").0;
            applied(rows.apply(first_epoch, &moved, current, None));
        }
    }

    let reader = harness.reader();
    assert_eq!(
        reader
            .load(&token)
            .expect("a reader needs no lease")
            .expect("a row")
            .body
            .expose(),
        b"third"
    );

    for reserved in [signer_key(), signer_public_key()] {
        assert!(matches!(
            first.apply(
                first_epoch,
                &reserved,
                SecretRevision::ABSENT,
                &SecretBody::new(b"forged")
            ),
            Err(SecretError::Reserved(_))
        ));
    }
    let signer = DeploymentSigner::ensure(&first, first_epoch).expect("the first signer");
    let again = DeploymentSigner::ensure(&first, first_epoch).expect("the same signer");
    assert_eq!(signer.public(), again.public());
    assert!(
        matches!(reader.load(&signer_key()), Err(SecretError::Reserved(_)))
            && matches!(first.load(&signer_key()), Err(SecretError::Reserved(_))),
        "no caller is handed the private signing key"
    );
    let checker = SignerPublic::read(&reader).expect("a reader checks signatures");
    assert_eq!(checker, signer.public());
    let signature = signer.sign(DOMAIN, b"body");
    assert!(checker.verify(DOMAIN, b"body", &signature));
    assert!(!checker.verify(DOMAIN, b"other", &signature));
    assert!(!checker.verify(OTHER_DOMAIN, b"body", &signature));
    let split = signer.sign(SHORT_DOMAIN, b"-longbody");
    assert!(checker.verify(SHORT_DOMAIN, b"-longbody", &split));
    assert!(
        !checker.verify(LONG_DOMAIN, b"body", &split),
        "a domain that another one starts with must not share its signatures"
    );
    for reserved in [signer_key(), signer_public_key()] {
        let current = rows.load(&reserved).expect("reads").expect("a row").0;
        assert!(matches!(
            first.remove(first_epoch, &reserved, current),
            Err(SecretError::Reserved(_))
        ));
        assert!(matches!(
            first.apply(first_epoch, &reserved, current, &SecretBody::new(b"forged")),
            Err(SecretError::Reserved(_))
        ));
    }

    let public = signer_public_key();
    let (revision, _) = rows.load(&public).expect("reads").expect("a row");
    let (_, other) = rows
        .load(&at(SecretScope::Deployment, "contract:every-scope"))
        .expect("reads")
        .expect("a row");
    let swapped = applied(rows.apply(first_epoch, &public, revision, Some(&other)));
    assert!(
        SignerPublic::read(&reader).is_err(),
        "a public key row swapped in the database must not pass"
    );
    let mended = DeploymentSigner::ensure(&first, first_epoch).expect("the same signer");
    assert_eq!(mended.public(), signer.public());
    assert_eq!(
        SignerPublic::read(&reader).expect("a mended row"),
        signer.public()
    );
    let published = rows.load(&public).expect("reads").expect("a row").0;
    assert!(published > swapped);
    applied(rows.apply(first_epoch, &public, published, None));
    assert_eq!(
        SignerPublic::read(&reader).err(),
        Some(SignerError::Missing)
    );
    let repaired = DeploymentSigner::ensure(&first, first_epoch).expect("the same signer");
    assert_eq!(repaired.public(), signer.public());
    assert_eq!(
        SignerPublic::read(&reader).expect("published again"),
        checker
    );

    let second_epoch = first_epoch.next().expect("an epoch");
    let (second, _) = harness.open(second_epoch);
    assert_eq!(
        first
            .apply(first_epoch, &token, three, &SecretBody::new(b"zombie"))
            .expect("answers"),
        SecretApplied::Deposed
    );
    assert_eq!(
        first.remove(first_epoch, &token, three).expect("answers"),
        SecretApplied::Deposed
    );
    assert_eq!(
        first
            .apply(first_epoch, &token, two, &SecretBody::new(b"zombie"))
            .expect("answers"),
        SecretApplied::Deposed,
        "a deposed writer is told so before it is told it is stale"
    );
    assert_eq!(read(&first, &token), Some((three, b"third".to_vec())));
    let successor = DeploymentSigner::ensure(&second, second_epoch).expect("the successor");
    assert_eq!(successor.public(), signer.public());
    assert!(checker.verify(DOMAIN, b"body", &successor.sign(DOMAIN, b"body")));
    applied(second.apply(second_epoch, &token, three, &SecretBody::new(b"fourth")));
}

pub fn signer_race_contract(harness: &dyn StoreHarness) {
    let epoch = Epoch::new(5).expect("an epoch");
    let (store, _) = harness.open(epoch);
    assert_eq!(
        SignerPublic::read(&harness.reader()).err(),
        Some(SignerError::Missing)
    );
    let signers: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| DeploymentSigner::ensure(&store, epoch).expect("a signer")))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("the thread ends"))
            .collect()
    });
    let stored = SignerPublic::read(&harness.reader()).expect("a stored key");
    for signer in &signers {
        assert_eq!(signer.public(), stored);
    }
}

pub fn writer_race_contract(harness: &dyn StoreHarness) {
    let epoch = Epoch::new(7).expect("an epoch");
    let stores: Vec<_> = (0..6u8).map(|_| harness.open(epoch).0).collect();
    let place = at(SecretScope::Org, "contract:race");
    let mut expected = SecretRevision::ABSENT;
    for round in 0..6u8 {
        let answers: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = stores
                .iter()
                .zip(0u8..)
                .map(|(store, writer)| {
                    let place = &place;
                    scope.spawn(move || {
                        store
                            .apply(epoch, place, expected, &SecretBody::new(&[round, writer]))
                            .expect("answers")
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("the thread ends"))
                .collect()
        });
        let landed: Vec<_> = answers
            .iter()
            .filter_map(|answer| match answer {
                SecretApplied::Applied(revision) => Some(*revision),
                _ => None,
            })
            .collect();
        assert_eq!(landed.len(), 1, "round {round}: {answers:?}");
        for answer in &answers {
            assert!(
                matches!(answer, SecretApplied::Applied(_))
                    || *answer == SecretApplied::Stale(landed[0]),
                "round {round}: {answers:?}"
            );
        }
        assert!(landed[0] > expected);
        expected = landed[0];
    }
}

const ROTATION_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-contract-rotation/v1");
const POLICY: RotationPolicy = RotationPolicy {
    domain: ROTATION_DOMAIN,
    body: rotation_body,
    kept: NonZeroUsize::new(2).expect("two rotations are kept"),
};

fn rotation_body(from: &SignerPublic, to: &SignerPublic) -> Vec<u8> {
    [from.bytes(), to.bytes()].concat()
}

fn rotated(signer: &RotatingSigner, epoch: Epoch) -> RotationEvidence {
    let from = signer.keyring().expect("a keyring").public();
    match signer.rotate(epoch, &from).expect("the store answers") {
        Rotated::Rotated(evidence) => evidence,
        Rotated::Moved => panic!("nobody else rotated"),
    }
}

pub fn rotating_signer_contract(harness: &dyn StoreHarness) {
    let epoch = Epoch::new(5).expect("an epoch");
    let (store, _) = harness.open(epoch);
    let place = rotating_signer_key();
    let signers: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let store = store.clone();
                scope.spawn(move || RotatingSigner::ensure(store, epoch, POLICY).expect("a signer"))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("the thread ends"))
            .collect()
    });
    let first = signers[0].keyring().expect("a keyring").public();
    for signer in &signers {
        assert_eq!(signer.keyring().expect("a keyring").public(), first);
    }
    assert!(matches!(
        harness.reader().load(&place),
        Err(SecretError::Reserved(_))
    ));
    assert!(matches!(store.load(&place), Err(SecretError::Reserved(_))));
    assert!(matches!(
        store.apply(
            epoch,
            &place,
            SecretRevision::ABSENT,
            &SecretBody::new(b"key")
        ),
        Err(SecretError::Reserved(_))
    ));
    assert!(matches!(
        store.remove(epoch, &place, SecretRevision::ABSENT),
        Err(SecretError::Reserved(_))
    ));

    let signer = &signers[0];
    let evidence = rotated(signer, epoch);
    assert_eq!((evidence.epoch, &evidence.from), (epoch, &first));
    assert!(evidence.before.get() < evidence.after.get());
    let keyring = signers[1].keyring().expect("a keyring");
    assert_eq!(keyring.public(), evidence.to);
    let [rotation] = keyring.rotations() else {
        panic!("one rotation is kept");
    };
    assert_eq!((&rotation.from, &rotation.to), (&first, &evidence.to));
    assert!(first.verify(
        ROTATION_DOMAIN,
        &rotation_body(&first, &evidence.to),
        &rotation.signature
    ));
    assert!(!first.verify(
        DOMAIN,
        &rotation_body(&first, &evidence.to),
        &rotation.signature
    ));
    let signature = keyring.sign(DOMAIN, b"body");
    assert!(evidence.to.verify(DOMAIN, b"body", &signature));
    assert!(!first.verify(DOMAIN, b"body", &signature));

    assert_eq!(
        signer.rotate(epoch, &first).expect("the store answers"),
        Rotated::Moved
    );

    let second = rotated(signer, epoch);
    let third = rotated(signer, epoch);
    let keyring = signer.keyring().expect("a keyring");
    let kept: Vec<_> = keyring
        .rotations()
        .iter()
        .map(|rotation| (rotation.from.clone(), rotation.to.clone()))
        .collect();
    assert_eq!(
        kept,
        [
            (second.from, second.to.clone()),
            (second.to, third.to.clone())
        ]
    );
    assert_eq!(keyring.public(), third.to);

    let racing: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = signers
            .iter()
            .map(|signer| {
                let from = &third.to;
                scope.spawn(move || signer.rotate(epoch, from).expect("the store answers"))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("the thread ends"))
            .collect()
    });
    assert_eq!(
        racing
            .iter()
            .filter(|answer| matches!(answer, Rotated::Rotated(_)))
            .count(),
        1
    );

    let newest = signer.keyring().expect("a keyring").public();
    let later = epoch.next().expect("a newer epoch");
    let (store, _) = harness.open(later);
    assert_eq!(signer.rotate(epoch, &newest), Err(SignerError::Deposed));
    assert_eq!(signer.keyring().expect("a keyring").public(), newest);

    let pkcs8 = signer::made().expect("a key");
    let held = SignerPublic::from_bytes(
        ring::signature::KeyPair::public_key(
            &ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.expose()).expect("a key"),
        )
        .as_ref(),
    )
    .expect("a public key");
    let zero = [0u8; 64];
    let (a, b, c) = (first.bytes(), newest.bytes(), held.bytes());
    let cases: [(Vec<&[u8]>, &str); 5] = [
        (
            vec![a, c, &zero],
            "a kept rotation's signature does not check",
        ),
        (
            vec![a, b, &zero],
            "the kept rotations do not end at the current key",
        ),
        (
            vec![a, c, &zero[..63]],
            "a kept rotation's signature has the wrong length",
        ),
        (
            vec![a, b, &zero, b, a, &zero, a, c, &zero],
            "the keyring keeps more rotations than its policy",
        ),
        (
            vec![a, b, &zero, a, c, &zero],
            "the kept rotations are not one chain",
        ),
    ];
    for (rotations, why) in cases {
        let mut fields = vec![pkcs8.expose()];
        fields.extend(rotations);
        let revision = store.revision(&place).expect("the store answers");
        applied(store.create_or_replace(
            later,
            &place,
            revision,
            &SecretBody::new(&bound(&fields)),
        ));
        assert_eq!(
            signer.keyring().err(),
            Some(SignerError::Damaged(why.into())),
            "{why}"
        );
    }
}
