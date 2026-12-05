#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ProfileId(String);

impl ProfileId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let well_formed = value.len() == 13
            && value.starts_with("pf_")
            && value[3..]
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte));
        well_formed.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
