use super::SignInDoor;

fn any_door() -> SignInDoor {
    let mut door = SignInDoor::default();
    for _ in 0..kani::any_where(|steps: &u8| *steps <= 4) {
        let next = match kani::any::<u8>() % 5 {
            0 => door.opens(),
            1 => door.enters(kani::any()),
            2 => Some(door.leaves(kani::any())),
            3 => Some(door.shuts()),
            _ => Some(door.forgets()),
        };
        door = next.unwrap_or(door);
    }
    door
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_keyrun_013_only_the_pass_of_now_gets_in_and_nobody_through_a_shut_door() {
    let door = any_door();
    let pass = kani::any();
    kani::cover!(door.enters(pass).is_some() && door.is_held());
    kani::cover!(door.is_shut() && door.is_held());
    if door.enters(pass).is_some() {
        assert!(!door.is_shut() && door.number() == Some(pass));
    }
    assert!(door.shuts().enters(pass).is_none());
    assert!(door.forgets().enters(pass).is_none());
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_keyrun_013_a_pass_of_an_earlier_sign_in_never_gets_in_again() {
    let door = any_door();
    let earlier = door.number();
    kani::assume(earlier.is_some());
    let later = if kani::any() { door } else { door.forgets() };
    kani::cover!(door.is_held() && later != door && later.opens().is_some());
    if let Some(later) = later.opens() {
        assert!(later.number() > earlier);
        assert!(later.enters(earlier.unwrap()).is_none());
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_keyrun_013_a_shut_door_is_held_until_everybody_left() {
    let door = any_door();
    let pass = kani::any();
    kani::cover!(door.enters(pass).is_some() && door.is_held());
    kani::cover!(door.enters(pass).is_some() && !door.is_held());
    if let Some(inside) = door.enters(pass) {
        let shut = inside.shuts();
        assert!(shut.is_held() && shut.is_shut());
        assert!(shut.leaves(pass).is_held() == door.is_held());
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_keyrun_013_who_held_an_earlier_sign_in_lets_go_of_nothing_now() {
    let door = any_door();
    let earlier = kani::any();
    if let Some(later) = door.opens() {
        kani::assume(Some(earlier) < later.number());
        kani::cover!(door.is_held() && door.number() == Some(earlier));
        assert!(later.leaves(earlier) == later);
    }
}
