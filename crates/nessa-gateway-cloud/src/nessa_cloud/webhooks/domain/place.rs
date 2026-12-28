#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Place {
    inbox: Option<String>,
    after: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer<'a> {
    pub inbox: &'a str,
    pub orders: &'a [u64],
    pub last: u64,
    pub lost_through: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missed {
    pub first: u64,
    pub through: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    AnotherInbox(Place),
    Missed { place: Place, missed: Missed },
    Waiting,
    NothingMore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnAnswer;

impl Place {
    pub fn new(inbox: String, after: u64) -> Self {
        Self {
            inbox: Some(inbox),
            after,
        }
    }

    pub fn inbox(&self) -> Option<&str> {
        self.inbox.as_deref()
    }

    pub fn after(&self) -> u64 {
        self.after
    }

    pub fn look_at(&self, answer: Answer<'_>) -> Result<Found, NotAnAnswer> {
        if self.inbox() != Some(answer.inbox) {
            return Ok(Found::AnotherInbox(Self::new(answer.inbox.to_owned(), 0)));
        }
        let gone_through = self.gone_through(answer).ok_or(NotAnAnswer)?;
        if gone_through > self.after {
            return Ok(Found::Missed {
                place: self.done_with(gone_through),
                missed: Missed {
                    first: self.after + 1,
                    through: gone_through,
                },
            });
        }
        Ok(if answer.orders.is_empty() {
            Found::NothingMore
        } else {
            Found::Waiting
        })
    }

    pub fn done_with(&self, order: u64) -> Self {
        Self {
            inbox: self.inbox.clone(),
            after: self.after.max(order),
        }
    }

    fn gone_through(&self, answer: Answer<'_>) -> Option<u64> {
        let begins_after = self.after.max(answer.lost_through);
        let Some((&first, rest)) = answer.orders.split_first() else {
            return (begins_after <= answer.last).then_some(answer.last);
        };
        let mut before = first;
        for &order in rest {
            if order <= before || order - before != 1 {
                return None;
            }
            before = order;
        }
        (first > begins_after && before <= answer.last).then(|| first - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const MOST: u64 = 3;

    #[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
    struct World {
        inbox: u8,
        waiting: BTreeSet<u64>,
        last: u64,
        lost: u64,
        saved: (u8, u64),
        handled: BTreeSet<(u8, u64)>,
        told: BTreeSet<(u8, u64)>,
        late_confirm: Option<(u8, u64)>,
    }

    fn named(inbox: u8) -> String {
        format!("inbox{inbox}")
    }

    fn numbered(place: &Place) -> (u8, u64) {
        let inbox = place
            .inbox()
            .map_or(0, |name| name["inbox".len()..].parse().unwrap());
        (inbox, place.after())
    }

    impl World {
        fn place(&self) -> Place {
            match self.saved {
                (0, _) => Place::default(),
                (inbox, after) => Place::new(named(inbox), after),
            }
        }

        fn after_the_service_moves(&self) -> Vec<Self> {
            let mut next = Vec::new();
            if self.last < MOST {
                let mut world = self.clone();
                world.last += 1;
                world.waiting.insert(world.last);
                next.push(world);
            }
            if let Some(&oldest) = self.waiting.first() {
                let mut world = self.clone();
                world.waiting.remove(&oldest);
                world.lost = oldest;
                next.push(world);
            }
            if self.inbox == 1 {
                next.push(Self {
                    inbox: 2,
                    waiting: BTreeSet::new(),
                    last: 0,
                    lost: 0,
                    ..self.clone()
                });
            }
            if let Some((inbox, through)) = self.late_confirm {
                let mut world = self.clone();
                world.late_confirm = None;
                if inbox == world.inbox {
                    world.waiting.retain(|&order| order > through);
                }
                next.push(world);
            }
            if self.saved.1 > 0 && self.late_confirm.is_none() {
                let mut world = self.clone();
                world.saved.1 -= 1;
                next.push(world);
            }
            next
        }

        fn stops_of_one_round(&self, most_in_one_answer: usize) -> Vec<Self> {
            let mut stops = Vec::new();
            let mut world = self.clone();
            loop {
                let orders: Vec<u64> = world
                    .waiting
                    .iter()
                    .copied()
                    .filter(|&order| order > world.saved.1)
                    .take(most_in_one_answer)
                    .collect();
                let name = named(world.inbox);
                let answer = Answer {
                    inbox: &name,
                    orders: &orders,
                    last: world.last,
                    lost_through: world.lost,
                };
                match world.place().look_at(answer).unwrap() {
                    Found::AnotherInbox(place) => {
                        world.saved = numbered(&place);
                        stops.push(world.clone());
                        continue;
                    }
                    Found::Missed { place, missed } => {
                        world.saved = numbered(&place);
                        for order in missed.first..=missed.through {
                            assert!(!world.waiting.contains(&order), "{order} still waits");
                            world.told.insert((world.inbox, order));
                        }
                        stops.push(world.clone());
                    }
                    Found::NothingMore => return stops,
                    Found::Waiting => {}
                }
                for order in orders {
                    world.handled.insert((world.inbox, order));
                    stops.push(world.clone());
                    world.saved = numbered(&world.place().done_with(order));
                    stops.push(world.clone());
                }
                world.late_confirm = Some(world.saved);
                stops.push(world.clone());
            }
        }

        fn keeps_the_rules(&self) {
            for order in 1..=self.last {
                assert!(
                    self.waiting.contains(&order)
                        || order <= self.lost
                        || self.handled.contains(&(self.inbox, order)),
                    "webhook {order} went missing"
                );
            }
            let (inbox, after) = self.saved;
            for order in 1..=after {
                let webhook = (inbox, order);
                assert!(
                    self.handled.contains(&webhook) || self.told.contains(&webhook),
                    "the place passed {order} unseen"
                );
            }
        }
    }

    #[test]
    fn spec_nchook_004_every_order_of_stops_loses_no_webhook() {
        let start = World {
            inbox: 1,
            ..World::default()
        };
        let mut seen = BTreeSet::from([start.clone()]);
        let mut open = vec![start];
        while let Some(world) = open.pop() {
            world.keeps_the_rules();
            let next = world
                .after_the_service_moves()
                .into_iter()
                .chain(world.stops_of_one_round(1))
                .chain(world.stops_of_one_round(2));
            for one in next {
                if seen.insert(one.clone()) {
                    open.push(one);
                }
            }
        }
        assert!(seen
            .iter()
            .any(|world| world.inbox == 2 && world.saved == (2, MOST) && world.told.is_empty()));
        assert!(seen.iter().any(|world| !world.told.is_empty()));
    }

    #[test]
    fn spec_nchook_004_an_answer_with_a_gap_or_a_repeat_inside_is_refused() {
        let place = Place::new("inbox1".to_owned(), 4);
        let answer = |orders, last, lost_through| {
            place.look_at(Answer {
                inbox: "inbox1",
                orders,
                last,
                lost_through,
            })
        };
        assert_eq!(answer(&[5, 6], 9, 0), Ok(Found::Waiting));
        assert_eq!(answer(&[], 4, 0), Ok(Found::NothingMore));
        for (orders, last, lost_through, through) in [
            (&[7, 8][..], 9, 6, 6),
            (&[7], 9, 0, 6),
            (&[8], 9, 6, 7),
            (&[], 9, 0, 9),
            (&[], 9, 9, 9),
        ] {
            assert_eq!(
                answer(orders, last, lost_through),
                Ok(Found::Missed {
                    place: Place::new("inbox1".to_owned(), through),
                    missed: Missed { first: 5, through },
                })
            );
        }
        assert_eq!(place.done_with(3), place);
        for (orders, last, lost_through) in [
            (&[4, 5][..], 9, 0),
            (&[6, 5], 9, 0),
            (&[5, 5], 9, 0),
            (&[5, 6], 5, 0),
            (&[5], 9, 5),
            (&[5, 8], 9, 0),
            (&[7, 9], 9, 6),
            (&[], 5, 6),
            (&[], 3, 0),
        ] {
            assert_eq!(answer(orders, last, lost_through), Err(NotAnAnswer));
        }
    }
}
