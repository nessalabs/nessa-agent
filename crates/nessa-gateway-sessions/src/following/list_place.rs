use nessa_auth_ports::domain::Owner;
use nessa_gateway_follows::Place;
use sha2::{Digest, Sha256};

const MOST_MARKS_BYTES: usize = 320;

pub(super) struct Reach(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Position {
    pub incarnation: String,
    pub marks: Vec<u64>,
}

#[derive(Default)]
pub(super) struct Places {
    given: u64,
    kept: Option<(Place, Position)>,
}

impl Reach {
    pub fn new<'a>(
        owners: &[Owner],
        archived: bool,
        reader: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let mut hash = Sha256::new();
        let mut add = |part: &str| {
            hash.update((part.len() as u64).to_be_bytes());
            hash.update(part);
        };
        add(if archived { "archived" } else { "current" });
        for owner in owners {
            add(owner.organization().as_str());
            add(owner.subject().kind());
            add(owner.subject().id());
        }
        add("read by");
        reader.into_iter().for_each(add);
        let sum = hash.finalize();
        Self(sum[..8].iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl Places {
    pub fn give(&mut self, reach: &Reach, position: Position) -> Place {
        let place = self.on_the_way(reach, &position);
        self.kept = Some((place.clone(), position));
        place
    }

    pub fn on_the_way(&mut self, reach: &Reach, position: &Position) -> Place {
        written(reach, position).unwrap_or_else(|| {
            self.given += 1;
            Place::new(format!("{}/~{}", reach.0, self.given))
        })
    }

    pub fn read(&self, reach: &Reach, catalogues: usize, place: &Place) -> Option<Position> {
        if let Some((kept, position)) = &self.kept {
            if kept == place && place.as_str().starts_with(&format!("{}/", reach.0)) {
                return Some(position.clone());
            }
        }
        let mut parts = place.as_str().split('/');
        let (known, incarnation, marks) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || known != reach.0 || incarnation.is_empty() {
            return None;
        }
        let marks: Vec<u64> = marks
            .split('.')
            .map(|mark| {
                mark.parse()
                    .ok()
                    .filter(|mark| i64::try_from(*mark).is_ok())
            })
            .collect::<Option<_>>()?;
        (marks.len() == catalogues).then(|| Position {
            incarnation: incarnation.to_owned(),
            marks,
        })
    }
}

fn written(Reach(reach): &Reach, position: &Position) -> Option<Place> {
    let marks: Vec<_> = position.marks.iter().map(u64::to_string).collect();
    let marks = marks.join(".");
    (marks.len() <= MOST_MARKS_BYTES)
        .then(|| Place::new(format!("{reach}/{}/{marks}", position.incarnation)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth_ports::domain::{OrganizationId, PrincipalId};

    fn owner(person: &str) -> Owner {
        Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new(person).unwrap(),
        )
    }

    fn at(marks: &[u64]) -> Position {
        Position {
            incarnation: "i1".into(),
            marks: marks.to_vec(),
        }
    }

    #[test]
    fn a_place_is_read_back_only_for_what_it_was_given_for() {
        let two = [owner("a"), owner("b")];
        let reach = Reach::new(&two, false, ["me"]);
        let mut places = Places::default();
        let place = places.give(&reach, at(&[7, 9]));
        let fresh = Places::default();
        assert_eq!(fresh.read(&reach, 2, &place), Some(at(&[7, 9])));
        assert_eq!(fresh.read(&reach, 1, &place), None);
        for other in [
            Reach::new(&two, true, ["me"]),
            Reach::new(&two, false, ["you"]),
            Reach::new(&two, false, ["me", "too"]),
            Reach::new(&two[..1], false, ["me"]),
            Reach::new(&[owner("b"), owner("a")], false, ["me"]),
        ] {
            assert_eq!(fresh.read(&other, 2, &place), None);
        }
        let too_far = format!("{}/i1/1.{}", reach.0, u64::MAX);
        for foreign in ["", "x", "x/y/1.2", "~1", "//", "a/b/c/d", &too_far] {
            assert_eq!(fresh.read(&reach, 2, &Place::new(foreign)), None);
        }
    }

    #[test]
    fn marks_too_many_for_a_place_count_in_the_follow_that_gave_it() {
        let owners: Vec<_> = (0..300).map(|n| owner(&format!("p{n}"))).collect();
        let reach = Reach::new(&owners, false, ["me"]);
        let marks = at(&vec![1_000_000; 300]);
        let mut places = Places::default();
        let first = places.give(&reach, marks.clone());
        assert!(first.as_str().len() < 64);
        let on_the_way = [(); 2].map(|()| places.on_the_way(&reach, &marks));
        assert_ne!(on_the_way[0], on_the_way[1], "each change leads on");
        assert_eq!(places.read(&reach, 300, &on_the_way[1]), None);
        assert_eq!(places.read(&reach, 300, &first), Some(marks.clone()));
        let second = places.give(&reach, marks.clone());
        assert_eq!(places.read(&reach, 300, &second), Some(marks));
        assert_eq!(places.read(&reach, 300, &first), None);
        let other = Reach::new(&owners, false, ["you"]);
        assert_eq!(places.read(&other, 300, &second), None);
        assert_eq!(Places::default().read(&reach, 300, &second), None);
    }
}
