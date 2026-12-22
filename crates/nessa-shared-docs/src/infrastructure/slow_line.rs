use std::time::Duration;

const SLOWEST_BYTES_A_SECOND: usize = 32 * 1024;
const TO_BEGIN: Duration = Duration::from_secs(60);

pub(super) const fn time_to_carry(bytes: usize) -> Duration {
    TO_BEGIN.saturating_add(Duration::from_secs((bytes / SLOWEST_BYTES_A_SECOND) as u64))
}

#[cfg(test)]
mod tests {
    use super::time_to_carry;

    #[test]
    fn spec_shareddoc_018_larger_gets_longer() {
        assert_eq!(time_to_carry(0).as_secs(), 60);
        assert_eq!(time_to_carry(25 * 1024 * 1024).as_secs(), 60 + 800);
    }
}
