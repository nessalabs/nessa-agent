use std::{collections::BTreeMap, time::Duration};

use sha2::{Digest, Sha256};

use super::{AskMark, GroupName, Machine, MachineId, MachineState, Refusal};

pub const LARGEST_GROUP: u16 = 64;
pub const SHORTEST_TIME: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupRequest {
    pub name: GroupName,
    pub size: u16,
    pub shape: String,
    pub region: Option<String>,
    pub image: Option<String>,
    pub time: Duration,
}

impl GroupRequest {
    pub fn mark(&self) -> AskMark {
        let mut hash = Sha256::new();
        for part in [
            Some(self.shape.as_str()),
            self.region.as_deref(),
            self.image.as_deref(),
        ] {
            let part =
                part.map_or_else(|| "-".to_owned(), |text| format!("+{}:{text}", text.len()));
            hash.update(part.as_bytes());
        }
        AskMark::of(&hash.finalize())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub name: GroupName,
    pub machines: Vec<Machine>,
}

impl Group {
    pub fn ready(&self) -> bool {
        !self.machines.is_empty()
            && self
                .machines
                .iter()
                .all(|machine| machine.state == MachineState::Ready)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GroupPlan {
    pub keep: Vec<Machine>,
    pub start: Vec<u16>,
    pub stop: Vec<MachineId>,
}

pub fn plan(ask: &GroupRequest, found: &[Machine]) -> Result<GroupPlan, Refusal> {
    if ask.size == 0 || ask.size > LARGEST_GROUP {
        return Err(Refusal::GroupSize);
    }
    let mark = ask.mark();
    let differs = |machine: &Machine| {
        machine.group != ask.name || machine.index >= ask.size || machine.ask != mark
    };
    if found.iter().any(differs) {
        return Err(Refusal::GroupDiffers);
    }
    let mut kept: BTreeMap<u16, &Machine> = BTreeMap::new();
    let mut stop = Vec::new();
    for machine in found {
        match kept.get(&machine.index) {
            Some(first) if first.id <= machine.id => stop.push(machine.id.clone()),
            Some(first) => {
                stop.push(first.id.clone());
                kept.insert(machine.index, machine);
            }
            None => {
                kept.insert(machine.index, machine);
            }
        }
    }
    Ok(GroupPlan {
        start: (0..ask.size)
            .filter(|index| !kept.contains_key(index))
            .collect(),
        keep: kept.into_values().cloned().collect(),
        stop,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(size: u16) -> GroupRequest {
        GroupRequest {
            name: GroupName::parse("g").unwrap(),
            size,
            shape: "s".to_owned(),
            region: Some("r".to_owned()),
            image: None,
            time: SHORTEST_TIME,
        }
    }

    fn machine(id: &str, index: u16) -> Machine {
        Machine {
            id: MachineId::parse(id).unwrap(),
            group: GroupName::parse("g").unwrap(),
            index,
            shape: "s".to_owned(),
            region: Some("r".to_owned()),
            ask: ask(1).mark(),
            state: MachineState::Ready,
            until: 1,
        }
    }

    #[test]
    fn spec_compute_002_every_listing_leaves_one_machine_for_each_place() {
        for size in 1..=3_u16 {
            for listed in 0..(1_u32 << 6) {
                let found: Vec<Machine> = (0..6_u16)
                    .filter(|slot| listed & (1 << slot) != 0)
                    .filter(|slot| slot / 2 < size)
                    .map(|slot| machine(&format!("m{}", 6 - slot), slot / 2))
                    .collect();
                let plan = plan(&ask(size), &found).unwrap();
                let mut places: Vec<u16> = plan.keep.iter().map(|kept| kept.index).collect();
                places.extend(&plan.start);
                places.sort_unstable();
                assert_eq!(places, (0..size).collect::<Vec<_>>());
                assert_eq!(plan.keep.len() + plan.stop.len(), found.len());
                assert!(plan.keep.iter().all(|kept| !plan.stop.contains(&kept.id)));
                let mut turned = found.clone();
                turned.reverse();
                assert_eq!(super::plan(&ask(size), &turned).unwrap().keep, plan.keep);
            }
        }
    }

    #[test]
    fn spec_compute_002_a_group_that_is_something_else_is_refused() {
        let elsewhere = machine("m", 1);
        assert_eq!(plan(&ask(1), &[elsewhere]), Err(Refusal::GroupDiffers));
        let mut other = machine("m", 0);
        other.group = GroupName::parse("h").unwrap();
        assert_eq!(plan(&ask(1), &[other]), Err(Refusal::GroupDiffers));
        for change in [
            (|ask| ask.shape = "t".to_owned()) as fn(&mut GroupRequest),
            |ask| ask.region = None,
            |ask| ask.region = Some("q".to_owned()),
            |ask| ask.image = Some("r".to_owned()),
        ] {
            let mut changed = ask(1);
            change(&mut changed);
            assert_eq!(
                plan(&changed, &[machine("m", 0)]),
                Err(Refusal::GroupDiffers)
            );
        }
        let mut longer = ask(1);
        longer.time = SHORTEST_TIME * 2;
        assert!(plan(&longer, &[machine("m", 0)]).is_ok());
    }

    #[test]
    fn a_group_has_a_size() {
        for (size, whole) in [
            (0, false),
            (1, true),
            (LARGEST_GROUP, true),
            (LARGEST_GROUP + 1, false),
        ] {
            assert_eq!(plan(&ask(size), &[]).is_ok(), whole, "{size}");
        }
    }
}
