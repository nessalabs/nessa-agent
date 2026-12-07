use crate::{
    application::SandboxError,
    domain::{InstanceKey, SandboxSpec},
};

pub enum Found<T> {
    Nothing,
    Retired,
    Live(T),
}

pub fn found<T, O: Ord>(
    listed: Vec<T>,
    retired: impl Fn(&T) -> bool,
    age: impl Fn(&T) -> O,
) -> Found<T> {
    if listed.iter().any(&retired) {
        return Found::Retired;
    }
    listed
        .into_iter()
        .min_by_key(|item| age(item))
        .map_or(Found::Nothing, Found::Live)
}

pub fn labels_match(key: &InstanceKey, spec: &SandboxSpec) -> Result<(), SandboxError> {
    if spec.labels.store != key.store
        || spec.labels.generation != key.generation
        || spec.labels.conversation != key.sandbox.conversation()
    {
        return Err(SandboxError::InvalidSpec(
            "labels name another instance key".to_owned(),
        ));
    }
    Ok(())
}

pub fn after_change(error: SandboxError) -> SandboxError {
    match error {
        SandboxError::Uncertain(detail) => SandboxError::Uncertain(detail),
        other => SandboxError::Uncertain(format!("after the change took effect: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_reads_retired_before_live_and_the_oldest_live_item() {
        let read = |items: Vec<(u32, bool)>| match found(items, |item| item.1, |item| item.0) {
            Found::Nothing => "nothing".to_owned(),
            Found::Retired => "retired".to_owned(),
            Found::Live(item) => format!("live {}", item.0),
        };
        assert_eq!(read(vec![]), "nothing");
        assert_eq!(read(vec![(3, false), (1, false), (2, false)]), "live 1");
        assert_eq!(read(vec![(1, false), (2, true)]), "retired");
    }

    #[test]
    fn an_error_after_a_change_is_uncertain() {
        assert_eq!(
            after_change(SandboxError::NotFound),
            SandboxError::Uncertain(
                "after the change took effect: no such sandbox instance or snapshot".to_owned()
            )
        );
        assert_eq!(
            after_change(SandboxError::Uncertain("lost".to_owned())),
            SandboxError::Uncertain("lost".to_owned())
        );
    }
}
