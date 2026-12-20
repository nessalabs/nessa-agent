use async_trait::async_trait;
use nessa_deployment_core::LeaseTerm;

#[async_trait]
pub trait EpochView: Send + Sync + 'static {
    async fn current(&self) -> Result<Option<LeaseTerm>, EpochError>;
    async fn refresh(&self) -> Result<Option<LeaseTerm>, EpochError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EpochError {
    Unavailable(String),
}

impl std::fmt::Display for EpochError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(error) => write!(formatter, "the lease term is unavailable: {error}"),
        }
    }
}

impl std::error::Error for EpochError {}
