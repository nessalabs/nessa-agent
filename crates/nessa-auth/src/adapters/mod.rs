//! Concrete identity and access adapters selected by application composition.

pub mod cedar;
pub mod local;
pub mod oidc;
pub mod provider_json;
pub mod workos;

/// Selected native TLS and PAKE enrollment profile.
pub mod pairing;
