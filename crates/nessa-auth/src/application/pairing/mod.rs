//! Enrollment admission uses current authentication and policy, then registry CAS.
//!
//! ```text
//! authenticated owner -> current snapshot + policy -> admission -> registry
//! verified introduction -> introductions (single owner, caps) ----> registry
//! enrollment history -------------------------------------------> replay
//! ```
//! An introduction has no owner session: the introduction verifier proved
//! the phone's account, and the record it makes waits, Claimed, for the
//! owner's approval like a redeemed code.
#![deny(missing_docs)]
mod admission;
mod credential_device;
pub use credential_device::{CredentialDevice, CredentialDeviceSource};
mod introductions;
pub use introductions::{
    admit_introduction, AccountIntroductions, Introduced, IntroductionEvidence,
    IntroductionFailure, IntroductionOwner, IntroductionStore, VerifiedIntroduction,
    DECLINE_COOL_DOWN_MS, MAX_OPEN_INTRODUCTIONS,
};
mod owner_phone_adoption;
mod owner_phone_private;
pub use owner_phone_adoption::{
    OwnerPhoneAdoption, OwnerPhoneAdoptionFailure, OwnerPhoneAdoptionPhase,
    OwnerPhoneEnrollmentKind, OwnerPhoneEnrollmentStore,
};
pub use owner_phone_private::{
    OwnerPhoneOriginalCreation, OwnerPhoneOriginalStore, OwnerPhonePrivateOriginal,
    OwnerPhoneReservation,
};
mod owner_phone;
mod owner_phone_purpose;
pub use owner_phone_purpose::{OwnerPhonePurpose, OwnerPhonePurposeSource};
mod person_links;
mod ports;
pub use person_links::{
    PairingLinkEvidence, PairingLinkSource, PairingPersonLinks, PersonLinkError,
};
mod private_state;
mod proof;
mod receiver;
mod stage;
pub use admission::{AuthorizePairing, PairingAdmission};
pub use owner_phone::{OwnerPhoneOriginalReceipt, OwnerPhoneStore};
pub use ports::{
    AttemptReservation, OwnerDecision, PairingStore, PairingStoreError, PairingWorkerFault,
    RuntimeEnd,
};
pub use proof::{ConfirmedClaim, DeviceConnectionProof, VerifiedOwnerPhoneDeviceProof};
pub use receiver::ReceiverOutcome;

pub(crate) use stage::StageGate;
pub use stage::{
    resolve_terminal_stage, NoReceiverCleanupProof, StageOwnership, StageReceiptLookup,
    StageResolution,
};

pub use private_state::{
    ClientPendingStore, DeviceCredential, GatewayKeyStore, GatewayPublicationState,
    PendingEnrollment, PrivateKeyMaterial, PrivatePublicationEffect, PrivatePublicationError,
    PrivatePublicationStep, PrivateStateError, PrivateStorageFailure,
};
