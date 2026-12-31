/// The names [`is_github_repository`] takes, as a JSON Schema pattern. It
/// cannot leave out the names `.` and `..`, which the rule refuses.
pub const GITHUB_REPOSITORY_PATTERN: &str = "^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$";

/// Whether `owner` and `name` can name a repository on GitHub, so that each is
/// one segment of an address and nothing else.
///
/// # Examples
///
/// ```
/// use nessa_types::github_repository::is_github_repository;
///
/// assert!(is_github_repository("nessalabs", "nessa-agent"));
/// assert!(!is_github_repository("nessalabs", ".."));
/// assert!(!is_github_repository("-nessalabs", "nessa-agent"));
/// ```
pub fn is_github_repository(owner: &str, name: &str) -> bool {
    let owner_ok = owner.len() <= 39
        && owner.starts_with(|first: char| first.is_ascii_alphanumeric())
        && owner
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    let name_ok = (1..=100).contains(&name.len())
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    owner_ok && name_ok
}
