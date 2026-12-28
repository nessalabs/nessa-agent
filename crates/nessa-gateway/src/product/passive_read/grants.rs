use crate::conversation::application::{PassiveRead, PassiveReadGrants};
use crate::product::method_list::action_for_method;

pub struct PublishedPassiveReadGrants;

pub static PUBLISHED_PASSIVE_READ_GRANTS: PublishedPassiveReadGrants = PublishedPassiveReadGrants;

impl PassiveReadGrants for PublishedPassiveReadGrants {
    fn grant(&self, read: PassiveRead) -> Option<&'static str> {
        let method = match read {
            PassiveRead::RecordHead => {
                nessa_contract_sessions::methods::names::SESSIONS_GET_RECORDS_HEAD
            }
            PassiveRead::RecordPage => {
                nessa_contract_sessions::methods::names::SESSIONS_LIST_RECORDS
            }
            PassiveRead::CatalogueHead => {
                nessa_contract_sessions::methods::names::SESSIONS_GET_CATALOG_HEAD
            }
            PassiveRead::CatalogueManifest => {
                nessa_contract_sessions::methods::names::SESSIONS_LIST_CATALOG
            }
            PassiveRead::CatalogueResolve => {
                nessa_contract_sessions::methods::names::SESSIONS_GET_CATALOG_ENTRY
            }
        };
        action_for_method(method)
    }
}
