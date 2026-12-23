use std::{fmt, time::Duration};

use async_trait::async_trait;
use bytes::Bytes;
use nessa_timer::Timer;
use url::Url;
use zeroize::Zeroizing;

use crate::domain::{DeviceToken, Method};

pub use nessa_cloud_sealing::Entropy;

pub struct Outgoing {
    pub method: Method,
    pub url: Url,
    pub token: Option<Zeroizing<String>>,
    pub proof: Option<String>,
    pub content_type: Option<&'static str>,
    pub body: Bytes,
    pub answers_within: Duration,
    pub arrives_within: Duration,
    pub most_answer_bytes: usize,
}

impl fmt::Debug for Outgoing {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Outgoing")
            .field("method", &self.method)
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Arrival {
    pub status: u16,
    pub body: Vec<u8>,
}

impl fmt::Debug for Arrival {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Arrival")
            .field("status", &self.status)
            .field("bytes", &self.body.len())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undelivered {
    NeverLeft,
    NoAnswer,
    AnswerTooLarge,
}

#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, request: Outgoing) -> Result<Arrival, Undelivered>;
}

pub trait Clock: Timer {
    fn wall_ms(&self) -> u64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyUnavailable;

#[async_trait]
pub trait DeviceKey: Send + Sync {
    async fn sign(&self, statement: &[u8]) -> Result<[u8; 64], KeyUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotKept;

#[async_trait]
pub trait SignIn: Send + Sync {
    fn token(&self) -> DeviceToken;

    fn key(&self) -> &dyn DeviceKey;

    fn still_counts(&self) -> bool;

    async fn ended(&self);

    async fn refused(&self);

    async fn keep(&self, renewed: &DeviceToken) -> Result<(), NotKept>;
}
