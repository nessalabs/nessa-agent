const NAMES_IN_A_LIFETIME: u32 = 20;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Lifetime(u32);

impl Lifetime {
    pub const fn new(seed: u32) -> Self {
        Self(seed)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct OpenSetup {
    made: u64,
    open: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Admission {
    Taken,
    NotOpen,
    MovedOn,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Begun {
    pub setup: u64,
    pub left: Option<u64>,
}

impl OpenSetup {
    pub fn of(life: Lifetime) -> Self {
        Self {
            made: u64::from(life.0) << NAMES_IN_A_LIFETIME,
            open: None,
        }
    }

    pub fn open(&self) -> Option<u64> {
        self.open
    }

    pub fn begin(self) -> (Self, Begun) {
        let setup = self.made + 1;
        (
            Self {
                made: setup,
                open: Some(setup),
            },
            Begun {
                setup,
                left: self.open,
            },
        )
    }

    pub fn admits(&self, setup: u64) -> Admission {
        match self.open {
            None => Admission::NotOpen,
            Some(open) if open == setup => Admission::Taken,
            Some(_) => Admission::MovedOn,
        }
    }

    pub fn close(self, setup: u64) -> (Self, Option<u64>) {
        if self.open == Some(setup) {
            (Self { open: None, ..self }, Some(setup))
        } else {
            (self, None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[derive(Clone, Debug)]
    struct Walk {
        desk: OpenSetup,
        ever: BTreeSet<u64>,
        left: BTreeSet<u64>,
    }

    fn check(walk: &Walk) {
        let open: BTreeSet<u64> = walk.desk.open().into_iter().collect();
        assert!(open.is_subset(&walk.ever), "{walk:?}");
        assert!(
            open.is_disjoint(&walk.left),
            "an open setup was left: {walk:?}"
        );
        let over: BTreeSet<u64> = walk.ever.difference(&open).copied().collect();
        assert_eq!(over, walk.left, "every setup that is over was left once");
        for setup in 0..=walk.ever.len() as u64 + 1 {
            let wanted = match walk.desk.open() {
                None => Admission::NotOpen,
                Some(open) if open == setup => Admission::Taken,
                Some(_) => Admission::MovedOn,
            };
            assert_eq!(walk.desk.admits(setup), wanted, "{walk:?}");
            if walk.left.contains(&setup) {
                assert_ne!(wanted, Admission::Taken, "a left setup took a press");
            }
        }
    }

    fn steps(walk: &Walk) -> Vec<Walk> {
        let mut next = Vec::new();
        let (desk, begun) = walk.desk.begin();
        let mut after = walk.clone();
        after.desk = desk;
        assert!(
            after.ever.insert(begun.setup),
            "a setup name was used twice"
        );
        assert_eq!(begun.left, walk.desk.open());
        if let Some(left) = begun.left {
            assert!(after.left.insert(left), "a setup was left twice");
        }
        next.push(after);
        for setup in 0..=walk.ever.len() as u64 + 1 {
            let (desk, left) = walk.desk.close(setup);
            let mut after = walk.clone();
            after.desk = desk;
            assert_eq!(left, (walk.desk.open() == Some(setup)).then_some(setup));
            if let Some(left) = left {
                assert!(after.left.insert(left), "a setup was left twice");
            }
            next.push(after);
        }
        next
    }

    #[test]
    fn spec_awsdep_016_every_walk_keeps_one_open_setup_and_refuses_presses_for_any_other() {
        let mut frontier = vec![Walk {
            desk: OpenSetup::of(Lifetime::new(0)),
            ever: BTreeSet::new(),
            left: BTreeSet::new(),
        }];
        let mut walked = 0;
        for _ in 0..6 {
            let mut following = Vec::new();
            for walk in &frontier {
                check(walk);
                walked += 1;
                following.extend(steps(walk));
            }
            frontier = following;
        }
        frontier.iter().for_each(check);
        assert!(walked > 500, "{walked} walks");
    }

    #[test]
    fn spec_awsdep_016_setups_of_two_gateway_lifetimes_never_share_a_name() {
        let named = |seed: u32| -> BTreeSet<u64> {
            let mut desk = OpenSetup::of(Lifetime::new(seed));
            (0..2000)
                .map(|_| {
                    let (next, begun) = desk.begin();
                    desk = next;
                    begun.setup
                })
                .collect()
        };
        let seeds = [0, 1, 2, 77, u32::MAX - 1, u32::MAX];
        for (at, one) in seeds.iter().enumerate() {
            let names = named(*one);
            assert_eq!(names.len(), 2000);
            assert!(
                names.iter().all(|name| *name < (1 << 53)),
                "a window can hold every name exactly"
            );
            for other in &seeds[at + 1..] {
                assert!(names.is_disjoint(&named(*other)), "{one} and {other}");
            }
        }
    }
}
