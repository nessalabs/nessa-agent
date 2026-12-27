//! Concrete identity and access adapters selected by application composition.

pub mod guest_roster;
pub mod listing;
pub mod oidc;
pub mod org_statement;
pub mod provider_json;
pub mod workos;

/// Selected native TLS and PAKE enrollment profile.
pub mod pairing;
