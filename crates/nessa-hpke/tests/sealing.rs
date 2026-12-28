use nessa_hpke::{open, public_key, seal, HpkeError, OVERHEAD};

const INFO: &str = "4f6465206f6e2061204772656369616e2055726e";
const ENTROPY: &str = "909a9b35d3dc4713a5e72a4da274b55d3d3821a37e5d099e74a647db583a904b";
const ENCAPPED: &str = "1afa08d3dec047a643885163f1180476fa7ddb54c6a8029ea33f95796bf2ac4a";
const RECIPIENT_SECRET: &str = "8057991eef8f1f1af18f4a9491d16a1ce333f695d4db8e38da75975c4478e0fb";
const RECIPIENT_PUBLIC: &str = "4310ee97d88cc1f088a5576c77ab0cf5c3ac797f3d95139c6c84b5429c59662a";
const PLAINTEXT: &str = "4265617574792069732074727574682c20747275746820626561757479";
const AAD: &str = "436f756e742d30";
const CIPHERTEXT: &str =
    "1c5250d8034ec2b784ba2cfd69dbdb8af406cfe3ff938e131f0def8c8b60b4db21993c62ce81883d2dd1b51a28";

const SEALED_BEFORE_THE_LIBRARY: &str = "0faa684ed28867b97f4a6a2dee5df8ce974e76b7018e3f22a1c4cf2678570f20abc038a6bcc55ae1c76e56a67a06937e0f32ee0ac85b6d6c9070e6af9db0831e8cfa2a0fdc2ba811e3dece1772e31a5b6ce93d2e2b663066ca2189deb2e05032";

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect()
}

fn key(hex: &str) -> [u8; 32] {
    bytes(hex).try_into().unwrap()
}

#[test]
fn seals_and_opens_the_rfc_9180_chacha20_poly1305_vector() {
    assert_eq!(public_key(&key(RECIPIENT_SECRET)), key(RECIPIENT_PUBLIC));
    let sealed = seal(
        &key(ENTROPY),
        &key(RECIPIENT_PUBLIC),
        &bytes(INFO),
        &bytes(AAD),
        &bytes(PLAINTEXT),
    )
    .unwrap();
    assert_eq!(sealed[..32], bytes(ENCAPPED));
    assert_eq!(sealed[32..], bytes(CIPHERTEXT));
    assert_eq!(sealed.len(), bytes(PLAINTEXT).len() + OVERHEAD);
    let opened = open(
        &key(ENCAPPED),
        &key(RECIPIENT_SECRET),
        &bytes(INFO),
        &bytes(AAD),
        &bytes(CIPHERTEXT),
    )
    .unwrap();
    assert_eq!(*opened, bytes(PLAINTEXT));
}

#[test]
fn opens_what_the_handwritten_scheme_sealed() {
    let sealed = bytes(SEALED_BEFORE_THE_LIBRARY);
    let opened = open(
        sealed.first_chunk().unwrap(),
        &[0x11; 32],
        b"nessa-hooks-hpke-v1",
        b"nessa-hooks-v1-vector-aad",
        &sealed[32..],
    )
    .unwrap();
    assert_eq!(*opened, b"hello from rfc9180 dhkem-x25519 chacha20poly1305");
}

#[test]
fn a_changed_part_or_an_unusable_key_is_refused() {
    let secret = key(RECIPIENT_SECRET);
    let encapped = key(ENCAPPED);
    let (info, aad, sealed) = (bytes(INFO), bytes(AAD), bytes(CIPHERTEXT));
    let mut flipped = sealed.clone();
    flipped[0] ^= 1;
    for refused in [
        open(&encapped, &secret, &info, &aad, &flipped),
        open(&encapped, &secret, &info, b"other", &sealed),
        open(&encapped, &secret, b"other", &aad, &sealed),
        open(&encapped, &[7; 32], &info, &aad, &sealed),
        open(&[0; 32], &secret, &info, &aad, &sealed),
        open(&encapped, &secret, &info, &aad, &sealed[..15]),
        open(&encapped, &secret, &info, &aad, &[]),
    ] {
        assert_eq!(refused, Err(HpkeError));
    }
    assert_eq!(seal(&[1; 32], &[0; 32], &info, &aad, b"x"), Err(HpkeError));
}
