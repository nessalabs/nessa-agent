//! The grant each passive read asks Cedar for.
//!
//! `action_for_method` is generated from `protocol/product/manifest.json`.
//! Conversation admission asks this adapter through `PassiveReadGrants` and
//! does not import the generated mapping itself.

use crate::conversation::application::{PassiveRead, PassiveReadGrants};
use crate::product::method_list::action_for_method;

/// Manifest grants for the five passive reads.
pub struct PublishedPassiveReadGrants;

/// One process-wide adapter. The mapping is static.
pub static PUBLISHED_PASSIVE_READ_GRANTS: PublishedPassiveReadGrants = PublishedPassiveReadGrants;

impl PassiveReadGrants for PublishedPassiveReadGrants {
    fn grant(&self, read: PassiveRead) -> Option<&'static str> {
        let method = match read {
            PassiveRead::RecordHead => {
                nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
            }
            PassiveRead::RecordPage => {
                nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE
            }
            PassiveRead::CatalogueHead => {
                nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_HEAD
            }
            PassiveRead::CatalogueManifest => {
                nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_MANIFEST
            }
            PassiveRead::CatalogueResolve => {
                nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_RESOLVE
            }
        };
        action_for_method(method)
    }
}
