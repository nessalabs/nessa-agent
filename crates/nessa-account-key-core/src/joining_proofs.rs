use crate::Joining;

fn any() -> Joining<u8> {
    if kani::any() {
        Joining::Asked
    } else {
        Joining::Answered {
            answer: kani::any(),
            confirmed: kani::any(),
        }
    }
}

#[kani::proof]
fn proof_acctkey_002_the_first_answer_stays() {
    let before = any();
    let after = before.clone().reads(kani::any());
    kani::cover!(before == Joining::Asked);
    kani::cover!(before != Joining::Asked);
    assert!(after.may_show());
    if before != Joining::Asked {
        assert!(after == before);
    } else {
        assert!(!matches!(
            after,
            Joining::Answered {
                confirmed: true,
                ..
            }
        ));
    }
}

#[kani::proof]
fn proof_acctkey_003_in_only_after_the_person_confirmed_and_with_the_answered_key() {
    let before = any();
    let same: bool = kani::any();
    let was_confirmed = matches!(
        before,
        Joining::Answered {
            confirmed: true,
            ..
        }
    );
    let after = before.confirms(same);
    let opened: u8 = kani::any();
    let is_in = after.is_in_with(&opened);
    kani::cover!(is_in);
    kani::cover!(!is_in);
    if is_in {
        assert!(same || was_confirmed);
        assert!(matches!(after, Joining::Answered { answer, .. } if answer == opened));
    }
}
