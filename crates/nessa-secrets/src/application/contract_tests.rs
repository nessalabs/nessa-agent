use std::sync::Arc;

use nessa_deployment::Epoch;

use super::{
    signer_key, DataKey, DeploymentSigner, KeyWrap, KeyWraps, SealedRows, SecretError,
    SecretReader, SecretStore, SignerError, SignerPublic, WrapContext, WrapError,
};
use crate::domain::{
    ScopeClass, SecretApplied, SecretBody, SecretRef, SecretRevision, SecretScope,
};

pub trait StoreHarness {
    fn open(&self, epoch: Epoch) -> (SecretStore, Arc<dyn SealedRows>);

    fn reader(&self) -> SecretReader;

    fn public_reader(&self) -> SecretReader;
}

fn at(scope: SecretScope, subject: &str) -> SecretRef {
    SecretRef::new(scope, subject).expect("a contract subject")
}

fn applied(answer: Result<SecretApplied, SecretError>) -> SecretRevision {
    match answer.expect("the store answers") {
        SecretApplied::Applied(revision) => revision,
        other => panic!("expected the write to land, got {other:?}"),
    }
}

pub fn key_wrap_contract(org: Arc<dyn KeyWrap>, cell: Arc<dyn KeyWrap>) {
    assert_eq!(org.class(), ScopeClass::Org);
    assert_eq!(cell.class(), ScopeClass::Cell);
    let key = DataKey::generate().expect("a data key");
    for scope in SecretScope::ALL {
        let context = WrapContext {
            scope,
            subject: "contract:wrap",
        };
        let (owner, other) = match scope.class() {
            ScopeClass::Org => (&org, &cell),
            ScopeClass::Cell => (&cell, &org),
        };
        let wrapped = owner.wrap(&context, &key).expect("its own class wraps");
        assert_ne!(wrapped.as_slice(), key.expose().as_slice());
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
        let moved = WrapContext {
            scope,
            subject: "contract:other",
        };
        assert!(owner.unwrap(&moved, &wrapped).is_err());
        let mut damaged = wrapped.clone();
        let last = damaged.len() - 1;
        damaged[last] ^= 1;
        assert!(owner.unwrap(&context, &damaged).is_err());
    }
    assert!(KeyWraps::new(Arc::clone(&cell), Arc::clone(&org)).is_err());
    assert!(KeyWraps::new(org, cell).is_ok());
}

pub fn secret_store_contract(harness: &dyn StoreHarness) {
    let first_epoch = Epoch::new(3).expect("an epoch");
    let (first, rows) = harness.open(first_epoch);

    let token = at(SecretScope::Org, "connector:contract");
    assert_eq!(first.load(&token).expect("reads"), None);
    assert_eq!(
        first
            .remove(first_epoch, &token, SecretRevision::new(7))
            .expect("answers"),
        SecretApplied::Stale(SecretRevision::ABSENT)
    );
    let one = applied(first.apply(
        first_epoch,
        &token,
        SecretRevision::ABSENT,
        &SecretBody::with_public(b"first", b"shown"),
    ));
    assert!(one > SecretRevision::ABSENT);
    let stored = first.load(&token).expect("reads").expect("a row");
    assert_eq!(stored.revision, one);
    assert_eq!(stored.body.secret.as_slice(), b"first");
    assert_eq!(stored.body.public, b"shown");
    assert_eq!(
        first
            .apply(
                first_epoch,
                &token,
                SecretRevision::ABSENT,
                &SecretBody::secret(b"again")
            )
            .expect("answers"),
        SecretApplied::Stale(one)
    );
    let two = applied(first.apply(first_epoch, &token, one, &SecretBody::secret(b"second")));
    assert!(two > one);
    assert_eq!(
        first
            .apply(first_epoch, &token, one, &SecretBody::secret(b"late"))
            .expect("answers"),
        SecretApplied::Stale(two)
    );
    assert_eq!(
        first.remove(first_epoch, &token, one).expect("answers"),
        SecretApplied::Stale(two)
    );
    assert_eq!(
        first.remove(first_epoch, &token, two).expect("answers"),
        SecretApplied::Applied(SecretRevision::ABSENT)
    );
    assert_eq!(first.load(&token).expect("reads"), None);
    let three = applied(first.apply(
        first_epoch,
        &token,
        SecretRevision::ABSENT,
        &SecretBody::secret(b"third"),
    ));
    assert!(
        three > two,
        "a row made again never gets an earlier revision"
    );
    assert_eq!(
        first
            .apply(first_epoch, &token, two, &SecretBody::secret(b"lost"))
            .expect("answers"),
        SecretApplied::Stale(three)
    );

    for scope in SecretScope::ALL {
        let place = at(scope, "contract:every-scope");
        let body = SecretBody::secret(scope.as_str().as_bytes());
        applied(first.apply(first_epoch, &place, SecretRevision::ABSENT, &body));
        assert_eq!(
            first.load(&place).expect("reads").expect("a row").body,
            body
        );
        let (_, sealed) = rows.load(&place).expect("reads").expect("a sealed row");
        assert_eq!(sealed.class, scope.class());
        assert!(!sealed
            .ciphertext
            .windows(body.secret.len())
            .any(|window| window == body.secret.as_slice()));
    }

    let (_, sealed) = rows
        .load(&at(SecretScope::Org, "contract:every-scope"))
        .expect("reads")
        .expect("a sealed row");
    for moved in [
        at(SecretScope::Org, "contract:moved"),
        at(SecretScope::Person, "contract:moved"),
        at(SecretScope::Cell, "contract:moved"),
    ] {
        applied(rows.apply(first_epoch, &moved, SecretRevision::ABSENT, Some(&sealed)));
        assert!(
            matches!(first.load(&moved), Err(SecretError::Wrap(_))),
            "a row copied to {moved} must not open"
        );
    }
    let mut shown = sealed.clone();
    shown.public = b"swapped".to_vec();
    let swapped = at(SecretScope::Org, "contract:every-scope");
    let current = rows.load(&swapped).expect("reads").expect("a row").0;
    applied(rows.apply(first_epoch, &swapped, current, Some(&shown)));
    assert!(
        matches!(first.load(&swapped), Err(SecretError::Wrap(_))),
        "a public half that was swapped must not pass"
    );

    let reader = harness.reader();
    assert_eq!(
        reader
            .load(&token)
            .expect("a reader needs no lease")
            .expect("a row")
            .body
            .secret
            .as_slice(),
        b"third"
    );
    let public = harness.public_reader();
    assert!(matches!(
        public.load(&token),
        Err(SecretError::Wrap(WrapError::Refused(_)))
    ));

    let signer = DeploymentSigner::ensure(&first, first_epoch).expect("the first signer");
    let again = DeploymentSigner::ensure(&first, first_epoch).expect("the same signer");
    assert_eq!(signer.public(), again.public());
    let checker = SignerPublic::read(&public).expect("the public half needs no key service");
    assert_eq!(checker, signer.public());
    let signature = signer.sign(b"contract/v1 body");
    assert!(checker.verify(b"contract/v1 body", &signature));
    assert!(!checker.verify(b"contract/v1 other", &signature));
    assert_eq!(
        public
            .public(&signer_key())
            .expect("reads")
            .expect("a row")
            .public,
        checker.bytes()
    );

    let second_epoch = first_epoch.next().expect("an epoch");
    let (second, _) = harness.open(second_epoch);
    assert_eq!(
        first
            .apply(first_epoch, &token, three, &SecretBody::secret(b"zombie"))
            .expect("answers"),
        SecretApplied::Deposed
    );
    assert_eq!(
        first.remove(first_epoch, &token, three).expect("answers"),
        SecretApplied::Deposed
    );
    assert_eq!(
        first
            .load(&token)
            .expect("a deposed leader still reads")
            .expect("a row")
            .revision,
        three
    );
    let successor = DeploymentSigner::ensure(&second, second_epoch).expect("the successor");
    assert_eq!(successor.public(), signer.public());
    assert!(checker.verify(b"contract/v1 body", &successor.sign(b"contract/v1 body")));
    applied(second.apply(second_epoch, &token, three, &SecretBody::secret(b"fourth")));
}

pub fn signer_race_contract(harness: &dyn StoreHarness) {
    let epoch = Epoch::new(5).expect("an epoch");
    let (store, rows) = harness.open(epoch);
    assert!(matches!(
        SignerPublic::read(&harness.public_reader()),
        Err(SignerError::Missing)
    ));
    let signers: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| DeploymentSigner::ensure(&store, epoch).expect("a signer")))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("the thread ends"))
            .collect()
    });
    let stored = SignerPublic::read(&harness.public_reader()).expect("a stored key");
    for signer in &signers {
        assert_eq!(signer.public(), stored);
    }
    let (_, stale) = harness.open(epoch.next().expect("an epoch"));
    drop(stale);
    let current = rows.load(&signer_key()).expect("reads").expect("a row").0;
    assert_eq!(
        store
            .remove(epoch, &signer_key(), current)
            .expect("answers"),
        SecretApplied::Deposed
    );
}
