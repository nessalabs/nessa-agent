use std::{
    fmt,
    future::Future,
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    },
    time::Duration,
};

use nessa_cloud_client_core::{Call, End, Heard, Next, ServiceTime};
use nessa_cloud_contract::{Refusal, Refused};
use nessa_timer::{timeout, Moment, Timer};
use serde::{de::DeserializeOwned, Deserialize};

use super::{
    Arrival, Clock, Entropy, Line, Opened, Outgoing, SignIn, SignedInClient, Transport, Undelivered,
};
use crate::domain::{
    Applied, CallError, CallProblem, CloudRequest, Patience, RequestId, ServiceAddress,
};

const TRIES: u8 = 4;
const WITHIN: Duration = Duration::from_secs(60);
const TO_HAND_OVER: Duration = Duration::from_secs(5);
const LATEST_MS: u64 = (1 << 53) - 1;

#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupError {
    NoTries,
}

impl fmt::Display for SetupError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("a call needs between 1 and 254 tries")
    }
}

impl std::error::Error for SetupError {}

pub struct CloudClientBuilder {
    address: ServiceAddress,
    transport: Arc<dyn Transport>,
    clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
    tries: u8,
    within: Duration,
}

impl CloudClientBuilder {
    pub(crate) fn new(
        address: ServiceAddress,
        transport: Arc<dyn Transport>,
        clock: Arc<dyn Clock>,
        entropy: Arc<dyn Entropy>,
    ) -> Self {
        Self {
            address,
            transport,
            clock,
            entropy,
            tries: TRIES,
            within: WITHIN,
        }
    }

    #[must_use]
    pub fn clock(mut self, clock: impl Clock + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    #[must_use]
    pub fn entropy(mut self, entropy: impl Entropy + 'static) -> Self {
        self.entropy = Arc::new(entropy);
        self
    }

    #[must_use]
    pub fn tries(mut self, tries: u8) -> Self {
        self.tries = tries;
        self
    }

    #[must_use]
    pub fn starts_no_try_after(mut self, within: Duration) -> Self {
        self.within = within;
        self
    }

    pub fn build(self) -> Result<CloudClient, SetupError> {
        let patience =
            Patience::new(self.tries, whole_ms(self.within)).ok_or(SetupError::NoTries)?;
        Ok(CloudClient {
            inner: Arc::new(Inner {
                address: self.address,
                transport: self.transport,
                clock: self.clock,
                entropy: self.entropy,
                patience,
                ahead_ms: AtomicI64::new(0),
            }),
        })
    }
}

pub(crate) struct Inner {
    pub(crate) address: ServiceAddress,
    transport: Arc<dyn Transport>,
    pub(crate) clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
    pub(crate) patience: Patience,
    ahead_ms: AtomicI64,
}

#[derive(Clone)]
pub struct CloudClient {
    pub(crate) inner: Arc<Inner>,
}

impl CloudClient {
    pub fn address(&self) -> &ServiceAddress {
        &self.inner.address
    }

    pub fn signed_in(&self, sign_in: impl SignIn + 'static) -> SignedInClient {
        SignedInClient::new(self.clone(), Arc::new(sign_in))
    }

    pub fn request_id(&self) -> Result<RequestId, CallError> {
        RequestId::random(self.inner.entropy.as_ref())
            .map_err(|_| CallError::new(CallProblem::CannotBeSent, Applied::No))
    }

    pub(crate) fn entropy(&self) -> &dyn Entropy {
        self.inner.entropy.as_ref()
    }

    pub fn wall_ms(&self) -> u64 {
        self.inner.clock.wall_ms()
    }

    pub fn service_now_ms(&self) -> u64 {
        ServiceTime::from_ahead_ms(self.inner.ahead_ms.load(Ordering::Relaxed))
            .at(self.wall_ms())
            .clamp(1, LATEST_MS)
    }

    pub(crate) fn outgoing(&self, request: &CloudRequest) -> Option<Outgoing> {
        Some(Outgoing {
            method: request.method(),
            url: request.target().at(&self.inner.address)?,
            token: None,
            proof: None,
            content_type: request.content_type(),
            body: request.body().clone(),
            answers_within: request.answers_within(),
            arrives_within: request.arrives_within(),
            most_answer_bytes: request.most_answer_bytes(),
        })
    }

    pub(crate) async fn try_once(&self, outgoing: Outgoing) -> Told<Vec<u8>> {
        let longest = outgoing.arrives_within + TO_HAND_OVER;
        let sent = self.within(longest, self.inner.transport.send(outgoing));
        match sent.await.unwrap_or(Err(Undelivered::NoAnswer)) {
            Ok(arrival) if (200..300).contains(&arrival.status) => Told::Answer(arrival.body),
            Ok(arrival) => self.refused(&arrival),
            Err(undelivered) => not_delivered(undelivered),
        }
    }

    pub(crate) async fn open_once(&self, outgoing: Outgoing) -> Told<Box<dyn Line>> {
        let longest = outgoing.arrives_within + TO_HAND_OVER;
        let opened = self.within(longest, self.inner.transport.open(outgoing));
        match opened.await.unwrap_or(Err(Undelivered::NoAnswer)) {
            Ok(Opened::Line(line)) => Told::Answer(line),
            Ok(Opened::Refused(arrival)) => self.refused(&arrival),
            Err(undelivered) => not_delivered(undelivered),
        }
    }

    pub(crate) async fn within<Work: Future>(
        &self,
        longest: Duration,
        work: Work,
    ) -> Option<Work::Output> {
        let clock: &dyn Timer = self.inner.clock.as_ref();
        timeout(clock, longest, work).await.ok()
    }

    pub(crate) fn patience_for(&self, request: &CloudRequest) -> Patience {
        self.inner
            .patience
            .with_more_time(whole_ms(request.travels_within()))
    }

    fn refused<Answer>(&self, arrival: &Arrival) -> Told<Answer> {
        let refusal = match (arrival.status, read_refusal(&arrival.body)) {
            (500.., _) => return Told::Heard(Heard::Unavailable),
            (400.., Some(CallProblem::Refused(refusal))) => CallProblem::Refused(refusal),
            (408 | 429, _) => return Told::Heard(Heard::Unavailable),
            (400.., Some(CallProblem::RefusedWithUnknownCode(code)))
                if code == "sign_in_required" =>
            {
                CallProblem::SignInRequired
            }
            (400.., Some(refusal)) => refusal,
            _ => return Told::Unusable(CallProblem::AnswerNotUnderstood),
        };
        match refusal {
            CallProblem::Refused(refusal) => match *refusal {
                Refusal::TemporarilyUnavailable { .. } => Told::Heard(Heard::Unavailable),
                Refusal::SlowDown {
                    retry_after_seconds,
                    ..
                } => Told::Heard(Heard::SlowDown {
                    after_ms: u64::from(retry_after_seconds) * 1_000,
                }),
                Refusal::ClockOff { now_ms, .. } => {
                    let time = ServiceTime::learned(now_ms, self.inner.clock.wall_ms());
                    self.inner
                        .ahead_ms
                        .store(time.ahead_ms(), Ordering::Relaxed);
                    Told::Heard(Heard::ClockOff)
                }
                Refusal::SignInRequired { .. } => Told::Refused(CallProblem::SignInRequired),
                refusal => Told::Refused(CallProblem::Refused(Box::new(refusal))),
            },
            unknown => Told::Refused(unknown),
        }
    }

    pub(crate) fn begin(&self, patience: Patience) -> Trying<'_> {
        Trying {
            client: self,
            call: Call::default(),
            began: self.inner.clock.now(),
            patience,
        }
    }

    pub(crate) async fn call_unsigned(&self, request: &CloudRequest) -> Result<Vec<u8>, CallError> {
        let mut trying = self.begin(self.patience_for(request));
        loop {
            let outgoing = self
                .outgoing(request)
                .ok_or_else(|| trying.ends(CallProblem::CannotBeSent))?;
            let told = self.try_once(outgoing).await;
            match trying.after(told) {
                Then::Answered(body) => return Ok(body),
                Then::Again { after } => self.inner.clock.sleep(after).await,
                Then::Ends(error) => return Err(error),
            }
        }
    }
}

fn not_delivered<Answer>(undelivered: Undelivered) -> Told<Answer> {
    match undelivered {
        Undelivered::NeverLeft => Told::Heard(Heard::NeverLeft),
        Undelivered::NoAnswer => Told::Heard(Heard::NoAnswer),
        Undelivered::AnswerTooLarge => Told::Unusable(CallProblem::AnswerTooLarge),
    }
}

pub(crate) enum Told<Answer> {
    Answer(Answer),
    Heard(Heard),
    Refused(CallProblem),
    Unusable(CallProblem),
}

pub(crate) enum Then<Answer> {
    Answered(Answer),
    Again { after: Duration },
    Ends(CallError),
}

pub(crate) struct Trying<'a> {
    client: &'a CloudClient,
    call: Call,
    began: Moment,
    patience: Patience,
}

impl Trying<'_> {
    pub(crate) fn ends(&self, problem: CallProblem) -> CallError {
        CallError::new(problem, self.call.applied())
    }

    pub(crate) fn after<Answer>(&mut self, told: Told<Answer>) -> Then<Answer> {
        let (heard, refusal) = match told {
            Told::Answer(answer) => return Then::Answered(answer),
            Told::Unusable(problem) => {
                return Then::Ends(CallError::new(problem, Applied::Unknown))
            }
            Told::Heard(heard) => (heard, None),
            Told::Refused(problem) => (Heard::Refused, Some(problem)),
        };
        let elapsed = whole_ms(self.client.inner.clock.now().since(self.began));
        let (call, next) =
            self.call
                .after(heard, elapsed, chance(self.client.entropy()), self.patience);
        self.call = call;
        match next {
            Next::SetTheClock => Then::Again {
                after: Duration::ZERO,
            },
            Next::Wait { ms } => Then::Again {
                after: Duration::from_millis(ms),
            },
            Next::Stop(end) => {
                Then::Ends(self.ends(refusal.unwrap_or_else(|| problem_at_the(end))))
            }
        }
    }
}

fn problem_at_the(end: End) -> CallProblem {
    match end {
        End::NotReached => CallProblem::NotReached,
        End::NoAnswer => CallProblem::NoAnswer,
        End::Unavailable => CallProblem::Unavailable,
        End::ClockOff => CallProblem::ClockOff,
        End::SlowDown { after_ms } => CallProblem::SlowDown {
            retry_after: Duration::from_millis(after_ms),
        },
        End::Refused => CallProblem::AnswerNotUnderstood,
    }
}

fn read_refusal(body: &[u8]) -> Option<CallProblem> {
    #[derive(Deserialize)]
    struct Coded {
        error: Code,
    }
    #[derive(Deserialize)]
    struct Code {
        code: String,
    }
    match serde_json::from_slice::<Refused>(body) {
        Ok(Refused { error }) if error != Refusal::Unknown => {
            Some(CallProblem::Refused(Box::new(error)))
        }
        _ => serde_json::from_slice::<Coded>(body)
            .ok()
            .map(|coded| CallProblem::RefusedWithUnknownCode(coded.error.code)),
    }
}

pub(crate) fn read_answer<Found: DeserializeOwned>(body: &[u8]) -> Result<Found, CallError> {
    let body = if body.is_empty() { b"null" } else { body };
    serde_json::from_slice(body)
        .map_err(|_| CallError::new(CallProblem::AnswerNotUnderstood, Applied::Unknown))
}

fn chance(entropy: &dyn Entropy) -> u64 {
    let mut bytes = [0u8; 8];
    match entropy.fill(&mut bytes) {
        Ok(()) => u64::from_le_bytes(bytes),
        Err(_) => 0,
    }
}

pub(crate) fn whole_ms(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}
