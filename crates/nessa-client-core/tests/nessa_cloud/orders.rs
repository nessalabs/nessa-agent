use super::*;
use crate::nessa_cloud::domain::{PhoneIdentity, PhoneRecord, Replaced, Standing};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
enum Step {
    SignsIn(&'static str),
    FinishesTooLate(&'static str),
    LosesTheAnswer(&'static str),
    LosesTheRequest(&'static str),
    ArrivesLate,
    SignsOut,
    IsRefused,
    IsRefusedLate,
    Renews,
    Leaves,
}

const STEPS: [Step; 14] = [
    Step::SignsIn(ANN),
    Step::SignsIn(BEN),
    Step::FinishesTooLate(ANN),
    Step::FinishesTooLate(BEN),
    Step::LosesTheAnswer(ANN),
    Step::LosesTheAnswer(BEN),
    Step::LosesTheRequest(ANN),
    Step::LosesTheRequest(BEN),
    Step::ArrivesLate,
    Step::SignsOut,
    Step::IsRefused,
    Step::IsRefusedLate,
    Step::Renews,
    Step::Leaves,
];

struct Walk {
    service: StandInCloud,
    card: DeviceCard,
    visited: usize,
}

#[derive(Clone)]
struct Place {
    record: PhoneRecord,
    listed: BTreeSet<(String, String)>,
    earlier: Vec<String>,
    lost: BTreeSet<String>,
    late: Vec<&'static str>,
}

impl Place {
    fn is_listed(&self, token: &DeviceToken) -> bool {
        let row = (token.account().to_owned(), token.sign_in().to_owned());
        self.listed.contains(&row)
    }
}

impl Walk {
    fn finishes(&self, place: &mut Place, account: &str) -> DeviceToken {
        let token = self.service.sign_in(account, &self.card);
        place.listed.retain(|(owner, _)| owner != account);
        place
            .listed
            .insert((account.to_owned(), token.sign_in().to_owned()));
        token
    }

    fn step(&self, before: &Place, step: Step) -> Place {
        let mut place = before.clone();
        let record = before.record.clone();
        let current = record.token().cloned();
        place.record = match step {
            Step::SignsIn(account) => {
                let token = self.finishes(&mut place, account);
                place.earlier.push(token.sign_in().to_owned());
                record.signed_in(token)
            }
            Step::FinishesTooLate(account) => {
                let token = self.finishes(&mut place, account);
                record.given_up(token)
            }
            Step::LosesTheAnswer(account) => {
                let token = self.finishes(&mut place, account);
                place.lost.insert(token.sign_in().to_owned());
                record.finishes(START_MS)
            }
            Step::LosesTheRequest(account) => {
                place.late.push(account);
                record.finishes(START_MS)
            }
            Step::ArrivesLate => {
                for account in std::mem::take(&mut place.late) {
                    let token = self.finishes(&mut place, account);
                    place.lost.insert(token.sign_in().to_owned());
                }
                record
            }
            Step::SignsOut => record.signed_out(),
            Step::IsRefused => match current {
                Some(token) => {
                    place
                        .listed
                        .retain(|(_, sign_in)| sign_in != token.sign_in());
                    let next = record.refused(token.sign_in());
                    if !before.is_listed(&token) {
                        assert_eq!(next.standing, Standing::SignedOut);
                    }
                    next
                }
                None => record,
            },
            Step::IsRefusedLate => {
                let now = current.map(|token| token.sign_in().to_owned());
                let standing = record.standing.clone();
                let mut next = record;
                for sign_in in place
                    .earlier
                    .iter()
                    .filter(|one| Some(*one) != now.as_ref())
                {
                    next = next.refused(sign_in);
                }
                assert_eq!(next.standing, standing);
                next
            }
            Step::Renews => match current {
                Some(token) => record.renewed(token).unwrap(),
                None => record,
            },
            Step::Leaves => match record.leaving.first().cloned() {
                Some(token) => {
                    place
                        .listed
                        .retain(|(_, sign_in)| sign_in != token.sign_in());
                    record.left(token.sign_in())
                }
                None => record,
            },
        };
        place
    }

    fn holds(&self, place: &Place, path: &[Step]) {
        let known: BTreeSet<&str> = place
            .record
            .leaving
            .iter()
            .chain(place.record.token())
            .map(DeviceToken::sign_in)
            .collect();
        for (_, sign_in) in &place.listed {
            let is_known = known.contains(sign_in.as_str()) || place.lost.contains(sign_in);
            assert!(is_known, "{path:?}");
        }
        if let Some(token) = place.record.token() {
            let may_be_replaced = matches!(
                place.record.standing,
                Standing::SignedIn {
                    replaced: Replaced::Maybe,
                    ..
                }
            );
            assert!(place.is_listed(token) || may_be_replaced, "{path:?}");
            assert!(!place.record.leaving.contains(token), "{path:?}");
        }
    }

    fn all(&mut self, place: &Place, path: &mut Vec<Step>, left: usize) {
        self.holds(place, path);
        self.visited += 1;
        if left == 0 {
            return;
        }
        for step in STEPS {
            path.push(step);
            let next = self.step(place, step);
            self.all(&next, path, left - 1);
            path.pop();
        }
    }
}

fn start() -> (Walk, Place) {
    let identity = PhoneIdentity::new(&SystemEntropy).unwrap();
    let walk = Walk {
        service: StandInCloud::new(
            ServiceAddress::read("https://cloud.example").unwrap(),
            || START_MS,
            |_| refusal(404, not_found()),
        ),
        card: identity.card("iPhone".to_owned()).unwrap(),
        visited: 0,
    };
    let place = Place {
        record: PhoneRecord::new(identity),
        listed: BTreeSet::new(),
        earlier: vec![],
        lost: BTreeSet::new(),
        late: vec![],
    };
    (walk, place)
}

#[test]
fn spec_phonecloud_004_in_every_order_each_listed_sign_in_is_known() {
    let (mut walk, place) = start();
    walk.all(&place, &mut vec![], 4);
    assert_eq!(walk.visited, 1 + 14 + 196 + 2_744 + 38_416);
}

#[test]
fn spec_phonecloud_004_only_the_last_eight_wait_to_be_ended() {
    let (walk, mut place) = start();
    let mut given_up = vec![];
    for _ in 0..12 {
        let token = walk.finishes(&mut place, ANN);
        given_up.push(token.clone());
        place.record = place.record.given_up(token);
    }
    assert_eq!(place.record.leaving, given_up[4..]);
}
