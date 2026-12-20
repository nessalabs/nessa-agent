#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Initiator(String);

impl Initiator {
    pub fn operator(login: &str) -> Option<Self> {
        let login = login.trim();
        (!login.is_empty() && !login.chars().any(char::is_control))
            .then(|| Self(format!("operator:{login}")))
    }

    pub fn recorded(initiator: &str) -> Option<Self> {
        initiator.strip_prefix("operator:").and_then(Self::operator)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::Initiator;

    #[test]
    fn operator_trims_and_rejects_blank_or_control_chars() {
        let ok = Initiator::operator("  alice  ").unwrap();
        assert_eq!(ok.as_str(), "operator:alice");
        assert_eq!(Initiator::recorded("operator:alice"), Some(ok));
        assert!(Initiator::operator("   ").is_none());
        assert!(Initiator::operator("alice\nbob").is_none());
        assert!(Initiator::recorded("system:alice").is_none());
    }
}
