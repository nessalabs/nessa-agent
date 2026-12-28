use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard},
};

use async_trait::async_trait;
use bytes::Bytes;
use nessa_cloud_contract::{
    DescribeDeviceRequest, Device, DeviceList, DeviceSignedIn, DeviceTokenClaims, EndSignInRequest,
    EndedPart, FinishSignInRequest, Refusal, Refused, RenewedToken, SignInAnswer, SignInEnded,
};
use nessa_cloud_sealing::{
    from_text, from_text_32, lock_sign_in, request_statement, sign_as_device, signed_by,
    signing_half, to_text, Entropy, RequestStatement, SignInLock, SigningSecret,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::{Position, Url};
use zeroize::Zeroizing;

use super::{lines::StandInLines, Fault};
use crate::{
    application::{Arrival, LineEnd, Opened, Outgoing, Transport, Undelivered},
    domain::{DeviceCard, DeviceToken, Method, ServiceAddress},
};

const SENT_WITHIN_MS: u64 = 2 * 60 * 1_000;
const CODE_WORKS_MS: u64 = 60 * 1_000;
const CLOSED_BY_POLICY: u16 = 1_008;
const TOKEN_CONTEXT: &[u8] = b"nessa-device-token-v1\0";

type Now = Box<dyn Fn() -> u64 + Send + Sync>;
type Serves = Box<dyn Fn(&Asked) -> Arrival + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub account: String,
    pub device: String,
    pub sign_in: String,
    pub method: Method,
    pub target: String,
    pub body: Bytes,
}

struct Remembered {
    asked: Asked,
    answer: Arrival,
}

struct Promise {
    account: String,
    promise: String,
    ends_at_ms: u64,
    spent: Option<(Bytes, Arrival)>,
}

#[derive(Default)]
struct State {
    rows: Vec<(String, Device)>,
    codes: HashMap<String, Promise>,
    faults: VecDeque<Fault>,
    late: Vec<Outgoing>,
    sent: Vec<Asked>,
    done: Vec<Asked>,
    remembered: HashMap<(String, String), Remembered>,
    made: u64,
}

struct Service {
    address: ServiceAddress,
    token_key: SigningSecret,
    now: Now,
    serves: Serves,
    lines: StandInLines,
    state: Mutex<State>,
}

#[derive(Clone)]
pub struct StandInCloud(Arc<Service>);

pub fn success<Body: Serialize>(body: &Body) -> Arrival {
    Arrival {
        status: 200,
        body: serde_json::to_vec(body).expect("a contract value is JSON"),
    }
}

pub fn refusal(status: u16, error: Refusal) -> Arrival {
    Arrival {
        status,
        body: serde_json::to_vec(&Refused { error }).expect("a refusal is JSON"),
    }
}

fn message() -> String {
    "stand-in".to_owned()
}

fn sign_in_required() -> Arrival {
    refusal(401, Refusal::SignInRequired { message: message() })
}

fn not_found() -> Arrival {
    refusal(404, Refusal::NotFound { message: message() })
}

fn invalid() -> Arrival {
    refusal(
        400,
        Refusal::InvalidRequest {
            message: message(),
            field: None,
        },
    )
}

impl StandInCloud {
    pub fn new(
        address: ServiceAddress,
        now: impl Fn() -> u64 + Send + Sync + 'static,
        serves: impl Fn(&Asked) -> Arrival + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(Service {
            address,
            token_key: SigningSecret::from_bytes(Zeroizing::new([1; 32])),
            now: Box::new(now),
            serves: Box::new(serves),
            lines: StandInLines::default(),
            state: Mutex::default(),
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().expect("a test holds no lock")
    }

    pub(super) fn address(&self) -> &ServiceAddress {
        &self.0.address
    }

    pub fn next(&self, faults: impl IntoIterator<Item = Fault>) {
        self.state().faults.extend(faults);
    }

    pub fn sent(&self) -> Vec<Asked> {
        self.state().sent.clone()
    }

    pub fn done(&self) -> Vec<Asked> {
        self.state().done.clone()
    }

    pub fn devices_of(&self, account: &str) -> Vec<Device> {
        self.state()
            .rows
            .iter()
            .filter(|(owner, _)| owner == account)
            .map(|(_, device)| device.clone())
            .collect()
    }

    pub fn remove(&self, sign_in: &str) {
        self.end_sign_ins(|_, device| device.sign_in == sign_in);
    }

    fn end_sign_ins(&self, which: impl Fn(&str, &Device) -> bool) {
        let mut ended = Vec::new();
        self.state().rows.retain(|(owner, device)| {
            let ends = which(owner, device);
            if ends {
                ended.push(device.sign_in.clone());
            }
            !ends
        });
        let why = LineEnd::ByService {
            code: Some(CLOSED_BY_POLICY),
        };
        self.0
            .lines
            .end(|of| ended.iter().any(|sign_in| sign_in == of), why);
    }

    pub fn say(&self, target: &str, text: &str) {
        self.0.lines.say(target, text);
    }

    pub fn end_sockets(&self, why: LineEnd) {
        self.0.lines.end(|_| true, why);
    }

    pub fn fall_silent(&self) {
        self.0.lines.fall_silent();
    }

    pub fn takes_messages(&self, takes: bool) {
        self.0.lines.has_room(takes);
    }

    pub fn say_a_part(&self, bytes: u64) {
        self.0.lines.say_a_part(bytes);
    }

    pub fn break_sending(&self) {
        self.0.lines.break_sending();
    }

    pub fn politely_closed_sockets(&self) -> usize {
        self.0.lines.closed_politely()
    }

    pub fn heard_on_sockets(&self) -> Vec<String> {
        self.0.lines.heard()
    }

    pub fn open_sockets(&self) -> usize {
        self.0.lines.count()
    }

    pub fn deliver_what_is_late(&self) {
        let late = std::mem::take(&mut self.state().late);
        for request in late {
            self.receive(&request);
        }
    }

    pub fn sign_in(&self, account: &str, card: &DeviceCard) -> DeviceToken {
        let signed_in = self.add(account, card);
        DeviceToken::read(signed_in.token).expect("the stand-in makes real tokens")
    }

    pub fn answer_page(
        &self,
        account: &str,
        page: &Url,
        entropy: &dyn Entropy,
    ) -> (String, String) {
        let asked: HashMap<_, _> = page.query_pairs().into_owned().collect();
        let field = |name: &str| asked.get(name).cloned().unwrap_or_default();
        let kind = serde_json::from_value(Value::String(field("kind"))).expect("a known kind");
        let half = |name: &str| from_text_32(&field(name)).expect("a public half");
        let card = DeviceCard {
            device: field("device"),
            kind,
            name: field("name"),
            signing: half("signing"),
            sealing: half("sealing"),
        };
        let mut code = [0u8; 32];
        entropy.fill(&mut code).expect("a test has randomness");
        let code = to_text(&code);
        self.state().codes.insert(
            code.clone(),
            Promise {
                account: account.to_owned(),
                promise: card.promise(),
                ends_at_ms: (self.0.now)() + CODE_WORKS_MS,
                spent: None,
            },
        );
        let state = field("state");
        let lock = SignInLock {
            device: &card.device,
            state: &state,
        };
        let answer = serde_json::to_vec(&SignInAnswer { code }).expect("an answer is JSON");
        let locked =
            lock_sign_in(entropy, &answer, lock, &half("answerSealing")).expect("a usable half");
        (state, locked)
    }

    fn token(&self, account: &str, device: &str, sign_in: &str) -> String {
        let claims = DeviceTokenClaims {
            account: account.to_owned(),
            device: device.to_owned(),
            sign_in: sign_in.to_owned(),
            issued_at_ms: (self.0.now)(),
        };
        let claims = serde_json::to_vec(&claims).expect("claims are JSON");
        let signature = sign_as_device(&self.0.token_key, &[TOKEN_CONTEXT, &claims].concat());
        format!("{}.{}", to_text(&claims), to_text(&signature))
    }

    fn add(&self, account: &str, card: &DeviceCard) -> DeviceSignedIn {
        let now = (self.0.now)();
        self.end_sign_ins(|owner, row| owner == account && row.device == card.device);
        let mut state = self.state();
        state.made += 1;
        let device = Device {
            device: card.device.clone(),
            sign_in: format!("sign_in_{:032x}", state.made),
            revision: 1,
            kind: card.kind,
            name: card.name.clone(),
            signing: to_text(&card.signing),
            sealing: to_text(&card.sealing),
            reach: None,
            signed_in_at_ms: now,
            seen_at_ms: now,
        };
        state.rows.push((account.to_owned(), device.clone()));
        drop(state);
        DeviceSignedIn {
            token: self.token(account, &card.device, &device.sign_in),
            account: account.to_owned(),
            device,
        }
    }

    fn checked(&self, request: &Outgoing) -> Result<Asked, Arrival> {
        let (Some(token), Some(proof)) = (&request.token, &request.proof) else {
            return Err(sign_in_required());
        };
        let read = DeviceToken::read(token.as_str()).map_err(|_| sign_in_required())?;
        let (claims, signature) = token.split_once('.').ok_or_else(sign_in_required)?;
        let (claims, signature) = (from_text(claims), from_text(signature));
        let is_ours = matches!((claims, signature), (Ok(claims), Ok(signature)) if signed_by(
            &signing_half(&self.0.token_key),
            &[TOKEN_CONTEXT, &claims].concat(),
            &signature,
        ));
        let signing = self
            .state()
            .rows
            .iter()
            .find(|(owner, row)| {
                owner == read.account()
                    && row.device == read.device()
                    && row.sign_in == read.sign_in()
            })
            .and_then(|(_, row)| from_text_32(&row.signing).ok());
        let parts: Vec<&str> = proof.split('.').collect();
        let (Some(signing), [sent_at, hash, signature]) = (signing, parts.as_slice()) else {
            return Err(sign_in_required());
        };
        let (Ok(sent_at_ms), Ok(hash), Ok(signature)) =
            (read_time(sent_at), from_text_32(hash), from_text(signature))
        else {
            return Err(sign_in_required());
        };
        let target = target_of(request);
        let statement = request_statement(RequestStatement {
            audience: self.0.address.as_str(),
            token,
            method: request.method.as_str(),
            target: &target,
            sent_at_ms,
            body_hash: &hash,
        });
        let is_whole = hash == <[u8; 32]>::from(Sha256::digest(&request.body));
        if !is_ours || !is_whole || !signed_by(&signing, &statement, &signature) {
            return Err(sign_in_required());
        }
        let now_ms = (self.0.now)();
        if now_ms.abs_diff(sent_at_ms) > SENT_WITHIN_MS {
            return Err(refusal(
                401,
                Refusal::ClockOff {
                    message: message(),
                    now_ms,
                },
            ));
        }
        Ok(Asked {
            account: read.account().to_owned(),
            device: read.device().to_owned(),
            sign_in: read.sign_in().to_owned(),
            method: request.method,
            target,
            body: request.body.clone(),
        })
    }

    fn receive(&self, request: &Outgoing) -> Arrival {
        if (request.method, target_of(request).as_str())
            == (Method::Post, "/_api/v1/devices/sign-ins")
        {
            return self.finish_sign_in(&request.body);
        }
        let asked = match self.checked(request) {
            Ok(asked) => asked,
            Err(refused) => return refused,
        };
        let request_id = serde_json::from_slice::<Value>(&asked.body)
            .ok()
            .and_then(|body| Some(body.get("requestId")?.as_str()?.to_owned()));
        let Some(request_id) = request_id else {
            return self.serve(&asked);
        };
        let change = (asked.account.clone(), request_id);
        if let Some(earlier) = self.state().remembered.get(&change) {
            let is_the_same = (
                earlier.asked.method,
                &earlier.asked.target,
                &earlier.asked.body,
            ) == (asked.method, &asked.target, &asked.body);
            return if is_the_same {
                earlier.answer.clone()
            } else {
                refusal(409, Refusal::RequestReused { message: message() })
            };
        }
        let answer = self.serve(&asked);
        if answer.status < 300 {
            let answer = answer.clone();
            self.state()
                .remembered
                .insert(change, Remembered { asked, answer });
        }
        answer
    }

    fn finish_sign_in(&self, body: &Bytes) -> Arrival {
        let Some(finish) = read::<FinishSignInRequest>(body) else {
            return invalid();
        };
        let (Ok(signing), Ok(sealing), Ok(signature)) = (
            from_text_32(&finish.signing),
            from_text_32(&finish.sealing),
            from_text(&finish.signature),
        ) else {
            return invalid();
        };
        let card = DeviceCard {
            device: finish.device,
            kind: finish.kind,
            name: finish.name,
            signing,
            sealing,
        };
        let statement = card.statement(&self.0.address, &finish.code);
        let now_ms = (self.0.now)();
        let account = match self.state().codes.get(&finish.code) {
            Some(promise)
                if promise.ends_at_ms > now_ms
                    && promise.promise == card.promise()
                    && signed_by(&signing, &statement, &signature) =>
            {
                match &promise.spent {
                    Some((earlier, answer)) if earlier == body => return answer.clone(),
                    Some(_) => return not_found(),
                    None => promise.account.clone(),
                }
            }
            _ => return not_found(),
        };
        let answer = success(&self.add(&account, &card));
        if let Some(promise) = self.state().codes.get_mut(&finish.code) {
            promise.spent = Some((body.clone(), answer.clone()));
        }
        answer
    }

    fn serve(&self, asked: &Asked) -> Arrival {
        let path = asked.target.strip_prefix("/_api/v1/").unwrap_or_default();
        let answer = match (asked.method, path) {
            (Method::Get, "devices") => success(&DeviceList {
                account: asked.account.clone(),
                devices: self.devices_of(&asked.account),
            }),
            (Method::Put, "devices/me") => self.describe(asked),
            (Method::Post, "devices/me/token") => success(&RenewedToken {
                token: self.token(&asked.account, &asked.device, &asked.sign_in),
            }),
            (Method::Post, path)
                if path.starts_with("devices/sign-ins/") && path.ends_with("/end") =>
            {
                self.end(asked, path)
            }
            _ => (self.0.serves)(asked),
        };
        if answer.status < 300 {
            self.state().done.push(asked.clone());
        }
        answer
    }

    fn describe(&self, asked: &Asked) -> Arrival {
        let Some(says) = read::<DescribeDeviceRequest>(&asked.body) else {
            return invalid();
        };
        let mut state = self.state();
        let Some((_, row)) = state
            .rows
            .iter_mut()
            .find(|(_, row)| row.sign_in == asked.sign_in)
        else {
            return sign_in_required();
        };
        if row.revision != says.revision {
            return refusal(
                409,
                Refusal::Changed {
                    message: message(),
                    current: row.revision,
                },
            );
        }
        row.revision += 1;
        row.name = says.name;
        row.reach = says.reach;
        success(row)
    }

    fn end(&self, asked: &Asked, path: &str) -> Arrival {
        if read::<EndSignInRequest>(&asked.body).is_none() {
            return invalid();
        }
        let sign_in = path
            .trim_start_matches("devices/sign-ins/")
            .trim_end_matches("/end")
            .to_owned();
        self.end_sign_ins(|owner, row| owner == asked.account && row.sign_in == sign_in);
        success(&SignInEnded {
            sign_in,
            left: vec![EndedPart::Live],
        })
    }
}

fn read<Body: DeserializeOwned>(body: &Bytes) -> Option<Body> {
    serde_json::from_slice(body).ok()
}

fn read_time(text: &str) -> Result<u64, ()> {
    if text.starts_with(|one: char| matches!(one, '1'..='9')) && text.len() <= 16 {
        text.parse().map_err(|_| ())
    } else {
        Err(())
    }
}

fn target_of(request: &Outgoing) -> String {
    request.url[Position::BeforePath..Position::AfterQuery].to_owned()
}

#[async_trait]
impl Transport for StandInCloud {
    async fn send(&self, request: Outgoing) -> Result<Arrival, Undelivered> {
        let fault = self.state().faults.pop_front().unwrap_or(Fault::None);
        if fault != Fault::NeverLeaves {
            let read = request
                .token
                .as_ref()
                .and_then(|token| DeviceToken::read(token.as_str()).ok());
            let part =
                |of: fn(&DeviceToken) -> &str| read.as_ref().map(of).unwrap_or_default().to_owned();
            let sent = Asked {
                account: part(DeviceToken::account),
                device: part(DeviceToken::device),
                sign_in: part(DeviceToken::sign_in),
                method: request.method,
                target: target_of(&request),
                body: request.body.clone(),
            };
            self.state().sent.push(sent);
        }
        match fault {
            Fault::None => {
                let answer = self.receive(&request);
                if answer.body.len() > request.most_answer_bytes {
                    Err(Undelivered::AnswerTooLarge)
                } else {
                    Ok(answer)
                }
            }
            Fault::NeverLeaves => Err(Undelivered::NeverLeft),
            Fault::LosesTheRequest => Err(Undelivered::NoAnswer),
            Fault::LosesTheAnswer => {
                self.receive(&request);
                Err(Undelivered::NoAnswer)
            }
            Fault::ArrivesLate => {
                self.state().late.push(request);
                Err(Undelivered::NoAnswer)
            }
            Fault::Hangs => {
                self.state().late.push(request);
                std::future::pending().await
            }
            Fault::AnswerTooLarge => {
                self.receive(&request);
                Err(Undelivered::AnswerTooLarge)
            }
            Fault::Says(answer) => Ok(answer),
            Fault::SaysAfterDoing(answer) => {
                self.receive(&request);
                Ok(answer)
            }
        }
    }

    async fn open(&self, request: Outgoing) -> Result<Opened, Undelivered> {
        let asked = self.checked(&request);
        let arrival = self.send(request).await?;
        Ok(match asked {
            Ok(asked) if arrival.status < 300 => {
                Opened::Line(self.0.lines.open(&asked.sign_in, &asked.target))
            }
            _ => Opened::Refused(arrival),
        })
    }
}
