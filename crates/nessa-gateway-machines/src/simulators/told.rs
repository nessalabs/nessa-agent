use nessa_contract_machines::shapes::{
    Simulator as WireSimulator, SimulatorElement, SimulatorPower, SimulatorScreen, Simulators,
    SimulatorsMissing,
};
use nessa_gateway_frame::fit;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use nessa_simulators::domain::{Element, Listed, Missing, Power, Simulator, MOST_LISTED};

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
        Missing::Xcode => SimulatorsMissing::Xcode,
        Missing::System => SimulatorsMissing::System,
        Missing::Helper => SimulatorsMissing::Helper,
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
    }
}

pub(super) fn simulators(listed: Listed) -> Simulators {
    let told = listed.simulators.into_iter().map(simulator).collect();
    let (items, all_fit) = fit(told, MOST_LISTED, LISTED_ROOM_BYTES);
    Simulators {
        items,
        complete: all_fit && !listed.more,
        missing: listed.missing.map(missing),
    }
}

fn part(length: f64) -> u64 {
    (length.clamp(0.0, 1.0) * WHOLE as f64).round() as u64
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
