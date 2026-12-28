use crate::domain::{AuthorityRotation, SignedRotation, MAX_KEPT_ROTATIONS, SIGNATURE_BYTES};
use crate::infrastructure::wire::rotation_bytes;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_secrets::application::{
    KeyRotation, RotationPolicy, SignerPublic, SigningDomain, PUBLIC_KEY_LEN, SIGNATURE_LEN,
};
use std::num::NonZeroUsize;

const _: () = assert!(DeviceKey::LENGTH == PUBLIC_KEY_LEN);
const _: () = assert!(SIGNATURE_BYTES == SIGNATURE_LEN);

pub const VIEW_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-enterprise-view/v1");
pub const ROTATION_DOMAIN: SigningDomain = SigningDomain::new(b"nessa-enterprise-rotation/v1");

fn rotation_body(from: &SignerPublic, to: &SignerPublic) -> Vec<u8> {
    rotation_bytes(&device(from), &device(to))
}

pub(super) const POLICY: RotationPolicy = RotationPolicy {
    domain: ROTATION_DOMAIN,
    body: rotation_body,
    kept: NonZeroUsize::new(MAX_KEPT_ROTATIONS).expect("the authority keeps rotations"),
};

pub(super) fn verifies(
    key: &DeviceKey,
    domain: SigningDomain,
    body: &[u8],
    signature: &[u8],
) -> bool {
    SignerPublic::from_bytes(key.bytes()).is_ok_and(|public| public.verify(domain, body, signature))
}

pub(super) fn signed_by_from(kept: &SignedRotation) -> bool {
    let rotation = &kept.rotation;
    SignerPublic::from_bytes(rotation.from.bytes()).is_ok_and(|from| {
        SignerPublic::from_bytes(rotation.to.bytes()).is_ok_and(|to| {
            from.verify(ROTATION_DOMAIN, &(POLICY.body)(&from, &to), &kept.signature)
        })
    })
}

pub(super) fn device(public: &SignerPublic) -> DeviceKey {
    let bytes: [u8; DeviceKey::LENGTH] = public
        .bytes()
        .try_into()
        .unwrap_or_else(|_| unreachable!("a signer's public key is as long as a device key"));
    DeviceKey::new(bytes)
}

pub(super) fn kept(rotation: &KeyRotation) -> SignedRotation {
    SignedRotation {
        rotation: AuthorityRotation {
            from: device(&rotation.from),
            to: device(&rotation.to),
        },
        signature: rotation.signature,
    }
}
