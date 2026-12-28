use nessa_compute::domain::{ComputeCloud as Cloud, GroupName, NameError, LARGEST_GROUP};
use nessa_contract_machines::shapes::{ComputeCloud, ComputeGroupParams};
use zeroize::Zeroizing;

use crate::compute::application::Place;

pub(super) const MOST_INPUT: usize = 24 * 1024;
pub(super) const LONGEST_COMMAND_SCRIPT: usize = 16 * 1024;
pub(super) const LONGEST_JOB_SCRIPT: usize = 32 * 1024;
pub(super) const LONGEST_SHAPE: usize = 128;
pub(super) const LONGEST_REGION: usize = 64;
pub(super) const LONGEST_IMAGE: usize = 256;

pub(super) struct Odd;

pub(super) fn token(text: String) -> Result<Zeroizing<String>, Odd> {
    let text = Zeroizing::new(text);
    let plain = text.bytes().all(|byte| byte.is_ascii_graphic());
    if text.is_empty() || text.len() > 256 || !plain {
        return Err(Odd);
    }
    Ok(text)
}

pub(super) fn named<T>(name: Result<T, NameError>) -> Result<T, Odd> {
    name.map_err(|_| Odd)
}

pub(super) fn within(text: String, most: usize) -> Result<String, Odd> {
    if text.is_empty() || text.len() > most {
        return Err(Odd);
    }
    Ok(text)
}

pub(super) fn small(number: u64) -> Result<u16, Odd> {
    u16::try_from(number).map_err(|_| Odd)
}

pub(super) fn cloud_of(cloud: ComputeCloud) -> Cloud {
    match cloud {
        ComputeCloud::Boat => Cloud::Boat,
        ComputeCloud::Modal => Cloud::Modal,
        ComputeCloud::Lambda => Cloud::Lambda,
    }
}

pub(super) fn group_of(ask: ComputeGroupParams) -> Result<(Cloud, GroupName), Odd> {
    Ok((cloud_of(ask.cloud), named(GroupName::parse(&ask.group))?))
}

pub(super) fn place(cloud: ComputeCloud, group: &str, machine: u64) -> Result<Place, Odd> {
    Ok(Place {
        cloud: cloud_of(cloud),
        group: named(GroupName::parse(group))?,
        machine: small(machine)
            .and_then(|index| (index < LARGEST_GROUP).then_some(index).ok_or(Odd))?,
    })
}
