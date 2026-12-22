#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldedName(String);

impl FoldedName {
    pub fn of(name: &str) -> Self {
        Self(
            name.to_lowercase()
                .replace('ς', "σ")
                .replace('\0', "\u{fffd}"),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn holds(&self, part: &Self) -> bool {
        self.0.contains(&part.0)
    }
}
