use std::fmt;

use nessa_cloud_contract::{Device, DeviceSignedIn, FinishSignInRequest, SignInAnswer};
use nessa_cloud_sealing::{
    open_sign_in, public_half, to_text, Entropy, SealingProblem, SealingSecret, SignInLock,
};
use url::Url;
use zeroize::Zeroizing;

use super::{client::read_answer, signed_in::cannot_be_sent, CloudClient, DeviceKey};
use crate::domain::{
    sign_in_statement, Applied, CallError, CallProblem, CloudRequest, DeviceCard, DeviceToken,
    Target,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInPageProblem {
    NoRandomness,
    AnotherSignIn,
    CannotOpen,
}

impl fmt::Display for SignInPageProblem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::NoRandomness => "no randomness is available",
            Self::AnotherSignIn => "the answer belongs to another sign-in",
            Self::CannotOpen => "the answer can't be opened by this device",
        })
    }
}

impl std::error::Error for SignInPageProblem {}

pub struct SignInCode(Zeroizing<String>);

impl fmt::Debug for SignInCode {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("SignInCode(..)")
    }
}

pub struct PendingSignIn {
    card: DeviceCard,
    answer_secret: SealingSecret,
    answer_sealing: String,
    state: String,
}

impl fmt::Debug for PendingSignIn {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("PendingSignIn")
            .field("device", &self.card.device)
            .finish_non_exhaustive()
    }
}

impl PendingSignIn {
    pub fn begin(card: DeviceCard, entropy: &dyn Entropy) -> Result<Self, SignInPageProblem> {
        let no_randomness = |_: SealingProblem| SignInPageProblem::NoRandomness;
        let answer_secret = SealingSecret::random(entropy).map_err(no_randomness)?;
        let mut state = [0u8; 32];
        entropy.fill(&mut state).map_err(no_randomness)?;
        Ok(Self {
            card,
            answer_sealing: to_text(&public_half(&answer_secret).map_err(no_randomness)?),
            answer_secret,
            state: to_text(&state),
        })
    }

    pub fn state(&self) -> &str {
        &self.state
    }

    pub fn page(&self, sign_in_page: &Url, return_to: Option<&Url>) -> Url {
        let mut page = sign_in_page.clone();
        {
            let mut query = page.query_pairs_mut();
            query
                .append_pair("device", &self.card.device)
                .append_pair("kind", self.card.kind_text())
                .append_pair("name", &self.card.name)
                .append_pair("signing", &to_text(&self.card.signing))
                .append_pair("sealing", &to_text(&self.card.sealing))
                .append_pair("answerSealing", &self.answer_sealing)
                .append_pair("state", &self.state);
            if let Some(return_to) = return_to {
                query.append_pair("returnTo", return_to.as_str());
            }
        }
        page
    }

    pub fn open(&self, state: &str, answer: &str) -> Result<SignInCode, SignInPageProblem> {
        if state != self.state {
            return Err(SignInPageProblem::AnotherSignIn);
        }
        self.open_pasted(answer)
    }

    pub fn open_pasted(&self, answer: &str) -> Result<SignInCode, SignInPageProblem> {
        let lock = SignInLock {
            device: &self.card.device,
            state: &self.state,
        };
        let opened = open_sign_in(&self.answer_secret, lock, answer.trim())
            .map_err(|_| SignInPageProblem::CannotOpen)?;
        let answer: SignInAnswer =
            serde_json::from_slice(&opened).map_err(|_| SignInPageProblem::CannotOpen)?;
        Ok(SignInCode(Zeroizing::new(answer.code)))
    }
}

#[derive(Clone, Debug)]
pub struct NewSignIn {
    pub token: DeviceToken,
    pub device: Device,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FinishSignInError {
    Call(CallError),
    AnswerIsForAnother,
}

impl FinishSignInError {
    pub fn applied(&self) -> Applied {
        match self {
            Self::Call(error) => error.applied(),
            Self::AnswerIsForAnother => Applied::Unknown,
        }
    }
}

impl fmt::Display for FinishSignInError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Call(error) => error.fmt(out),
            Self::AnswerIsForAnother => {
                out.write_str("Nessa Cloud answered for another device than this one")
            }
        }
    }
}

impl std::error::Error for FinishSignInError {}

impl From<CallError> for FinishSignInError {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}

impl CloudClient {
    pub fn begin_sign_in(&self, card: DeviceCard) -> Result<PendingSignIn, SignInPageProblem> {
        PendingSignIn::begin(card, self.entropy())
    }

    pub async fn finish_sign_in(
        &self,
        pending: &PendingSignIn,
        code: &SignInCode,
        key: &dyn DeviceKey,
    ) -> Result<NewSignIn, FinishSignInError> {
        let card = &pending.card;
        let signature = key
            .sign(&sign_in_statement(self.address(), &code.0, card))
            .await
            .map_err(|_| CallError::new(CallProblem::KeyUnavailable, Applied::No))?;
        let body = FinishSignInRequest {
            code: code.0.to_string(),
            device: card.device.clone(),
            kind: card.kind,
            name: card.name.clone(),
            signing: to_text(&card.signing),
            sealing: to_text(&card.sealing),
            signature: to_text(&signature),
        };
        let request = Target::of(&["devices", "sign-ins"])
            .and_then(|target| CloudRequest::post(target, &body))
            .map_err(cannot_be_sent)?;
        let answer: DeviceSignedIn = read_answer(&self.call_unsigned(&request).await?)?;
        let token = DeviceToken::read(answer.token)
            .map_err(|_| CallError::new(CallProblem::AnswerNotUnderstood, Applied::Unknown))?;
        let is_ours = card.is_shown_by(&answer.device)
            && token.device() == card.device
            && token.account() == answer.account
            && token.sign_in() == answer.device.sign_in;
        if is_ours {
            Ok(NewSignIn {
                token,
                device: answer.device,
            })
        } else {
            Err(FinishSignInError::AnswerIsForAnother)
        }
    }
}
