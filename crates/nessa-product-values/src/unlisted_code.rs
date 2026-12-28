use crate::ErrorCode;

#[allow(missing_docs)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlistedCode(pub &'static str);

impl ErrorCode for UnlistedCode {
    fn code(&self) -> &'static str {
        self.0
    }
}
