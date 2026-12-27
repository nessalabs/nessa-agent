#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetirementRefusal {
    DataMissing,
    NotConfirmed,
}

impl RetirementRefusal {
    pub fn name(self) -> &'static str {
        match self {
            Self::DataMissing => "data_missing",
            Self::NotConfirmed => "not_confirmed",
        }
    }

    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("data_missing") => Self::DataMissing,
            _ => Self::NotConfirmed,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/gateway/infrastructure/retirement_refusal.rs"]
mod tests;
