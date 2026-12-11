#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogSource {
    Baseline,
    Remote,
}

impl CatalogSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Remote => "remote",
        }
    }
}
