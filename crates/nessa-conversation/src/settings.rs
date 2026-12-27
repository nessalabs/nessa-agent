pub fn resolve_inherited<T>(default: T, choices: impl IntoIterator<Item = Option<T>>) -> T {
    let mut effective = default;
    for value in choices.into_iter().flatten() {
        effective = value;
    }
    effective
}

#[cfg(test)]
#[path = "../tests/settings/inheritance.rs"]
mod tests;
