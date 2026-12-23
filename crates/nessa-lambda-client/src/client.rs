use std::{collections::BTreeMap, time::Duration};

use nessa_timer::clock::{self, Instant};
use nessa_types::http_origin::HttpOrigin;
use reqwest::{redirect::Policy, Client, Method, Response};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use crate::{
    Filesystem, Image, Instance, LambdaError, Launch, Offered, Refused, SshKey, SshKeyPair,
};

pub const LAMBDA_API: &str = "https://cloud.lambda.com/api/v1";
const CONNECT_TIME: Duration = Duration::from_secs(10);
const CALL_TIME: Duration = Duration::from_secs(60);
const MOST_ANSWER_BYTES: usize = 4 * 1024 * 1024;
const MOST_MESSAGE_CHARS: usize = 200;

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub call: Duration,
    pub launch: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            call: Duration::from_secs(1),
            launch: Duration::from_secs(12),
        }
    }
}

#[derive(Serialize)]
struct Ids<'a> {
    instance_ids: &'a [&'a str],
}

#[derive(Serialize)]
struct NewSshKey<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    public_key: Option<&'a str>,
}

#[derive(Serialize)]
struct NewFilesystem<'a> {
    name: &'a str,
    region: &'a str,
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
struct Failed {
    error: Told,
}

#[derive(Default, Deserialize)]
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

pub struct LambdaClient {
    client: Client,
    base: String,
    pace: Pace,
    turns: Mutex<Turns>,
}

fn refused(status: u16, body: &[u8], kind: Kind) -> LambdaError {
    let told = serde_json::from_slice::<Failed>(body)
        .map(|failed| failed.error)
        .unwrap_or_default();
    let refused = Refused {
        status,
        code: told.code,
        message: told.message.chars().take(MOST_MESSAGE_CHARS).collect(),
    };
    match status {
        _ if refused.is_settled() => LambdaError::Refused(refused),
        429 => LambdaError::NotDone("Lambda asked for fewer calls".to_owned()),
        500.. if kind != Kind::Read => LambdaError::MaybeDone(format!("Lambda answered {status}")),
        300..=399 | 500.. => LambdaError::NotDone(format!("Lambda answered {status}")),
        _ => LambdaError::Refused(refused),
    }
}

fn below(folder: &str, id: &str) -> Result<String, LambdaError> {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
    if id.is_empty() || !id.bytes().all(known) {
        return Err(LambdaError::NotDone("that is not an ID".to_owned()));
    }
    Ok(format!("{folder}/{id}"))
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

impl LambdaClient {
    pub fn new(base: &str, pace: Pace) -> Result<Self, LambdaError> {
        let bad = |why: &str| LambdaError::NotDone(why.to_owned());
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
    ) -> Result<T, LambdaError> {
        self.turn(kind).await;
        let lost = |detail: String| match kind {
            Kind::Read => LambdaError::NotDone(detail),
            Kind::Change | Kind::Launch => LambdaError::MaybeDone(detail),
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
                LambdaError::NotDone("could not reach Lambda".to_owned())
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

    async fn read<T: DeserializeOwned>(&self, key: &str, path: &str) -> Result<T, LambdaError> {
        self.call(key, Kind::Read, Method::GET, path, None::<&()>)
            .await
    }

    async fn change<T: DeserializeOwned>(
        &self,
        key: &str,
        method: Method,
        path: &str,
        body: Option<&(impl Serialize + Sync)>,
    ) -> Result<T, LambdaError> {
        self.call(key, Kind::Change, method, path, body).await
    }

    pub async fn instance_types(
        &self,
        key: &str,
    ) -> Result<BTreeMap<String, Offered>, LambdaError> {
        self.read(key, "/instance-types").await
    }

    pub async fn images(&self, key: &str) -> Result<Vec<Image>, LambdaError> {
        self.read(key, "/images").await
    }

    pub async fn instances(&self, key: &str) -> Result<Vec<Instance>, LambdaError> {
        self.read(key, "/instances").await
    }

    pub async fn instance(&self, key: &str, id: &str) -> Result<Instance, LambdaError> {
        self.read(key, &below("/instances", id)?).await
    }

    pub async fn launch(&self, key: &str, launch: &Launch) -> Result<String, LambdaError> {
        let path = "/instance-operations/launch";
        let launched: Launched = self
            .call(key, Kind::Launch, Method::POST, path, Some(launch))
            .await?;
        match <[String; 1]>::try_from(launched.instance_ids) {
            Ok([id]) => Ok(id),
            Err(_) => Err(LambdaError::MaybeDone(
                "Lambda did not answer with one machine".to_owned(),
            )),
        }
    }

    pub async fn restart(&self, key: &str, instance_ids: &[&str]) -> Result<(), LambdaError> {
        let path = "/instance-operations/restart";
        self.change::<serde_json::Value>(key, Method::POST, path, Some(&Ids { instance_ids }))
            .await
            .map(|_| ())
    }

    pub async fn terminate(&self, key: &str, instance_ids: &[&str]) -> Result<(), LambdaError> {
        let path = "/instance-operations/terminate";
        self.change::<serde_json::Value>(key, Method::POST, path, Some(&Ids { instance_ids }))
            .await
            .map(|_| ())
    }

    pub async fn ssh_keys(&self, key: &str) -> Result<Vec<SshKey>, LambdaError> {
        self.read(key, "/ssh-keys").await
    }

    pub async fn add_ssh_key(
        &self,
        key: &str,
        name: &str,
        public_key: &str,
    ) -> Result<SshKey, LambdaError> {
        let body = NewSshKey {
            name,
            public_key: Some(public_key),
        };
        self.change(key, Method::POST, "/ssh-keys", Some(&body))
            .await
    }

    pub async fn make_ssh_key(&self, key: &str, name: &str) -> Result<SshKeyPair, LambdaError> {
        let body = NewSshKey {
            name,
            public_key: None,
        };
        self.change(key, Method::POST, "/ssh-keys", Some(&body))
            .await
    }

    pub async fn delete_ssh_key(&self, key: &str, id: &str) -> Result<(), LambdaError> {
        let path = below("/ssh-keys", id)?;
        self.change::<serde_json::Value>(key, Method::DELETE, &path, None::<&()>)
            .await
            .map(|_| ())
    }

    pub async fn filesystems(&self, key: &str) -> Result<Vec<Filesystem>, LambdaError> {
        self.read(key, "/filesystems").await
    }

    pub async fn create_filesystem(
        &self,
        key: &str,
        name: &str,
        region: &str,
    ) -> Result<Filesystem, LambdaError> {
        let body = NewFilesystem { name, region };
        self.change(key, Method::POST, "/filesystems", Some(&body))
            .await
    }

    pub async fn delete_filesystem(&self, key: &str, id: &str) -> Result<(), LambdaError> {
        let path = below("/filesystems", id)?;
        self.change::<serde_json::Value>(key, Method::DELETE, &path, None::<&()>)
            .await
            .map(|_| ())
    }
}
