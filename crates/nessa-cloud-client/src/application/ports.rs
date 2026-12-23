use std::{
    fmt,
    task::{Context, Poll},
    time::Duration,
};

use async_trait::async_trait;
use bytes::Bytes;
use nessa_timer::Timer;
use url::Url;
use zeroize::Zeroizing;

use super::CallMemory;
use crate::domain::{CallError, CloudRequest, DeviceToken, Method};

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

    async fn open(&self, request: Outgoing) -> Result<Opened, Undelivered>;
}

pub enum Opened {
    Line(Box<dyn Line>),
    Refused(Arrival),
}

impl fmt::Debug for Opened {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Line(_) => out.write_str("Line"),
            Self::Refused(arrival) => arrival.fmt(out),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnd {
    ByService { code: Option<u16> },
    Lost,
    NotUnderstood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CannotSend;

pub trait Line: Send {
    fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Result<String, LineEnd>>;

    fn start(&mut self, text: String);

    fn poll_sent(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), CannotSend>>;

    fn poll_close(&mut self, cx: &mut Context<'_>) -> Poll<()>;

    fn heard_bytes(&self) -> u64;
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

    fn memory(&self) -> &CallMemory;

    fn still_counts(&self) -> bool;

    async fn ended(&self);

    fn refused(&self);

    async fn keep(&self, renewed: &DeviceToken) -> Result<(), NotKept>;
}

#[async_trait]
pub trait SignedCalls: Send + Sync {
    async fn send(&self, request: &CloudRequest) -> Result<Vec<u8>, CallError>;
}
