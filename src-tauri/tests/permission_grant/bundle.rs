use std::path::Path;

use super::{bundle_of, name_of};
use nessa_permission_grant_core::Holder;

#[test]
fn spec_permgrant_014_the_helper_is_dragged_and_not_nessa() {
    let nessa = tempfile::tempdir().unwrap();
    assert_eq!(
        bundle_of(Holder::Nessa, nessa.path()).as_deref(),
        Some(nessa.path())
    );
    assert_eq!(bundle_of(Holder::MessagesHelper, nessa.path()), None);
    let helper = nessa
        .path()
        .join("Contents/Resources/runtime/Nessa Messages.app");
    std::fs::create_dir_all(&helper).unwrap();
    assert_eq!(
        bundle_of(Holder::MessagesHelper, nessa.path()),
        Some(helper)
    );
}

#[test]
fn spec_permgrant_013_the_card_names_the_app_it_hands_over() {
    assert_eq!(name_of(Some(Path::new("/Applications/Nessa.app"))), "Nessa");
    assert_eq!(name_of(None), "Nessa");
}
