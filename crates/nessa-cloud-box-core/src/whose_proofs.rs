use crate::{whose, Claims, Saved, Whose};

fn claims() -> Claims {
    Claims {
        key_given_up: kani::any(),
        box_with_its_key: match kani::any::<u8>() {
            0 => Some(Saved::NoMachineYet),
            1 => Some(Saved::ThisMachine),
            2 => Some(Saved::AnotherMachine),
            _ => None,
        },
        box_with_its_id: kani::any(),
        chat: kani::any(),
    }
}

#[kani::proof]
fn proof_boxmachine_004_only_a_given_up_key_is_swept() {
    let claims = claims();
    let whose = whose(claims);
    kani::cover!(whose == Whose::NobodysAnyMore);
    kani::cover!(whose == Whose::Boxs);
    kani::cover!(whose == Whose::ExtraOfABox);
    kani::cover!(whose == Whose::Chats);
    kani::cover!(whose == Whose::Unknown);
    assert!((whose == Whose::NobodysAnyMore) == claims.key_given_up);
    let ours = claims.box_with_its_key.is_some() || claims.box_with_its_id || claims.chat;
    assert!((whose == Whose::Unknown) == (!claims.key_given_up && !ours));
}
