use std::fmt;

use nessa_cloud_contract::DeviceTokenClaims;
use nessa_cloud_sealing::{from_text, to_text};
use zeroize::Zeroizing;

const RENEW_AFTER_MS: u64 = 30 * 24 * 60 * 60 * 1_000;
const SIGNATURE_LETTERS: usize = 86;
const MOST_CLAIMS_LETTERS: usize = 2_731;
const MOST_ID_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenProblem;

impl fmt::Display for TokenProblem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("the text is not a device token")
    }
}

impl std::error::Error for TokenProblem {}

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceToken {
    text: Zeroizing<String>,
    claims: DeviceTokenClaims,
}

impl DeviceToken {
    pub(crate) fn read_with(
        text: String,
        claims_of: impl FnOnce(&[u8]) -> Option<DeviceTokenClaims>,
    ) -> Result<Self, TokenProblem> {
        let text = Zeroizing::new(text);
        let (claims, signature) = text.split_once('.').ok_or(TokenProblem)?;
        if signature.len() != SIGNATURE_LETTERS || claims.len() > MOST_CLAIMS_LETTERS {
            return Err(TokenProblem);
        }
        exactly(signature)?;
        let claims = claims_of(&exactly(claims)?).ok_or(TokenProblem)?;
        let ids = [&claims.account, &claims.device, &claims.sign_in];
        if !ids.into_iter().all(|id| is_id(id)) {
            return Err(TokenProblem);
        }
        Ok(Self { text, claims })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn account(&self) -> &str {
        &self.claims.account
    }

    pub fn device(&self) -> &str {
        &self.claims.device
    }

    pub fn sign_in(&self) -> &str {
        &self.claims.sign_in
    }

    pub fn issued_at_ms(&self) -> u64 {
        self.claims.issued_at_ms
    }

    pub fn is_old(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.claims.issued_at_ms) >= RENEW_AFTER_MS
    }

    pub(crate) fn is_for_the_same_sign_in(&self, other: &Self) -> bool {
        self.account() == other.account()
            && self.device() == other.device()
            && self.sign_in() == other.sign_in()
    }
}

fn is_id(text: &str) -> bool {
    let fits = !text.is_empty() && text.len() <= MOST_ID_BYTES;
    fits && text.bytes().all(|byte| byte.is_ascii_graphic())
}

fn exactly(text: &str) -> Result<Vec<u8>, TokenProblem> {
    let bytes = from_text(text).map_err(|_| TokenProblem)?;
    if to_text(&bytes) == text {
        Ok(bytes)
    } else {
        Err(TokenProblem)
    }
}

impl fmt::Debug for DeviceToken {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("DeviceToken")
            .field("sign_in", &self.claims.sign_in)
            .finish_non_exhaustive()
    }
}
