use std::{cmp::Reverse, fmt};

use super::setup::{Install, Missing};

pub const MOST_LISTED: usize = 200;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SimulatorId(String);

impl SimulatorId {
    pub fn parse(text: &str) -> Option<Self> {
        let groups: Vec<&str> = text.split('-').collect();
        let sized = groups.iter().map(|group| group.len()).eq([8, 4, 4, 4, 12]);
        let hex = groups
            .iter()
            .all(|group| group.bytes().all(|byte| byte.is_ascii_hexdigit()));
        (sized && hex).then(|| Self(text.to_ascii_uppercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SimulatorId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Power {
    Off,
    Starting,
    On,
    Stopping,
}

impl Power {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::On => "on",
            Self::Stopping => "stopping",
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct System(Vec<u32>);

impl System {
    pub fn ios(version: &str) -> Option<Self> {
        let parts: Option<Vec<u32>> = version
            .split(['.', '-'])
            .map(|part| part.parse().ok())
            .collect();
        parts.map(Self)
    }
}

impl fmt::Display for System {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let version: Vec<String> = self.0.iter().map(u32::to_string).collect();
        write!(out, "iOS {}", version.join("."))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Model {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub folds: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Simulator {
    pub id: SimulatorId,
    pub name: String,
    pub system: System,
    pub power: Power,
    pub model: Option<Model>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Mac {
    pub missing: Option<Missing>,
    pub free_bytes: Option<u64>,
    pub simulators: Vec<Simulator>,
}

impl Mac {
    pub fn lacking(missing: Missing) -> Self {
        Self {
            missing: Some(missing),
            ..Self::default()
        }
    }

    pub fn power(&self, id: &SimulatorId) -> Option<Power> {
        let mut all = self.simulators.iter();
        all.find(|each| each.id == *id).map(|each| each.power)
    }

    pub fn folds(&self, id: &SimulatorId) -> bool {
        let mut models = self.simulators.iter().filter(|each| each.id == *id);
        models.any(|each| each.model.as_ref().is_some_and(|model| model.folds))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    pub missing: Option<Missing>,
    pub install: Option<Install>,
    pub free_bytes: Option<u64>,
    pub simulators: Vec<Simulator>,
    pub more: bool,
}

pub fn listed(mac: Mac, install: Option<Install>) -> Listed {
    let Mac {
        missing,
        free_bytes,
        mut simulators,
    } = mac;
    simulators.sort_by(|left, right| {
        let key = |each: &Simulator| (each.power != Power::On, Reverse(each.system.clone()));
        key(left)
            .cmp(&key(right))
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.id.as_str().cmp(right.id.as_str()))
    });
    let more = simulators.len() > MOST_LISTED;
    simulators.truncate(MOST_LISTED);
    Listed {
        install,
        missing,
        free_bytes,
        simulators,
        more,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulator(number: usize, name: &str, system: &str, power: Power) -> Simulator {
        Simulator {
            id: SimulatorId::parse(&format!("4F2E1B6A-0000-4000-8000-{number:012X}")).unwrap(),
            name: name.to_owned(),
            system: System::ios(system).unwrap(),
            power,
            model: None,
        }
    }

    #[test]
    fn spec_sim_001_those_that_are_on_come_first_and_then_the_newest_system() {
        let mac = Mac {
            simulators: vec![
                simulator(1, "iPhone 15", "9.3", Power::Off),
                simulator(2, "iPhone 17", "26.2", Power::Off),
                simulator(3, "iPad", "26.10", Power::Off),
                simulator(4, "iPhone 14", "18.0", Power::On),
                simulator(5, "iPhone 16", "26.2", Power::Off),
                simulator(6, "iPhone 12", "26.1", Power::Starting),
                simulator(7, "iPhone 13", "26.1", Power::Stopping),
            ],
            ..Mac::default()
        };
        let listed = listed(mac, None);
        let told: Vec<String> = listed
            .simulators
            .iter()
            .map(|each| format!("{} {}", each.name, each.system))
            .collect();
        assert_eq!(
            told,
            [
                "iPhone 14 iOS 18.0",
                "iPad iOS 26.10",
                "iPhone 16 iOS 26.2",
                "iPhone 17 iOS 26.2",
                "iPhone 12 iOS 26.1",
                "iPhone 13 iOS 26.1",
                "iPhone 15 iOS 9.3",
            ]
        );
        assert!(!listed.more);
    }

    #[test]
    fn spec_sim_001_at_most_200_are_listed_and_it_says_when_some_are_not() {
        for (found, more) in [(200, false), (201, true)] {
            let simulators = (0..found)
                .map(|number| simulator(number, "iPhone", "26.2", Power::Off))
                .collect();
            let mac = Mac {
                simulators,
                ..Mac::default()
            };
            let listed = listed(mac, None);
            assert_eq!((listed.simulators.len(), listed.more), (200, more));
        }
    }

    #[test]
    fn an_id_is_the_one_apple_gives_and_nothing_else() {
        let id = "4f2e1b6a-0000-4000-8000-0000000000ab";
        assert_eq!(
            SimulatorId::parse(id).unwrap().as_str(),
            id.to_ascii_uppercase()
        );
        for odd in [
            "",
            "booted",
            "all",
            "--help",
            "4f2e1b6a",
            &format!("{id}0"),
            &format!(" {id}"),
        ] {
            assert_eq!(SimulatorId::parse(odd), None, "{odd}");
        }
    }
}
