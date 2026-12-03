use super::{Data, HostState, Refusal, VersionName};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivateStart {
    Update,
    FirstInstall,
}

pub fn activate_start(
    state: &HostState,
    target: &VersionName,
    staged: bool,
    link: Option<&VersionName>,
    live: &Data,
) -> Result<ActivateStart, Refusal> {
    if state.pending.as_ref() != Some(target) || !staged {
        return Err(Refusal::NotReserved);
    }
    if link != state.current.as_ref() {
        return Err(Refusal::NeedsRepair);
    }
    match (&state.current, live) {
        (Some(current), Data::At(at)) if at == current => Ok(ActivateStart::Update),
        (None, Data::Absent) => Ok(ActivateStart::FirstInstall),
        _ => Err(Refusal::NeedsRepair),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairPlan {
    pub set_aside: bool,
    pub relink: bool,
    pub copy_in: Option<VersionName>,
}

impl RepairPlan {
    pub fn touches_data(&self) -> bool {
        self.set_aside || self.copy_in.is_some()
    }

    pub fn changes_anything(&self) -> bool {
        self.touches_data() || self.relink
    }
}

pub fn repair_plan(
    state: &HostState,
    link: Option<&VersionName>,
    live: &Data,
    copy_holding_current: Option<VersionName>,
) -> Result<RepairPlan, Refusal> {
    let Some(current) = &state.current else {
        return Ok(RepairPlan {
            set_aside: *live != Data::Absent,
            relink: link.is_some(),
            copy_in: None,
        });
    };
    let relink = link != Some(current);
    match live {
        Data::At(at) if at == current => Ok(RepairPlan {
            set_aside: false,
            relink,
            copy_in: None,
        }),
        Data::Absent => match copy_holding_current {
            Some(copy) => Ok(RepairPlan {
                set_aside: false,
                relink,
                copy_in: Some(copy),
            }),
            None => Err(Refusal::DataUnknown),
        },
        Data::At(_) => match copy_holding_current {
            Some(copy) => Ok(RepairPlan {
                set_aside: true,
                relink,
                copy_in: Some(copy),
            }),
            None => Err(Refusal::DataUnknown),
        },
        Data::Unmarked => Err(Refusal::DataUnknown),
    }
}

pub fn retained_versions(state: &HostState, link: Option<&VersionName>) -> BTreeSet<VersionName> {
    [
        state.current.as_ref(),
        state.previous.as_ref(),
        state.pending.as_ref(),
        link,
    ]
    .into_iter()
    .flatten()
    .cloned()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(name: &str) -> VersionName {
        VersionName::parse(&format!("{name}-0123abcd")).unwrap()
    }

    fn state(current: Option<&str>, pending: Option<&str>) -> HostState {
        HostState {
            machine: "m".into(),
            current: current.map(v),
            previous: None,
            pending: pending.map(v),
        }
    }

    #[test]
    fn activate_goes_on_only_for_the_reserved_staged_version_on_settled_data() {
        let settled = state(Some("1"), Some("2"));
        assert_eq!(
            activate_start(&settled, &v("2"), true, Some(&v("1")), &Data::At(v("1"))),
            Ok(ActivateStart::Update)
        );
        assert_eq!(
            activate_start(&settled, &v("3"), true, Some(&v("1")), &Data::At(v("1"))),
            Err(Refusal::NotReserved)
        );
        assert_eq!(
            activate_start(&settled, &v("2"), false, Some(&v("1")), &Data::At(v("1"))),
            Err(Refusal::NotReserved)
        );
        assert_eq!(
            activate_start(&settled, &v("2"), true, Some(&v("2")), &Data::At(v("1"))),
            Err(Refusal::NeedsRepair)
        );
        assert_eq!(
            activate_start(&settled, &v("2"), true, Some(&v("1")), &Data::At(v("2"))),
            Err(Refusal::NeedsRepair)
        );
        assert_eq!(
            activate_start(&settled, &v("2"), true, Some(&v("1")), &Data::Absent),
            Err(Refusal::NeedsRepair)
        );
        assert_eq!(
            activate_start(&state(None, Some("1")), &v("1"), true, None, &Data::Absent),
            Ok(ActivateStart::FirstInstall)
        );
        assert_eq!(
            activate_start(
                &state(None, Some("1")),
                &v("1"),
                true,
                None,
                &Data::Unmarked
            ),
            Err(Refusal::NeedsRepair)
        );
    }

    #[test]
    fn repair_sets_aside_data_past_current_and_brings_the_copy_back() {
        let settled = state(Some("1"), None);
        assert_eq!(
            repair_plan(&settled, Some(&v("2")), &Data::At(v("2")), Some(v("2"))),
            Ok(RepairPlan {
                set_aside: true,
                relink: true,
                copy_in: Some(v("2")),
            })
        );
        assert_eq!(
            repair_plan(&settled, Some(&v("1")), &Data::Absent, Some(v("2"))),
            Ok(RepairPlan {
                set_aside: false,
                relink: false,
                copy_in: Some(v("2")),
            })
        );
        assert_eq!(
            repair_plan(&settled, Some(&v("1")), &Data::At(v("1")), None),
            Ok(RepairPlan {
                set_aside: false,
                relink: false,
                copy_in: None,
            })
        );
        assert_eq!(
            repair_plan(&settled, Some(&v("1")), &Data::At(v("2")), None),
            Err(Refusal::DataUnknown)
        );
        assert_eq!(
            repair_plan(&settled, None, &Data::Unmarked, Some(v("2"))),
            Err(Refusal::DataUnknown)
        );
    }

    #[test]
    fn prune_keeps_current_previous_pending_and_the_link() {
        let host = HostState {
            machine: "m".into(),
            current: Some(v("2")),
            previous: Some(v("1")),
            pending: Some(v("3")),
        };
        let kept = retained_versions(&host, Some(&v("4")));
        assert_eq!(
            kept.into_iter().collect::<Vec<_>>(),
            [v("1"), v("2"), v("3"), v("4")]
        );
    }
}
