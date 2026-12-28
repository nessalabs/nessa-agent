use nessa_auth::{domain::PersonName, domain::MAX_PERSON_NAME_CHARS};

pub(super) fn account_name() -> String {
    named([full_name(), login_name()])
}

pub(super) fn login() -> Option<String> {
    login_name()
}

fn named(candidates: [Option<String>; 2]) -> String {
    candidates
        .into_iter()
        .flatten()
        .map(|name| {
            name.chars()
                .filter(|character| !character.is_control())
                .take(MAX_PERSON_NAME_CHARS)
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .find(|name| PersonName::new(name.clone()).is_ok())
        .unwrap_or_else(|| "Owner".to_owned())
}

#[cfg(unix)]
fn account_entry(field: fn(&libc::passwd) -> *const libc::c_char) -> Option<String> {
    // SAFETY: getpwuid returns a pointer into static storage or null; it is read at once, on this thread.
    unsafe {
        let entry = libc::getpwuid(libc::getuid());
        if entry.is_null() {
            return None;
        }
        let pointer = field(&*entry);
        if pointer.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr(pointer)
            .to_str()
            .ok()
            .map(str::to_owned)
    }
}

#[cfg(unix)]
fn full_name() -> Option<String> {
    account_entry(|entry| entry.pw_gecos)
        .and_then(|gecos| gecos.split(',').next().map(str::to_owned))
}

#[cfg(unix)]
fn login_name() -> Option<String> {
    account_entry(|entry| entry.pw_name)
}

#[cfg(not(unix))]
fn full_name() -> Option<String> {
    None
}

#[cfg(not(unix))]
fn login_name() -> Option<String> {
    std::env::var("USERNAME").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_name_comes_first_then_the_login_then_owner() {
        assert_eq!(
            named([Some("Ada Lovelace".into()), Some("ada".into())]),
            "Ada Lovelace"
        );
        assert_eq!(named([Some("  ".into()), Some("ada".into())]), "ada");
        assert_eq!(named([None, None]), "Owner");
        assert_eq!(named([Some("x".repeat(80)), None]).chars().count(), 64);
    }
}
