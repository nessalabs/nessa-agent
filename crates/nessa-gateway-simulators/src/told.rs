use nessa_contract_machines::shapes::{
    Simulator as WireSimulator, SimulatorAppearance, SimulatorElement, SimulatorLook,
    SimulatorModel, SimulatorPower, SimulatorScreen, SimulatorSpot, Simulators, SimulatorsInstall,
    SimulatorsMissing, SimulatorsPart,
};
use nessa_gateway_frame::fit;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use nessa_simulators::domain::{
    Appearance, Element, Install, Listed, Look, Missing, Part, Power, Simulator, Spot, MOST_LISTED,
};

use super::WHOLE;

const MOST_ELEMENTS: usize = 2_000;
const MOST_WORDS: usize = 512;
const LONGEST_NAME: usize = 256;
const LONGEST_ROLE: usize = 64;

fn cut(text: String, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => text[..end].to_owned(),
        None => text,
    }
}

pub(super) fn short(words: String) -> String {
    cut(words, 600)
}

pub(super) const fn missing(part: Missing) -> SimulatorsMissing {
    match part {
        Missing::Mac => SimulatorsMissing::Mac,
        Missing::Silicon => SimulatorsMissing::Silicon,
        Missing::Macos => SimulatorsMissing::Macos,
        Missing::Xcode => SimulatorsMissing::Xcode,
        Missing::XcodeOpened => SimulatorsMissing::XcodeOpened,
        Missing::System => SimulatorsMissing::System,
        Missing::Phone => SimulatorsMissing::Phone,
        Missing::Node => SimulatorsMissing::Node,
        Missing::Helper => SimulatorsMissing::Helper,
    }
}

const fn part_of(part: Part) -> SimulatorsPart {
    match part {
        Part::System => SimulatorsPart::System,
        Part::Phone => SimulatorsPart::Phone,
        Part::Helper => SimulatorsPart::Helper,
    }
}

fn install(install: Install) -> SimulatorsInstall {
    match install {
        Install::Running { part, percent } => SimulatorsInstall {
            part: part_of(part),
            percent: percent.map(u64::from),
            failed: None,
        },
        Install::Failed { part, reason } => SimulatorsInstall {
            part: part_of(part),
            percent: None,
            failed: Some(short(reason)),
        },
        Install::Unrecorded { part } => SimulatorsInstall {
            part: part_of(part),
            percent: None,
            failed: Some("it ended, and the record of how could not be written".to_owned()),
        },
    }
}

fn simulator(simulator: Simulator) -> WireSimulator {
    WireSimulator {
        simulator_id: simulator.id.as_str().to_owned(),
        name: cut(simulator.name, LONGEST_NAME),
        system: simulator.system.to_string(),
        power: match simulator.power {
            Power::Off => SimulatorPower::Off,
            Power::Starting => SimulatorPower::Starting,
            Power::On => SimulatorPower::On,
            Power::Stopping => SimulatorPower::Stopping,
        },
        model: simulator.model.map(|model| SimulatorModel {
            name: cut(model.name, LONGEST_NAME),
            width: model.width.into(),
            height: model.height.into(),
            folds: model.folds,
        }),
    }
}

pub(super) fn simulators(listed: Listed) -> Simulators {
    let told = listed.simulators.into_iter().map(simulator).collect();
    let (items, all_fit) = fit(told, MOST_LISTED, LISTED_ROOM_BYTES);
    Simulators {
        items,
        complete: all_fit && !listed.more,
        missing: listed.missing.map(missing),
        install: listed.install.map(install),
        free_megabytes: listed.free_bytes.map(|free| free / 1_000_000),
    }
}

fn part(length: f64) -> u64 {
    (length.clamp(0.0, 1.0) * WHOLE as f64).round() as u64
}

pub(super) fn spot(at: Spot) -> SimulatorSpot {
    SimulatorSpot {
        x: part(at.x()),
        y: part(at.y()),
    }
}

pub(super) fn look(look: Look) -> SimulatorLook {
    SimulatorLook {
        appearance: look.appearance.map(|appearance| match appearance {
            Appearance::Light => SimulatorAppearance::Light,
            Appearance::Dark => SimulatorAppearance::Dark,
        }),
        text_size: look
            .text_size
            .and_then(|size| serde_json::from_value(size.as_str().replace('-', "_").into()).ok()),
    }
}

fn element(element: Element) -> SimulatorElement {
    let words = |words: String| cut(words, MOST_WORDS);
    SimulatorElement {
        element_id: element.element,
        role: cut(element.role, LONGEST_ROLE),
        label: element.label.map(words),
        value: element.value.map(words),
        enabled: element.enabled,
        x: part(element.x),
        y: part(element.y),
        width: part(element.width),
        height: part(element.height),
    }
}

pub(super) fn screen(elements: Vec<Element>) -> SimulatorScreen {
    let told = elements.into_iter().map(element).collect();
    let (items, complete) = fit(told, MOST_ELEMENTS, LISTED_ROOM_BYTES);
    SimulatorScreen { items, complete }
}
