pub fn parse_sha256_hex(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return None;
    }
    let mut bytes = [0u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

pub fn format_sha256_hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideState {
    None,
    Applied { sha256: String },
    Invalid { problem: String },
}

impl OverrideState {
    pub const PROBLEM_BYTES: usize = 512;

    pub fn invalid(problem: impl Into<String>) -> Self {
        let mut problem = problem.into();
        if problem.len() > Self::PROBLEM_BYTES {
            let mut end = Self::PROBLEM_BYTES;
            while !problem.is_char_boundary(end) {
                end -= 1;
            }
            problem.truncate(end);
        }
        if problem.is_empty() {
            problem.push_str("override.json is invalid");
        }
        Self::Invalid { problem }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Applied { .. } => "applied",
            Self::Invalid { .. } => "invalid",
        }
    }

    pub fn problem(&self) -> Option<&str> {
        match self {
            Self::Invalid { problem } => Some(problem),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_round_trips_and_rejects_uppercase_or_short() {
        let bytes = [0xab; 32];
        let hex = format_sha256_hex(&bytes);
        assert_eq!(hex.len(), 64);
        assert_eq!(parse_sha256_hex(&hex), Some(bytes));
        assert_eq!(parse_sha256_hex(&hex.to_uppercase()), None);
        assert_eq!(parse_sha256_hex(&hex[..62]), None);
    }

    #[test]
    fn override_state_truncates_safely_and_defaults_empty() {
        let empty = OverrideState::invalid("");
        assert_eq!(empty.name(), "invalid");
        assert_eq!(empty.problem(), Some("override.json is invalid"));

        let long = "é".repeat(300);
        let truncated = OverrideState::invalid(long);
        let text = truncated.problem().unwrap();
        assert!(text.len() <= OverrideState::PROBLEM_BYTES);
        assert!(text.chars().all(|c| c == 'é'));
    }
}
