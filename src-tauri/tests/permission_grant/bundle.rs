use std::path::Path;

use super::name_of;

#[test]
fn spec_permgrant_013_the_card_names_the_app_it_hands_over() {
    assert_eq!(name_of(Some(Path::new("/Applications/Nessa.app"))), "Nessa");
    assert_eq!(name_of(None), "Nessa");
}
