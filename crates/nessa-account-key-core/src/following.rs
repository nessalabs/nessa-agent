#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    pub newest: u32,
    pub approved: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub version: u32,
    pub follows: Option<u32>,
    pub continues: bool,
    pub approved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Following {
    ByItself { is_approved: bool },
    AfterAYes,
    Never,
}

#[must_use]
pub fn follows_from(known: Known, line: &[Step]) -> Following {
    let mut at = line.first().map(|first| first.version);
    let mut all_approved = true;
    for step in line {
        if at != Some(step.version) || step.version <= known.approved || !step.continues {
            return Following::Never;
        }
        all_approved &= step.approved;
        at = step.follows.filter(|before| *before < step.version);
        if at == Some(known.newest) || at == Some(known.approved) {
            break;
        }
    }
    let goes_up = line
        .first()
        .is_some_and(|first| first.version > known.newest);
    match at {
        Some(end) if goes_up && (end == known.newest || end == known.approved) => {
            if all_approved {
                Following::ByItself {
                    is_approved: end == known.approved,
                }
            } else {
                Following::AfterAYes
            }
        }
        _ => Following::Never,
    }
}

#[must_use]
pub fn is_skipped(version: u32, newest: u32, earlier: &[u32]) -> bool {
    version < newest && !earlier.contains(&version)
}
