pub mod app_credential;
#[cfg(feature = "contract-tests")]
pub mod contract_tests;
pub mod credential_admin;
mod credential_journal;
pub mod credential_registry;
pub mod directory_feed;
pub mod dto;
pub mod group_admin;
pub mod hosted_people;
pub mod identity_verifier;
pub mod managed_people;
mod mapping;
pub mod org_link;
pub mod org_offers;
pub mod org_publication;
pub mod org_relay;
pub mod origin;
pub mod owner_moves;
pub mod pairing;
pub mod people_admin;
pub mod ports;
pub mod resource_shares;
pub mod revocation;
pub mod session;

pub mod authorization;
