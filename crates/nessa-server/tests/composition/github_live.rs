use super::*;

#[test]
fn a_choice_the_relay_refuses_keeps_what_the_person_can_do_about_it() {
    for (failure, told) in [
        (Failure::Capacity, NotChosen::Full),
        (Failure::VaultLocked, NotChosen::VaultLocked),
        (Failure::Storage, NotChosen::Lost),
        (Failure::Offline, NotChosen::Refused),
        (Failure::Forbidden, NotChosen::Refused),
        (Failure::CredentialsUnavailable, NotChosen::Refused),
    ] {
        assert_eq!(not_chosen(failure), told);
    }
}
