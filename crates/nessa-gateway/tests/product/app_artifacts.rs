use super::*;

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

#[test]
fn spec_plugin_010_the_longest_request_still_creates_its_chat() {
    let longest = "r".repeat(MAX_REQUEST_ID_BYTES);
    let chat = save_chat("org", "app:person:notes", &longest).unwrap();
    assert!(chat_action(&chat).len() <= Conversation::MAX_CREATOR_CONTEXT_BYTES);
    assert!(longest.len() <= Conversation::MAX_CREATOR_CONTEXT_BYTES);
}
