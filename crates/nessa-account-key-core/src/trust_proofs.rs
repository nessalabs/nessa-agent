use crate::{trusted_devices, Card, Compared};

const MINE: u8 = 0;
const THIEF: u8 = 9;

fn honest() -> u8 {
    let key = kani::any();
    kani::assume(key != THIEF && key != MINE);
    key
}

#[kani::proof]
#[kani::unwind(5)]
fn proof_acctkey_024_nobody_unknown_is_trusted_and_a_compared_device_always_is() {
    let compared = [Compared {
        device: 1u8,
        signing: honest(),
    }];
    let signing: [u8; 3] = kani::any();
    let by: [[u8; 2]; 3] = kani::any();
    let device: [u8; 3] = kani::any();
    let cards = [0, 1, 2].map(|at: usize| Card {
        device: device[at],
        signing: signing[at],
        introduced_by: &by[at],
    });
    kani::assume(cards.iter().all(|card| {
        card.signing != THIEF
            || card
                .introduced_by
                .iter()
                .all(|by| *by == THIEF || !signing.contains(by))
    }));
    let trusted = trusted_devices(&MINE, &compared, &cards);
    kani::cover!(trusted[0] && trusted[1] && trusted[2]);
    assert_eq!(trusted.len(), cards.len());
    for (card, is_trusted) in cards.iter().zip(&trusted) {
        let is_compared = card.device == 1;
        let has_that_key = card.signing == compared[0].signing;
        if *is_trusted {
            assert!(card.signing != THIEF);
            assert!(!is_compared || has_that_key);
        }
        if is_compared && has_that_key && card.introduced_by.contains(&card.signing) {
            assert!(*is_trusted);
        }
        let by_somebody_trusted = cards
            .iter()
            .zip(&trusted)
            .any(|(one, stands)| *stands && card.introduced_by.contains(&one.signing));
        if by_somebody_trusted && !is_compared {
            assert!(*is_trusted);
        }
        if !cards
            .iter()
            .any(|one| one.device == 1 && one.signing == compared[0].signing)
        {
            assert!(!*is_trusted);
        }
    }
}
