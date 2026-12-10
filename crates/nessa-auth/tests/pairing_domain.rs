//! Pure pairing decisions: no crypto, network, filesystem or async runtime.
#[path = "domain/pairing/invitation.rs"]
mod invitation;

#[path = "domain/pairing/disclosure.rs"]
mod disclosure;

#[path = "domain/pairing/peer.rs"]
mod peer;

#[path = "domain/pairing/owner_phone.rs"]
mod owner_phone;

#[path = "domain/pairing/person_link.rs"]
mod person_link;

#[path = "domain/pairing/introduction.rs"]
mod introduction;
