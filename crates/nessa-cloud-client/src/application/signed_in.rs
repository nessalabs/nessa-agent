use std::{future::Future, sync::Arc, time::Duration};

use futures_util::future::{select, Either};
use nessa_cloud_contract::{RenewTokenRequest, RenewedToken};
use nessa_cloud_sealing::to_text;
use nessa_timer::Moment;
use serde::{de::DeserializeOwned, Serialize};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use super::{
    client::{read_answer, whole_ms, Then},
    CloudClient, SignIn,
};
use crate::domain::{
    request_statement, Applied, CallError, CallProblem, CloudRequest, DeviceToken, Method,
    Patience, RequestProblem, SignedRequest, Target,
};

const RENEWS_AGAIN_AFTER: Duration = Duration::from_secs(60 * 60);

#[derive(Clone)]
pub struct SignedInClient {
    cloud: CloudClient,
    sign_in: Arc<dyn SignIn>,
    renewed: Arc<Mutex<Option<Moment>>>,
}

struct Ended;

impl SignedInClient {
    pub(crate) fn new(cloud: CloudClient, sign_in: Arc<dyn SignIn>) -> Self {
        Self {
            cloud,
            sign_in,
            renewed: Arc::new(Mutex::new(None)),
        }
    }

    pub fn cloud(&self) -> &CloudClient {
        &self.cloud
    }

    pub(crate) fn sign_in(&self) -> &dyn SignIn {
        self.sign_in.as_ref()
    }

    pub async fn send(&self, request: &CloudRequest) -> Result<Vec<u8>, CallError> {
        let token = self.sign_in.token();
        self.renew_if_old(&token).await?;
        self.call(request, &token, self.cloud.inner.patience).await
    }

    pub async fn read<Found: DeserializeOwned>(&self, target: Target) -> Result<Found, CallError> {
        read_answer(&self.send(&CloudRequest::get(target)).await?)
    }

    pub async fn change<Body, Found>(
        &self,
        method: Method,
        target: Target,
        body: &Body,
    ) -> Result<Found, CallError>
    where
        Body: Serialize + Sync + ?Sized,
        Found: DeserializeOwned,
    {
        let request = CloudRequest::json(method, target, body).map_err(cannot_be_sent)?;
        read_answer(&self.send(&request).await?)
    }

    pub(crate) async fn send_without_renewing(
        &self,
        request: &CloudRequest,
    ) -> Result<Vec<u8>, CallError> {
        self.call(request, &self.sign_in.token(), self.cloud.inner.patience)
            .await
    }

    async fn while_it_counts<Work: Future>(&self, work: Work) -> Result<Work::Output, Ended> {
        if !self.sign_in.still_counts() {
            return Err(Ended);
        }
        let done = match select(self.sign_in.ended(), Box::pin(work)).await {
            Either::Left(_) => return Err(Ended),
            Either::Right((done, _)) => done,
        };
        if self.sign_in.still_counts() {
            Ok(done)
        } else {
            Err(Ended)
        }
    }

    async fn call(
        &self,
        request: &CloudRequest,
        began_with: &DeviceToken,
        patience: Patience,
    ) -> Result<Vec<u8>, CallError> {
        let mut trying = self.cloud.begin(patience);
        loop {
            let token = self.sign_in.token();
            if !token.is_for_the_same_sign_in(began_with) {
                return Err(trying.ends(CallProblem::SignInEnded));
            }
            let mut outgoing = self
                .cloud
                .outgoing(request)
                .ok_or_else(|| trying.ends(CallProblem::CannotBeSent))?;
            let sent_at_ms = self.cloud.service_now_ms();
            let statement = request_statement(SignedRequest {
                audience: self.cloud.address(),
                token: token.as_str(),
                method: request.method(),
                target: request.target().as_str(),
                sent_at_ms,
                body_hash: request.body_hash(),
            });
            let signature = self
                .while_it_counts(self.sign_in.key().sign(&statement))
                .await
                .map_err(|Ended| trying.ends(CallProblem::SignInEnded))?
                .map_err(|_| trying.ends(CallProblem::KeyUnavailable))?;
            outgoing.proof = Some(format!(
                "{sent_at_ms}.{}.{}",
                to_text(request.body_hash()),
                to_text(&signature)
            ));
            outgoing.token = Some(Zeroizing::new(token.as_str().to_owned()));
            let told = self
                .while_it_counts(self.cloud.try_once(outgoing))
                .await
                .map_err(|Ended| CallError::new(CallProblem::SignInEnded, Applied::Unknown))?;
            match trying.after(told) {
                Then::Answered(body) => return Ok(body),
                Then::Again { after } => self
                    .while_it_counts(self.cloud.inner.clock.sleep(after))
                    .await
                    .map_err(|Ended| trying.ends(CallProblem::SignInEnded))?,
                Then::Ends(error) => {
                    if *error.problem() == CallProblem::SignInRequired {
                        self.sign_in.refused().await;
                    }
                    return Err(error);
                }
            }
        }
    }

    async fn renew_if_old(&self, began_with: &DeviceToken) -> Result<(), CallError> {
        if !began_with.is_old(self.cloud.service_now_ms()) {
            return Ok(());
        }
        let mut renewed = self.renewed.lock().await;
        let now = self.cloud.inner.clock.now();
        let is_too_soon = renewed.is_some_and(|last| now.since(last) < RENEWS_AGAIN_AFTER);
        let token = self.sign_in.token();
        if is_too_soon || !token.is_old(self.cloud.service_now_ms()) {
            return Ok(());
        }
        *renewed = Some(now);
        match self.renew(began_with).await {
            Err(error)
                if matches!(
                    error.problem(),
                    CallProblem::SignInRequired | CallProblem::SignInEnded
                ) =>
            {
                Err(CallError::new(error.into_problem(), Applied::No))
            }
            Ok(()) | Err(_) => Ok(()),
        }
    }

    async fn renew(&self, began_with: &DeviceToken) -> Result<(), CallError> {
        let body = RenewTokenRequest {
            request_id: self.cloud.request_id()?.into(),
        };
        let request = Target::of(&["devices", "me", "token"])
            .and_then(|target| CloudRequest::post(target, &body))
            .map_err(cannot_be_sent)?;
        let once = Patience::new(1, whole_ms(Duration::ZERO)).unwrap_or(self.cloud.inner.patience);
        let answer: RenewedToken = read_answer(&self.call(&request, began_with, once).await?)?;
        let not_ours = || CallError::new(CallProblem::AnswerNotUnderstood, Applied::Unknown);
        let token = DeviceToken::read(answer.token).map_err(|_| not_ours())?;
        if !token.is_for_the_same_sign_in(began_with) {
            return Err(not_ours());
        }
        self.while_it_counts(self.sign_in.keep(&token))
            .await
            .map_err(|Ended| CallError::new(CallProblem::SignInEnded, Applied::Unknown))?
            .map_err(|_| not_ours())
    }
}

pub(crate) fn cannot_be_sent(_: RequestProblem) -> CallError {
    CallError::new(CallProblem::CannotBeSent, Applied::No)
}
