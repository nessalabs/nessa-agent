use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_compute::domain::{
    ComputeCloud as Cloud, Group, Kept, Machine, MachineState, Offer, Price, Regions,
};
use nessa_contract_machines::shapes::{
    ComputeAccount, ComputeCloud, ComputeGroup, ComputeGroupSummary, ComputeMachine,
    ComputeMachineState, ComputeOffer, ComputePrice,
};
use nessa_product_values::limits::MAX_PAYLOAD_BYTES;

use crate::compute::application::AccountStatus;

use super::params::{LONGEST_COMMAND_SCRIPT, MOST_INPUT};

pub(super) const MOST_STDOUT: usize = 24 * 1024;
pub(super) const MOST_STDERR: usize = 12 * 1024;
const MOST_LIST_BYTES: usize = MAX_PAYLOAD_BYTES as usize - 8 * 1024;
const _: () = assert!((MOST_STDOUT + MOST_STDERR) * 4 / 3 < MOST_LIST_BYTES);
const _: () = assert!(LONGEST_COMMAND_SCRIPT + MOST_INPUT * 4 / 3 < MOST_LIST_BYTES);
const MOST_DETAIL: usize = 600;

pub(super) fn fitting<T: serde::Serialize>(items: impl Iterator<Item = T>) -> (Vec<T>, bool) {
    let mut bytes = 0;
    let mut kept = Vec::new();
    for item in items {
        bytes += serde_json::to_vec(&item).map_or(MOST_LIST_BYTES, |text| text.len() + 1);
        if bytes > MOST_LIST_BYTES {
            return (kept, false);
        }
        kept.push(item);
    }
    (kept, true)
}

pub(super) fn short(text: String) -> String {
    text.chars().take(MOST_DETAIL).collect()
}

fn wire_cloud(cloud: Cloud) -> ComputeCloud {
    match cloud {
        Cloud::Boat => ComputeCloud::Boat,
        Cloud::Modal => ComputeCloud::Modal,
        Cloud::Lambda => ComputeCloud::Lambda,
    }
}

pub(super) fn wire_price(price: Price) -> ComputePrice {
    ComputePrice {
        cloud: wire_cloud(price.cloud),
        shape: price.shape,
        gpu: price.gpu,
        gpus: price.gpus.into(),
        cpus: price.cpus.map(Into::into),
        memory_gib: price.memory_gib.map(Into::into),
        micros_per_hour: price.micros_per_hour,
    }
}

pub(super) fn wire_account(account: AccountStatus) -> ComputeAccount {
    ComputeAccount {
        cloud: wire_cloud(account.cloud),
        connected: account.connected,
        ends_machines_itself: account.ends_machines_itself,
        sweep_problem: account.sweep_problem.map(short),
    }
}

pub(super) fn wire_offer(offer: Offer) -> ComputeOffer {
    ComputeOffer {
        shape: offer.shape,
        gpu: offer.gpu,
        gpus: offer.gpus.into(),
        cents_per_hour: offer.cents_per_hour.map(Into::into),
        regions: match offer.regions {
            Regions::NotTold => None,
            Regions::WithRoom(regions) => Some(regions),
        },
    }
}

pub(super) fn wire_summary(group: &Group) -> ComputeGroupSummary {
    ComputeGroupSummary {
        group: group.name.to_string(),
        machines: group.machines.len() as u64,
        ready: group.ready(),
        ends_at_seconds: group
            .machines
            .iter()
            .map(|machine| machine.until)
            .min()
            .unwrap_or_default(),
    }
}

pub(super) fn wire_group(group: Group) -> ComputeGroup {
    let ready = group.ready();
    let (machines, complete) = fitting(group.machines.into_iter().map(wire_machine));
    ComputeGroup {
        group: group.name.to_string(),
        ready,
        machines,
        complete,
    }
}

fn wire_machine(machine: Machine) -> ComputeMachine {
    ComputeMachine {
        machine: machine.index.into(),
        id: machine.id.as_str().to_owned(),
        shape: machine.shape,
        region: machine.region,
        state: match machine.state {
            MachineState::Starting => ComputeMachineState::Starting,
            MachineState::Ready => ComputeMachineState::Ready,
            MachineState::Stopping => ComputeMachineState::Stopping,
            MachineState::Broken => ComputeMachineState::Broken,
        },
        ends_at_seconds: machine.until,
    }
}

pub(super) fn kept(output: &Kept, most: usize) -> (String, bool) {
    let shown = &output.bytes[..output.bytes.len().min(most)];
    (
        STANDARD.encode(shown),
        output.cut || shown.len() < output.bytes.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_compute_020_a_list_that_does_not_fit_says_so() {
        assert_eq!(fitting(0..3), (vec![0, 1, 2], true));
        let (kept, complete) = fitting((0..100).map(|_| "g".repeat(1021)));
        assert_eq!((kept.len(), complete), (56, false));
    }
}
