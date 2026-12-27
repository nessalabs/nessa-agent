use nessa_cloud_contract::{NewParcel, ParcelLabel, ParcelWay, VECTORS};
use nessa_cloud_sealing::{
    from_text, from_text_32, lock_parcel_key, open_parcel_key, open_parcel_label, open_parcel_part,
    parcel_statement, seal_parcel_label, seal_parcel_part, signed_by, to_text, AccountKeys,
    AccountSecret, ArtifactSecret, Entropy, ParcelPlace, SealingProblem,
};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;
use zeroize::Zeroizing;

struct Random;

impl Entropy for Random {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        SystemRandom::new()
            .fill(bytes)
            .map_err(|_| SealingProblem::NoRandomness)
    }
}

struct Vector(Value);

impl Vector {
    fn read() -> Self {
        let all: Value = serde_json::from_str(VECTORS).unwrap();
        Self(all["invitations"]["parcel"].clone())
    }

    fn text(&self, at: &str) -> &str {
        self.0.pointer(at).unwrap().as_str().unwrap()
    }

    fn place(&self) -> ParcelPlace<'_> {
        ParcelPlace {
            invitation: self.text("/place/invitation"),
            way: ParcelWay::Out,
            from: self.text("/place/from"),
            to: self.text("/place/to"),
        }
    }

    fn parcel(&self) -> NewParcel {
        serde_json::from_value(self.0["parcel"].clone()).unwrap()
    }

    fn keys(&self, who: &str) -> AccountKeys {
        let secret = from_text_32(self.text(&format!("/{who}/secret"))).unwrap();
        AccountKeys::of(&AccountSecret::from_bytes(Zeroizing::new(secret))).unwrap()
    }

    fn sealed(&self, at: usize) -> Vec<u8> {
        from_text(self.text(&format!("/sealed/{at}"))).unwrap()
    }
}

fn opened(vector: &Vector, place: ParcelPlace<'_>) -> Result<ArtifactSecret, SealingProblem> {
    let parcel = vector.parcel();
    let keys = vector.keys("receiver");
    open_parcel_key(
        keys.sealing_secret(),
        place,
        &parcel.key,
        parcel.locked_for,
        &parcel.locked,
    )
}

#[test]
fn spec_parcel_001_the_contracts_parcel_opens_here() {
    let vector = Vector::read();
    let (parcel, place) = (vector.parcel(), vector.place());
    let statement = parcel_statement(place, &parcel).unwrap();
    assert_eq!(to_text(&statement), vector.text("/statement"));
    assert_eq!(
        to_text(&vector.keys("sender").sign(&statement)),
        parcel.signature
    );

    let secret = opened(&vector, place).unwrap();
    assert_eq!(to_text(secret.expose()), vector.text("/key"));
    let label = open_parcel_label(&secret, place, &parcel.key, &parcel.label).unwrap();
    let label: ParcelLabel = serde_json::from_slice(&label).unwrap();
    assert_eq!(serde_json::to_value(label).unwrap(), vector.0["label"]);
    for (at, part) in parcel.parts.iter().enumerate() {
        let sealed = vector.sealed(at);
        let plain = open_parcel_part(&secret, place, &parcel.key, &part.digest, &sealed).unwrap();
        assert_eq!(*plain, *vector.text(&format!("/plain/{at}")).as_bytes());
    }
}

#[test]
fn spec_parcel_001_it_opens_only_as_what_it_was() {
    let vector = Vector::read();
    let (parcel, place) = (vector.parcel(), vector.place());
    let elsewhere = [
        ParcelPlace {
            invitation: "invitation_22222222222222222222222222222222",
            ..place
        },
        ParcelPlace {
            way: ParcelWay::Back,
            ..place
        },
        ParcelPlace {
            from: "user_eve",
            ..place
        },
        ParcelPlace {
            to: "user_eve",
            ..place
        },
    ];
    let signing = from_text_32(vector.text("/sender/signing")).unwrap();
    let signature = from_text(&parcel.signature).unwrap();
    let is_signed = |place, parcel: &NewParcel| {
        signed_by(
            &signing,
            &parcel_statement(place, parcel).unwrap(),
            &signature,
        )
    };
    assert!(is_signed(place, &parcel));
    for other in elsewhere {
        assert!(!is_signed(other, &parcel), "{other:?}");
        let is_for_other_people = other.sender() != place.sender();
        let is_for_someone_else = other.receiver() != place.receiver();
        assert_eq!(
            opened(&vector, other).is_err(),
            is_for_other_people || is_for_someone_else,
            "{other:?}"
        );
    }

    let mut swapped = parcel.clone();
    swapped.parts.swap(0, 1);
    let mut short = parcel.clone();
    short.parts.pop();
    let mut twice = parcel.clone();
    twice.parts.push(parcel.parts[0].clone());
    for changed in [swapped, short, twice] {
        assert!(!is_signed(place, &changed));
    }

    let secret = opened(&vector, place).unwrap();
    for other in &elsewhere[..2] {
        assert!(open_parcel_label(&secret, *other, &parcel.key, &parcel.label).is_err());
        let sealed = vector.sealed(0);
        let digest = &parcel.parts[0].digest;
        assert!(open_parcel_part(&secret, *other, &parcel.key, digest, &sealed).is_err());
    }
    let digest = |at: usize| parcel.parts[at].digest.as_str();
    let open = |digest: &str, sealed: &[u8]| {
        open_parcel_part(&secret, place, &parcel.key, digest, sealed).map(|plain| plain.to_vec())
    };
    let mut changed = vector.sealed(0);
    changed[20] ^= 1;
    assert_eq!(open(digest(0), &changed), Err(SealingProblem::CannotOpen));
    assert_eq!(
        open(digest(0), &vector.sealed(1)),
        Err(SealingProblem::CannotOpen)
    );
}

#[test]
fn spec_parcel_001_what_this_seals_opens_for_the_receiver_alone() {
    let vector = Vector::read();
    let place = ParcelPlace {
        way: ParcelWay::Back,
        ..vector.place()
    };
    let key = "key_88888888888888888888888888888888";
    let secret = ArtifactSecret::random(&Random).unwrap();
    let to = vector.keys("sender");
    let locked = lock_parcel_key(&Random, &secret, place, key, 3, &to.halves().sealing).unwrap();
    let open = |keys: &AccountKeys, version| {
        open_parcel_key(keys.sealing_secret(), place, key, version, &locked)
    };
    assert_eq!(open(&to, 3).unwrap().expose(), secret.expose());
    assert!(open(&to, 2).is_err());
    assert!(open(&vector.keys("receiver"), 3).is_err());

    let label = seal_parcel_label(&Random, &secret, place, key, b"a title").unwrap();
    let part = seal_parcel_part(&Random, &secret, place, key, b"a title").unwrap();
    assert_ne!(from_text(&label).unwrap(), part);
    assert_eq!(
        **open_parcel_label(&secret, place, key, &label).unwrap(),
        *b"a title"
    );
    assert!(open_parcel_label(&secret, place, key, &to_text(&part)).is_err());
}
