use std::{error::Error, fmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolRequestId {
    Signed(i64),
    Unsigned(u64),
    Text(Box<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolInvocationError;
impl fmt::Display for ToolInvocationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("tool invocation identity is empty or exceeds 256 bytes")
    }
}
impl Error for ToolInvocationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolInitiator {
    ConfiguredProviderToolCall,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolInvocation {
    connection_id: Box<str>,
    request_id: ToolRequestId,
}
impl ToolInvocation {
    pub fn provider(
        connection_id: impl Into<String>,
        request_id: ToolRequestId,
    ) -> Result<Self, ToolInvocationError> {
        let connection_id = connection_id.into();
        let request_valid = !matches!(&request_id, ToolRequestId::Text(value) if value.is_empty() || value.len() > 256);
        if connection_id.is_empty() || connection_id.len() > 256 || !request_valid {
            return Err(ToolInvocationError);
        }
        Ok(Self {
            connection_id: connection_id.into_boxed_str(),
            request_id,
        })
    }
    pub fn connection_id(&self) -> &str {
        &self.connection_id
    }
    pub fn request_id(&self) -> &ToolRequestId {
        &self.request_id
    }
    pub fn initiator(&self) -> ToolInitiator {
        ToolInitiator::ConfiguredProviderToolCall
    }
}

#[cfg(test)]
#[path = "../../../tests/shell/domain/identity.rs"]
mod tests;
