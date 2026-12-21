//! Where an app's save is kept, before any store is asked.
use super::*;

/// A retried save names the chat its first attempt made, so the person
/// gets one chat and one artifact; another request or another app does not.
#[test]
fn spec_plugin_010_a_retried_save_names_the_same_chat() {
    let first = save_chat("org", "app:person:notes", "r-1").unwrap();
    assert_eq!(save_chat("org", "app:person:notes", "r-1").unwrap(), first);
    assert_ne!(save_chat("org", "app:person:notes", "r-2").unwrap(), first);
    assert_ne!(save_chat("org", "app:person:other", "r-1").unwrap(), first);
    assert_ne!(
        save_chat("other", "app:person:notes", "r-1").unwrap(),
        first
    );
}
