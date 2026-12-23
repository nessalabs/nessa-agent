use std::{collections::BTreeMap, time::Duration};

use nessa_timer::clock::{self, Instant};
use nessa_types::http_origin::HttpOrigin;
use reqwest::{redirect::Policy, Client, Method, Response};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use super::Pace;
use crate::domain::{ComputeError, MachineId, Refusal};

const CONNECT_TIME: Duration = Duration::from_secs(10);
const CALL_TIME: Duration = Duration::from_secs(60);
const MOST_ANSWER_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Tag {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Named {
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Instance {
    pub id: String,
    pub status: String,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub private_ip: Option<String>,
    pub region: Named,
    pub instance_type: Named,
    #[serde(default)]
    pub tags: Vec<Tag>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Offered {
    pub instance_type: InstanceType,
    pub regions_with_capacity_available: Vec<Named>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct InstanceType {
    pub name: String,
    #[serde(default)]
    pub gpu_description: String,
    pub price_cents_per_hour: u32,
    pub specs: Specs,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Specs {
    #[serde(default)]
    pub gpus: u16,
}

#[derive(Serialize)]
pub struct Image<'a> {
    pub family: &'a str,
}

#[derive(Serialize)]
pub struct Launch<'a> {
    pub region_name: &'a str,
    pub instance_type_name: &'a str,
    pub ssh_key_names: [&'a str; 1],
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<Image<'a>>,
    pub tags: [Tag; 4],
}

#[derive(Serialize)]
struct Terminate<'a> {
    instance_ids: Vec<&'a str>,
}

#[derive(Serialize)]
struct NewSshKey<'a> {
    name: &'a str,
}

#[derive(Deserialize)]
struct MadeSshKey {
    private_key: Zeroizing<String>,
}

#[derive(Deserialize)]
struct Launched {
    instance_ids: Vec<String>,
}

#[derive(Deserialize)]
struct Answer<T> {
    data: T,
}

#[derive(Deserialize)]
struct Refused {
    error: Told,
}

#[derive(Deserialize)]
struct Told {
    code: String,
    #[serde(default)]
    message: String,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Kind {
    Read,
    Change,
    Launch,
}

struct Turns {
    call: Instant,
    launch: Instant,
}

pub struct LambdaApi {
    client: Client,
    base: String,
    pace: Pace,
    turns: Mutex<Turns>,
}

fn refused(status: u16, body: &[u8], kind: Kind) -> ComputeError {
    let told = serde_json::from_slice::<Refused>(body).ok();
    let (code, message) = told.map_or((String::new(), String::new()), |refused| {
        (
            refused.error.code,
            refused.error.message.chars().take(200).collect(),
        )
    });
    match (status, code.as_str()) {
        (_, "global/invalid-api-key") | (401, _) => Refusal::KeyRefused.into(),
        (_, "instance-operations/launch/insufficient-capacity") => Refusal::NoRoom.into(),
        (_, "global/quota-exceeded") => Refusal::Quota.into(),
        (_, "global/account-inactive" | "global/invalid-address") => {
            Refusal::Account(message).into()
        }
        (404, _) if kind == Kind::Change => ComputeError::NotFound,
        (_, "global/object-does-not-exist") if kind == Kind::Change => ComputeError::NotFound,
        (429, _) => ComputeError::Unavailable("Lambda asked for fewer calls".to_owned()),
        (500.., _) if kind != Kind::Read => {
            ComputeError::Uncertain(format!("Lambda answered {status}"))
        }
        (300..=399 | 500.., _) => ComputeError::Unavailable(format!("Lambda answered {status}")),
        _ => Refusal::Rejected(format!("{status} {code} {message}")).into(),
    }
}

async fn whole(mut answer: Response) -> Result<Zeroizing<Vec<u8>>, String> {
    let mut body = Zeroizing::new(Vec::new());
    while let Some(part) = answer
        .chunk()
        .await
        .map_err(|_| "the answer was cut".to_owned())?
    {
        if body.len() + part.len() > MOST_ANSWER_BYTES {
            return Err("the answer is too long".to_owned());
        }
        body.extend_from_slice(&part);
    }
    Ok(body)
}

impl LambdaApi {
    pub fn new(base: &str, pace: Pace) -> Result<Self, ComputeError> {
        let bad = |why: &str| ComputeError::Refused(Refusal::Rejected(why.to_owned()));
        let origin = base.strip_suffix("/api/v1").unwrap_or(base);
        HttpOrigin::parse(origin)
            .filter(|origin| origin.is_https() || origin.is_loopback())
            .ok_or_else(|| bad("the Lambda address is not https"))?;
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
        let client = Client::builder()
            .connect_timeout(CONNECT_TIME)
            .timeout(CALL_TIME)
            .redirect(Policy::none())
            .build()
            .map_err(|_| bad("no HTTP client"))?;
        let now = clock::now();
        Ok(Self {
            client,
            base: base.to_owned(),
            pace,
            turns: Mutex::new(Turns {
                call: now,
                launch: now,
            }),
        })
    }

    async fn turn(&self, kind: Kind) {
        loop {
            let at = {
                let mut turns = self.turns.lock().await;
                let at = if kind == Kind::Launch {
                    turns.call.max(turns.launch)
                } else {
                    turns.call
                };
                let now = clock::now();
                if at <= now {
                    turns.call = now + self.pace.call;
                    if kind == Kind::Launch {
                        turns.launch = now + self.pace.launch;
                    }
                    return;
                }
                at
            };
            clock::sleep_until(at).await;
        }
    }

    async fn call<T: DeserializeOwned>(
        &self,
        key: &str,
        kind: Kind,
        method: Method,
        path: &str,
        body: Option<&(impl Serialize + Sync)>,
    ) -> Result<T, ComputeError> {
        self.turn(kind).await;
        let lost = |detail: String| match kind {
            Kind::Read => ComputeError::Unavailable(detail),
            Kind::Change | Kind::Launch => ComputeError::Uncertain(detail),
        };
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(key);
        if let Some(body) = body {
            request = request.json(body);
        }
        let answer = request.send().await.map_err(|error| {
            if error.is_connect() || error.is_builder() {
                ComputeError::Unavailable("could not reach Lambda".to_owned())
            } else {
                lost("the call to Lambda was cut".to_owned())
            }
        })?;
        let status = answer.status();
        let body = whole(answer).await.map_err(&lost)?;
        if !status.is_success() {
            return Err(refused(status.as_u16(), &body, kind));
        }
        serde_json::from_slice::<Answer<T>>(&body)
            .map(|answer| answer.data)
            .map_err(|error| {
                lost(format!(
                    "Lambda's answer could not be read at line {} column {}",
                    error.line(),
                    error.column()
                ))
            })
    }

    pub async fn instance_types(
        &self,
        key: &str,
    ) -> Result<BTreeMap<String, Offered>, ComputeError> {
        self.call(key, Kind::Read, Method::GET, "/instance-types", None::<&()>)
            .await
    }

    pub async fn instances(&self, key: &str) -> Result<Vec<Instance>, ComputeError> {
        self.call(key, Kind::Read, Method::GET, "/instances", None::<&()>)
            .await
    }

    pub async fn launch(&self, key: &str, launch: &Launch<'_>) -> Result<MachineId, ComputeError> {
        let launched: Launched = self
            .call(
                key,
                Kind::Launch,
                Method::POST,
                "/instance-operations/launch",
                Some(launch),
            )
            .await?;
        match launched.instance_ids.as_slice() {
            [id] => MachineId::parse(id)
                .map_err(|_| ComputeError::Uncertain("Lambda named no machine".to_owned())),
            _ => Err(ComputeError::Uncertain(
                "Lambda did not answer with one machine".to_owned(),
            )),
        }
    }

    pub async fn terminate(&self, key: &str, machines: &[MachineId]) -> Result<(), ComputeError> {
        let body = Terminate {
            instance_ids: machines.iter().map(MachineId::as_str).collect(),
        };
        self.call::<serde_json::Value>(
            key,
            Kind::Change,
            Method::POST,
            "/instance-operations/terminate",
            Some(&body),
        )
        .await
        .map(|_| ())
    }

    pub async fn make_ssh_key(
        &self,
        key: &str,
        name: &str,
    ) -> Result<Zeroizing<String>, ComputeError> {
        self.call::<MadeSshKey>(
            key,
            Kind::Change,
            Method::POST,
            "/ssh-keys",
            Some(&NewSshKey { name }),
        )
        .await
        .map(|made| made.private_key)
    }
}
