#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live {
    pub version: Option<u32>,
    pub since_ms: u64,
    pub went_back: bool,
}

pub fn is_wanted(newest: u32, saved_at_ms: u64, live: Live) -> bool {
    let is_newer = live.version.is_none_or(|version| newest > version);
    is_newer && (!live.went_back || saved_at_ms > live.since_ms)
}

#[cfg(test)]
mod tests {
    use super::{is_wanted, Live};

    #[test]
    fn spec_pagepub_025_going_back_holds_until_a_version_is_saved_after_it() {
        let back = Live {
            version: Some(3),
            since_ms: 100,
            went_back: true,
        };
        assert!(!is_wanted(7, 99, back));
        assert!(!is_wanted(7, 100, back));
        assert!(is_wanted(8, 101, back));
        let unknown = Live {
            version: None,
            ..back
        };
        assert!(!is_wanted(7, 99, unknown));
        assert!(is_wanted(8, 101, unknown));
    }

    #[test]
    fn spec_pagepub_025_only_a_newer_version_is_wanted() {
        let live = Live {
            version: Some(3),
            since_ms: 100,
            went_back: false,
        };
        assert!(is_wanted(4, 0, live));
        assert!(!is_wanted(3, 101, live));
        assert!(!is_wanted(2, 101, live));
    }
}
