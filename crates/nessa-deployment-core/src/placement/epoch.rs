use super::PlacementValueError;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PlacementEpoch(u64);

impl PlacementEpoch {
    pub const FIRST: Self = Self(1);

    pub fn new(value: u64) -> Result<Self, PlacementValueError> {
        if value == 0 {
            return Err(PlacementValueError::ZeroEpoch);
        }
        Ok(Self(value))
    }

    pub fn parse(text: &str) -> Result<Self, PlacementValueError> {
        let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        if !digits || text.starts_with('0') {
            return Err(PlacementValueError::NotAnEpoch);
        }
        let value = text
            .parse::<u64>()
            .map_err(|_| PlacementValueError::NotAnEpoch)?;
        Self::new(value)
    }

    pub fn next(self) -> Result<Self, PlacementValueError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(PlacementValueError::EpochExhausted)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for PlacementEpoch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_epoch_is_spelled_one_way() {
        assert_eq!(PlacementEpoch::parse("7").unwrap().get(), 7);
        assert_eq!(
            PlacementEpoch::parse("18446744073709551615").unwrap().get(),
            u64::MAX
        );
        for bad in [
            "",
            "0",
            "07",
            "+7",
            "-1",
            "7 ",
            "1e3",
            "18446744073709551616",
        ] {
            assert!(PlacementEpoch::parse(bad).is_err(), "{bad}");
        }
        assert!(PlacementEpoch::new(u64::MAX).unwrap().next().is_err());
        assert_eq!(PlacementEpoch::FIRST.next().unwrap().to_string(), "2");
    }
}
