use crate::application::{Call, Caller};
use crate::domain::{Binding, Digest, IdentitySource, Nonce, Refusal};
use async_trait::async_trait;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrameProof {
    pub statement: String,
    pub nonce: Nonce,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedFrame {
    pub proof: FrameProof,
    pub request: Digest,
    pub call: Call,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallerRefused {
    Unauthenticated,
    SessionInvalid,
    Unavailable,
    Invite(Refusal),
}

#[async_trait]
pub trait CallerCheck: Send + Sync {
    async fn check(
        &self,
        channel: &Digest,
        frame: &CheckedFrame,
        now_ms: u64,
    ) -> Result<Caller, CallerRefused>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionRefused {
    Invalid,
    Unavailable,
}

#[async_trait]
pub trait AdminSessions: Send + Sync {
    async fn verify(
        &self,
        source: &IdentitySource,
        token: &str,
        nonce: &str,
        now_ms: u64,
    ) -> Result<Binding, SessionRefused>;
}
