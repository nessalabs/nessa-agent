mod changes;
mod reading;
mod refusals;
mod shown;

use std::sync::Arc;

use nessa_account_key::domain::has_hex;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_cloud_sealing::DEVICE_PREFIX;
use nessa_contract_cloud::shapes::CopiesErrorCode;
use nessa_copies::application::ChangeProblem;

use self::changes::{set, set_artifact};
use self::reading::{computers, find, list, read, status};
use self::refusals::own;
use super::answers;
use super::its_person::{ItsPerson, NotAdmitted};
use super::refusal::Refusal;
use crate::nessa_cloud::copies::application::CopyKeeper;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoCopies {
    NotConfigured,
    StorageUnavailable,
}

pub struct CopiesArea {
    pub keeper: Result<Arc<CopyKeeper>, NoCopies>,
    pub its_person: ItsPerson,
}

answers! {
    CopiesArea {
        CopiesStatus => status,
        CopiesSet => set,
        CopiesSetArtifact => set_artifact,
        CopiesComputers => computers,
        CopiesList => list,
        CopiesFind => find,
        CopiesRead => read,
    }
}

impl CopiesArea {
    fn keeper(&self) -> Result<&Arc<CopyKeeper>, Refusal> {
        self.keeper.as_ref().map_err(|why| {
            own(match why {
                NoCopies::NotConfigured => CopiesErrorCode::NessaCloudNotConfigured,
                NoCopies::StorageUnavailable => CopiesErrorCode::CopiesStorageUnavailable,
            })
        })
    }
}

fn known_problem(why: NotAdmitted) -> Option<ChangeProblem> {
    match why {
        NotAdmitted::NobodySignedIn | NotAdmitted::SigningOut => Some(ChangeProblem::NotConnected),
        NotAdmitted::VaultLocked => Some(ChangeProblem::VaultLocked),
        NotAdmitted::StorageUnavailable => Some(ChangeProblem::StorageUnavailable),
        NotAdmitted::SomebodyElses => None,
    }
}

fn is_artifact(id: &str) -> bool {
    ArtifactId::read(id).is_some_and(|read| read.to_string() == id)
}

fn is_computer(id: &str) -> bool {
    has_hex(id, DEVICE_PREFIX, 32)
}

fn asked_right(is_right: bool) -> Result<(), Refusal> {
    is_right.then_some(()).ok_or(Refusal::INVALID)
}
