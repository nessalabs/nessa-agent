//! Concrete identity and access adapters selected by application composition.

pub mod cedar;
pub mod guest_roster;
pub mod local;
pub mod offer_policy;
pub mod org_statement;

/// Selected native TLS and PAKE enrollment profile.
pub mod pairing;
