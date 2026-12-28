//! What a host sees of the session record store.

mod session_storage;

#[test]
fn bundled_standard_sqlite_version_meets_security_floor() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    let cipher_version: Option<String> = connection
        .pragma_query_value(None, "cipher_version", |row| row.get(0))
        .ok();
    assert!(
        cipher_version.is_none(),
        "expected standard bundled SQLite without SQLCipher, got cipher_version={cipher_version:?}"
    );
    let sqlite_version: String = connection
        .query_row("SELECT sqlite_version()", [], |row| row.get(0))
        .unwrap();
    let parts: Vec<u32> = sqlite_version
        .split('.')
        .map(|part| part.parse::<u32>().unwrap())
        .collect();
    assert!(
        parts.len() >= 3 && (parts[0], parts[1], parts[2]) >= (3, 54, 1),
        "unexpected standard sqlite_version={sqlite_version}"
    );
}
