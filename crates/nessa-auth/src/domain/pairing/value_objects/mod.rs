//! Fixed identities, public key bytes, immutable read consent and finite policy.
//! wire-values.json publishes widths; the product generator compiles wire_values.rs.
mod wire_values;
pub(crate) use wire_values::MANUAL_CODE_BYTES;
mod values;
pub use values::{
    is_peer_principal, peer_principal, AttemptId, ConsentClass, ConsentIntent, ConsentIntentId,
    DeviceKey, InvitationId, PairingError, PairingInitiator, PairingPolicy, PEER_PRINCIPAL_PREFIX,
};

mod public_intent;
pub use public_intent::PublicIntent;

mod disclosed_consent;
pub use disclosed_consent::DisclosedConsent;
mod owner_phone_context;
pub use owner_phone_context::OwnerPhoneContext;
mod owner_phone;
pub use owner_phone::{OwnerPhoneRequest, OwnerPhoneRequestId, OwnerPhoneSource};

mod person_link;
pub use person_link::{PersonLinkCause, PersonLinkChange, PersonLinkInitiator};

mod introduction;
pub use introduction::{AccountIntroduction, IntroductionRefusal};
