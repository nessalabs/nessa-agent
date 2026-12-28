use async_trait::async_trait;
use std::net::IpAddr;
use std::time::Duration;

use super::{MacKey, Message};
use crate::domain::{Destination, Observation};

pub const POST_DEADLINE: Duration = Duration::from_secs(15);
pub const RESPONSE_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostFailure {
    NotSent,
    IncompleteResponse,
    ResponseTooLarge,
    TimedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareFailure {
    Destination,
    Busy,
    Unavailable,
    TimedOut,
}

#[async_trait]
pub trait AddressResolver: Send + Sync {
    async fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, PrepareFailure>;
}

#[async_trait]
pub trait WebhookHttp: Send + Sync {
    async fn prepare(
        &self,
        destination: &Destination,
    ) -> Result<Box<dyn WebhookPost>, PrepareFailure>;
}

#[async_trait]
pub trait WebhookPost: Send {
    async fn post(self: Box<Self>, key: &MacKey, message: &Message) -> Result<u16, PostFailure>;
}

pub fn observation(result: Result<u16, PostFailure>) -> Observation {
    match result {
        Ok(200..=299) => Observation::Success,
        Ok(408 | 429 | 500..=599) => Observation::Retryable,
        Ok(_) => Observation::Rejected,
        Err(PostFailure::NotSent) => Observation::Retryable,
        Err(PostFailure::IncompleteResponse | PostFailure::ResponseTooLarge) => {
            Observation::Unknown
        }
        Err(PostFailure::TimedOut) => Observation::TimedOut,
    }
}
