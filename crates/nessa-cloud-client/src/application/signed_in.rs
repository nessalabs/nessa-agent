use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::Duration,
};

use async_trait::async_trait;
use futures_util::future::{select, Either};
use nessa_cloud_contract::{RenewTokenRequest, RenewedToken};
use nessa_cloud_sealing::{request_statement, to_text, RequestStatement};
use nessa_timer::Moment;
use serde::{de::DeserializeOwned, Serialize};
use zeroize::Zeroizing;

use super::{
    client::{read_answer, Then, Told},
    CloudClient, DeviceKey, KeyUnavailable, Outgoing, SignIn, SignedCalls, SignedSocket,
};
use crate::domain::{
    Applied, CallError, CallProblem, CloudRequest, DeviceToken, Method, Patience, RequestProblem,
    Target,
};

const RENEWS_AGAIN_AFTER: Duration = Duration::from_secs(60 * 60);
const RENEWS_WITHIN: Duration = Duration::from_secs(10);
const SIGNS_WITHIN: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct SignedInClient {
    cloud: CloudClient,
    sign_in: Arc<dyn SignIn>,
}

#[derive(Debug, Default)]
pub struct CallMemory {
    renewed: Mutex<Option<Moment>>,
    is_told: AtomicBool,
}

pub(crate) struct Ended;

#[derive(Clone, Copy)]
pub(crate) struct Caller<'a> {
    pub(crate) sign_in: &'a dyn SignIn,
    pub(crate) began_with: &'a DeviceToken,
}

impl Caller<'_> {
    fn still_counts(&self) -> bool {
        self.sign_in.still_counts()
            && self
                .sign_in
                .token()
                .is_for_the_same_sign_in(self.began_with)
    }

    pub(crate) async fn while_it_counts<Work: Future>(
        &self,
        work: Work,
    ) -> Result<Work::Output, Ended> {
        if !self.still_counts() {
            return Err(Ended);
        }
        let done = match select(self.sign_in.ended(), Box::pin(work)).await {
            Either::Left(_) => return Err(Ended),
            Either::Right((done, _)) => done,
        };
        if self.still_counts() {
            Ok(done)
        } else {
            Err(Ended)
        }
    }
}

impl CloudClient {
    pub(crate) async fn sign(
        &self,
        caller: Caller<'_>,
        statement: &[u8],
    ) -> Result<[u8; 64], CallProblem> {
        caller
            .while_it_counts(self.signature(caller.sign_in.key(), statement))
            .await
            .map_err(|Ended| CallProblem::SignInEnded)?
    }

    pub(crate) async fn signature(
        &self,
        key: &dyn DeviceKey,
        statement: &[u8],
    ) -> Result<[u8; 64], CallProblem> {
        self.within(SIGNS_WITHIN, key.sign(statement))
            .await
            .unwrap_or(Err(KeyUnavailable))
            .map_err(|KeyUnavailable| CallProblem::KeyUnavailable)
    }

    pub(crate) async fn call_signed(
        &self,
        request: &CloudRequest,
        caller: Caller<'_>,
        patience: Patience,
    ) -> Result<Vec<u8>, CallError> {
        let one_try = |outgoing| self.try_once(outgoing);
        self.ask_signed(request, caller, patience, one_try).await
    }

    pub(crate) async fn ask_signed<Answer, Try>(
        &self,
        request: &CloudRequest,
        caller: Caller<'_>,
        patience: Patience,
        one_try: impl Fn(Outgoing) -> Try,
    ) -> Result<Answer, CallError>
    where
        Try: Future<Output = Told<Answer>>,
    {
        let mut trying = self.begin(patience);
        loop {
            let token = caller.sign_in.token();
            let mut outgoing = self
                .outgoing(request)
                .ok_or_else(|| trying.ends(CallProblem::CannotBeSent))?;
            let sent_at_ms = self.service_now_ms();
            let statement = request_statement(RequestStatement {
                audience: self.address().as_str(),
                token: token.as_str(),
                method: request.method().as_str(),
                target: request.target().as_str(),
                sent_at_ms,
                body_hash: request.body_hash(),
            });
            let signature = self
                .sign(caller, &statement)
                .await
                .map_err(|problem| trying.ends(problem))?;
            outgoing.proof = Some(format!(
                "{sent_at_ms}.{}.{}",
                to_text(request.body_hash()),
                to_text(&signature)
            ));
            outgoing.token = Some(Zeroizing::new(token.as_str().to_owned()));
            let told = caller
                .while_it_counts(one_try(outgoing))
                .await
                .map_err(|Ended| CallError::new(CallProblem::SignInEnded, Applied::Unknown))?;
            match trying.after(told) {
                Then::Answered(answer) => return Ok(answer),
                Then::Again { after } => caller
                    .while_it_counts(self.inner.clock.sleep(after))
                    .await
                    .map_err(|Ended| trying.ends(CallProblem::SignInEnded))?,
                Then::Ends(error) => return Err(error),
            }
        }
    }
}

impl SignedInClient {
    pub(crate) fn new(cloud: CloudClient, sign_in: Arc<dyn SignIn>) -> Self {
        Self { cloud, sign_in }
    }

    pub fn cloud(&self) -> &CloudClient {
        &self.cloud
    }

    pub(crate) fn token(&self) -> DeviceToken {
        self.sign_in.token()
    }

    pub(crate) fn caller<'a>(&'a self, began_with: &'a DeviceToken) -> Caller<'a> {
        Caller {
            sign_in: self.sign_in.as_ref(),
            began_with,
        }
    }

    pub async fn send(&self, request: &CloudRequest) -> Result<Vec<u8>, CallError> {
        let began_with = self.token();
        self.renew_if_old(&began_with).await?;
        self.call(request, &began_with, self.cloud.patience_for(request))
            .await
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

    pub async fn open_socket(
        &self,
        target: Target,
        most_message_bytes: usize,
    ) -> Result<SignedSocket, CallError> {
        let began_with = self.token();
        self.renew_if_old(&began_with).await?;
        let request = CloudRequest::get(target).answered_by_at_most(most_message_bytes);
        let opened = self.cloud.ask_signed(
            &request,
            self.caller(&began_with),
            self.cloud.inner.patience,
            |outgoing| self.cloud.open_once(outgoing),
        );
        let line = self.tells_its_owner(opened.await)?;
        Ok(SignedSocket::new(
            self.cloud.clone(),
            Arc::clone(&self.sign_in),
            began_with,
            line,
        ))
    }

    async fn call(
        &self,
        request: &CloudRequest,
        began_with: &DeviceToken,
        patience: Patience,
    ) -> Result<Vec<u8>, CallError> {
        let caller = self.caller(began_with);
        self.tells_its_owner(self.cloud.call_signed(request, caller, patience).await)
    }

    fn tells_its_owner<Answer>(
        &self,
        answered: Result<Answer, CallError>,
    ) -> Result<Answer, CallError> {
        if let Err(error) = &answered {
            let is_over = *error.problem() == CallProblem::SignInRequired;
            if is_over && !self.sign_in.memory().is_told.swap(true, Ordering::Relaxed) {
                self.sign_in.refused();
            }
        }
        answered
    }

    async fn renew_if_old(&self, began_with: &DeviceToken) -> Result<(), CallError> {
        if !began_with.is_old(self.cloud.service_now_ms()) || !self.may_renew_now() {
            return Ok(());
        }
        let renewing = self.cloud.within(RENEWS_WITHIN, self.renew(began_with));
        match renewing.await {
            Some(Err(error))
                if matches!(
                    error.problem(),
                    CallProblem::SignInRequired | CallProblem::SignInEnded
                ) =>
            {
                Err(CallError::new(error.into_problem(), Applied::No))
            }
            Some(_) | None => Ok(()),
        }
    }

    fn may_renew_now(&self) -> bool {
        let now = self.cloud.inner.clock.now();
        let mut renewed = self
            .sign_in
            .memory()
            .renewed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let is_due = renewed.is_none_or(|last| now.since(last) >= RENEWS_AGAIN_AFTER);
        if is_due {
            *renewed = Some(now);
        }
        is_due
    }

    async fn renew(&self, began_with: &DeviceToken) -> Result<(), CallError> {
        let body = RenewTokenRequest {
            request_id: self.cloud.request_id()?.into(),
        };
        let request = Target::of(&["devices", "me", "token"])
            .and_then(|target| CloudRequest::post(target, &body))
            .map_err(cannot_be_sent)?;
        let once = Patience::new(1, 0).unwrap_or(self.cloud.inner.patience);
        let answer: RenewedToken = read_answer(&self.call(&request, began_with, once).await?)?;
        let not_ours = || CallError::new(CallProblem::AnswerNotUnderstood, Applied::Unknown);
        let token = DeviceToken::read(answer.token).map_err(|_| not_ours())?;
        if !token.is_for_the_same_sign_in(began_with) {
            return Err(not_ours());
        }
        self.caller(began_with)
            .while_it_counts(self.sign_in.keep(&token))
            .await
            .map_err(|Ended| CallError::new(CallProblem::SignInEnded, Applied::Unknown))?
            .map_err(|_| not_ours())
    }
}

#[async_trait]
impl SignedCalls for SignedInClient {
    async fn send(&self, request: &CloudRequest) -> Result<Vec<u8>, CallError> {
        Self::send(self, request).await
    }
}

pub(crate) fn cannot_be_sent(_: RequestProblem) -> CallError {
    CallError::new(CallProblem::CannotBeSent, Applied::No)
}
