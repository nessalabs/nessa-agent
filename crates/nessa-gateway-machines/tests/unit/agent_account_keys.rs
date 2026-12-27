use super::*;

fn keys() -> KeychainAccountKeys {
    KeychainAccountKeys::new(CredentialNamespace::new("ci".into(), Some("one".into())).unwrap())
}

#[test]
fn each_account_has_its_own_item_beside_the_agents_stored_key() {
    let one = AgentAccountId::parse("acct_abcdefghij").unwrap();
    let two = AgentAccountId::parse("acct_abcdefghik").unwrap();
    let keys = keys();
    assert_eq!(
        keys.item(AgentId::CLAUDE, &one),
        Ok((
            "so.nessa.agent-credentials",
            "ci:one:claude-api-key-acct_abcdefghij".to_owned()
        ))
    );
    assert_ne!(
        keys.item(AgentId::CLAUDE, &one),
        keys.item(AgentId::CLAUDE, &two)
    );
    assert_eq!(
        keys.item(AgentId::CODEX, &one),
        Err(KeyFailed),
        "Codex keeps no key"
    );
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "writes a disposable item to the current macOS login keychain"]
fn a_key_round_trips_through_the_login_keychain() {
    let nonce = nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let keys = KeychainAccountKeys::new(
        CredentialNamespace::new("ci".into(), Some(format!("accounts-{nonce}"))).unwrap(),
    );
    let id = AgentAccountId::parse("acct_abcdefghij").unwrap();
    keys.write(AgentId::CLAUDE, &id, b"disposable-key").unwrap();
    let read = keys.read(AgentId::CLAUDE, &id);
    keys.delete(AgentId::CLAUDE, &id).unwrap();
    let gone = keys.read(AgentId::CLAUDE, &id);
    assert_eq!(
        read.unwrap().as_deref().map(Vec::as_slice),
        Some(&b"disposable-key"[..])
    );
    assert_eq!(gone, Ok(None));
}
