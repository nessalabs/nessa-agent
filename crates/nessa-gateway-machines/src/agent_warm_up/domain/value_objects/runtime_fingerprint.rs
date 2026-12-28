use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeFingerprint {
    provider: String,
    model: String,
    configuration: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeFingerprintError {
    Empty,
    TooLong,
}
impl fmt::Display for RuntimeFingerprintError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "runtime fingerprint provider and model must not be empty",
            Self::TooLong => "runtime fingerprint parts must be at most 4096 bytes",
        })
    }
}
impl std::error::Error for RuntimeFingerprintError {}

const MAX_PART_BYTES: usize = 4096;

impl RuntimeFingerprint {
    pub fn new(
        provider: &str,
        model: &str,
        configuration: &str,
    ) -> Result<Self, RuntimeFingerprintError> {
        if provider.is_empty() || model.is_empty() {
            return Err(RuntimeFingerprintError::Empty);
        }
        for part in [provider, model, configuration] {
            if part.len() > MAX_PART_BYTES {
                return Err(RuntimeFingerprintError::TooLong);
            }
        }
        Ok(Self {
            provider: provider.to_owned(),
            model: model.to_owned(),
            configuration: configuration.to_owned(),
        })
    }
    pub fn provider(&self) -> &str {
        &self.provider
    }
    pub fn model(&self) -> &str {
        &self.model
    }
    pub fn configuration(&self) -> &str {
        &self.configuration
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmUpState {
    Cold,
    Warmed,
}
impl WarmUpState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cold => "cold",
            Self::Warmed => "warmed",
        }
    }
}
impl fmt::Display for WarmUpState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmUpCause {
    AutomaticPreparation,
}
impl WarmUpCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutomaticPreparation => "automatic_runtime_warm_up",
        }
    }
}
impl fmt::Display for WarmUpCause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
#[path = "../../../../tests/agent_warm_up/runtime_fingerprint.rs"]
mod tests;
