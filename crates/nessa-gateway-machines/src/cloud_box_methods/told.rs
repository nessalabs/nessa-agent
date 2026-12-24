use nessa_contract_machines::shapes::{
    Cloud as WireCloud, CloudBoxCreateResult, CloudBoxRefusedFor, CloudBoxResult,
    CloudBoxState as WireState, CloudBoxSummary as WireSummary, CloudBoxesListResult, CloudMachine,
};

use crate::workspaces::domain::{
    Cloud, CloudBoxEnrollment, CloudBoxList, CloudBoxState, CloudBoxSummary, RefusedFor,
};

pub(super) fn from_wire_cloud(cloud: WireCloud) -> Cloud {
    match cloud {
        WireCloud::Boat => Cloud::Boat,
        WireCloud::Agent37 => Cloud::Agent37,
    }
}

fn wire_cloud(cloud: Cloud) -> WireCloud {
    match cloud {
        Cloud::Boat => WireCloud::Boat,
        Cloud::Agent37 => WireCloud::Agent37,
    }
}

fn state(state: CloudBoxState) -> WireState {
    match state {
        CloudBoxState::Asking => WireState::Asking,
        CloudBoxState::SettingUp => WireState::SettingUp,
        CloudBoxState::Running => WireState::Running,
        CloudBoxState::Stopping => WireState::Stopping,
        CloudBoxState::Sleeping => WireState::Sleeping,
        CloudBoxState::Refused => WireState::Refused,
        CloudBoxState::Removing | CloudBoxState::Removed => WireState::Removing,
        CloudBoxState::Failed => WireState::Failed,
    }
}

fn refused_for(why: RefusedFor) -> CloudBoxRefusedFor {
    match why {
        RefusedFor::Gone => CloudBoxRefusedFor::Gone,
        RefusedFor::AnotherMachine => CloudBoxRefusedFor::AnotherMachine,
        RefusedFor::NotAsAgreed => CloudBoxRefusedFor::NotAsAgreed,
        RefusedFor::LostItsLabel => CloudBoxRefusedFor::LostItsLabel,
    }
}

pub(super) fn list(list: CloudBoxList) -> CloudBoxesListResult {
    let others = list.others.into_iter().map(|other| CloudMachine {
        cloud: wire_cloud(other.cloud),
        id: other.id,
    });
    CloudBoxesListResult {
        complete: true,
        boxes: list.boxes.into_iter().map(summary).collect(),
        other_machines: others.collect(),
        unread: list.unread.into_iter().map(wire_cloud).collect(),
    }
}

pub(super) fn enrollment(enrolled: CloudBoxEnrollment) -> CloudBoxCreateResult {
    CloudBoxCreateResult {
        cloud_box: summary(enrolled.summary),
        credential: enrolled.credential.as_str().to_owned(),
    }
}

pub(super) fn one(found: CloudBoxSummary) -> CloudBoxResult {
    CloudBoxResult {
        cloud_box: summary(found),
    }
}

fn summary(summary: CloudBoxSummary) -> WireSummary {
    WireSummary {
        box_id: summary.box_id.as_str().to_owned(),
        name: summary.name.as_str().to_owned(),
        cloud: wire_cloud(summary.cloud),
        machine: summary.machine,
        url: summary.url.map(|url| url.as_str().to_owned()),
        state: state(summary.state),
        may_run: summary.may_run,
        refused_for: summary.refused_for.map(refused_for),
        extra_machines: summary.extra_machines,
        lost_its_label: summary.lost_its_label,
        on_another_account: summary.on_another_account,
        created_at_ms: summary.created_at_ms,
        updated_at_ms: summary.updated_at_ms,
    }
}
