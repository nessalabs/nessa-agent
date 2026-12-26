use super::dpop::DpopKey;
use crate::application::{AwsDoor, CenterClient, CenterGrant, ConsoleGrant, Hidden, Listed, Proof};
use crate::domain::{is_account, is_region, AwsAccount, SignInCause, REGIONS};
use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use nessa_aws::credentials::{expiration_text, wall_ms};
use nessa_aws::{AwsKeys, SecretValue};
use serde_json::{json, Value};
use sha2::Digest as _;
use std::time::Duration;

const CONSOLE_CLIENT: &str = "arn:aws:signin:::devtools/same-device";
const CENTER_SCOPE: &str = "sso:account:access";
const CENTER_RETURN: &str = "http://127.0.0.1/oauth/callback";
const CLIENT_NAME: &str = "Nessa";
const ACCOUNT_PAGES: usize = 10;
const ACCOUNTS_LISTED: usize = 256;
const ROLES_LISTED: usize = 256;
const ROLE_PAGES: usize = 3;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reach {
    Aws,
    StandIn(String),
}

impl Reach {
    fn console(&self, region: &str) -> String {
        match self {
            Self::Aws => format!("https://{region}.signin.aws.amazon.com"),
            Self::StandIn(endpoint) => format!("{endpoint}/signin/{region}"),
        }
    }

    fn center(&self, region: &str) -> String {
        match self {
            Self::Aws => format!("https://oidc.{region}.amazonaws.com"),
            Self::StandIn(endpoint) => format!("{endpoint}/oidc/{region}"),
        }
    }

    fn portal(&self, region: &str) -> String {
        match self {
            Self::Aws => format!("https://portal.sso.{region}.amazonaws.com"),
            Self::StandIn(endpoint) => format!("{endpoint}/portal/{region}"),
        }
    }
}

#[derive(Clone)]
pub struct AwsDoors {
    http: reqwest::Client,
    reach: Reach,
}

fn text<'a>(answer: &'a Value, name: &str) -> Result<&'a str, SignInCause> {
    answer
        .get(name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(SignInCause::Refused)
}

fn number(answer: &Value, name: &str) -> Result<u64, SignInCause> {
    answer
        .get(name)
        .and_then(Value::as_u64)
        .ok_or(SignInCause::Refused)
}

fn expiry(seconds: u64) -> Result<String, SignInCause> {
    expiration_text(wall_ms().saturating_add(seconds.saturating_mul(1000)))
        .ok_or(SignInCause::Refused)
}

fn with_query(base: &str, pairs: &[(&str, &str)]) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish();
    format!("{base}?{query}")
}

fn challenge(proof: &Proof) -> String {
    URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(proof.verifier.expose().as_bytes()))
}

fn random_text(bytes: usize) -> Result<String, SignInCause> {
    let mut random = vec![0u8; bytes];
    getrandom::fill(&mut random).map_err(|_| SignInCause::Unreachable)?;
    Ok(URL_SAFE_NO_PAD.encode(random))
}

fn claims(id_token: &str) -> Option<Value> {
    let payload = id_token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub(super) fn is_session(text: &str) -> bool {
    text.starts_with("arn:")
        && text.len() <= 512
        && text.split(':').nth(4).is_some_and(is_account)
        && text.bytes().all(|byte| byte.is_ascii_graphic())
}

pub(super) fn is_role(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+=,.@_-".contains(&byte))
}

impl AwsDoors {
    pub fn new(reach: Reach, call: Duration) -> Result<Self, String> {
        nessa_aws::install_tls_backend();
        let http = reqwest::Client::builder()
            .connect_timeout(call.min(Duration::from_secs(10)))
            .timeout(call)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| format!("http client: {error}"))?;
        Ok(Self { http, reach })
    }

    async fn answer(&self, request: reqwest::RequestBuilder) -> Result<Value, SignInCause> {
        let answer = request.send().await.map_err(|_| SignInCause::Unreachable)?;
        let status = answer.status();
        let body = answer.bytes().await.map_err(|_| SignInCause::Unreachable)?;
        let read = serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(read);
        }
        if status.is_server_error() || status.as_u16() == 429 {
            return Err(SignInCause::Unreachable);
        }
        let said = |name: &str| read.get(name).and_then(Value::as_str).unwrap_or("");
        Err(if said("error") == "INSUFFICIENT_PERMISSIONS" {
            SignInCause::NotAllowed
        } else if said("error_description")
            .to_ascii_lowercase()
            .contains("start url")
        {
            SignInCause::UnknownAddress
        } else {
            SignInCause::Refused
        })
    }

    async fn post(
        &self,
        url: &str,
        body: &Value,
        proof: Option<String>,
    ) -> Result<Value, SignInCause> {
        let mut request = self
            .http
            .post(url)
            .header("content-type", "application/json")
            .body(body.to_string());
        if let Some(proof) = proof {
            request = request.header("DPoP", proof);
        }
        self.answer(request).await
    }

    async fn console_token(
        &self,
        region: &str,
        key: &DpopKey,
        body: &Value,
    ) -> Result<Value, SignInCause> {
        let url = format!("{}/v1/token", self.reach.console(region));
        let proof = key
            .proof(&url, wall_ms())
            .map_err(|_| SignInCause::Refused)?;
        self.post(&url, body, Some(proof)).await
    }

    pub(super) async fn renewed_console(
        &self,
        cache: &Value,
        profile_region: &str,
    ) -> Result<Value, SignInCause> {
        let region = cache
            .get("signInRegion")
            .and_then(Value::as_str)
            .filter(|region| is_region(region))
            .unwrap_or(profile_region);
        let key = DpopKey::from_pem(text(cache, "dpopKey")?).map_err(|_| SignInCause::Refused)?;
        let answer = self
            .console_token(
                region,
                &key,
                &json!({
                    "clientId": text(cache, "clientId")?,
                    "grantType": "refresh_token",
                    "refreshToken": text(cache, "refreshToken")?,
                }),
            )
            .await?;
        let account = cache
            .pointer("/accessToken/accountId")
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut renewed = cache.clone();
        renewed["accessToken"] = console_keys(&answer, account)?;
        if let Ok(refresh) = text(&answer, "refreshToken") {
            renewed["refreshToken"] = refresh.into();
        }
        Ok(renewed)
    }

    pub(super) async fn renewed_center(&self, cache: &Value) -> Result<Value, SignInCause> {
        let region = text(cache, "region")?;
        if !is_region(region) {
            return Err(SignInCause::Refused);
        }
        let answer = self
            .post(
                &format!("{}/token", self.reach.center(region)),
                &json!({
                    "grantType": "refresh_token",
                    "clientId": text(cache, "clientId")?,
                    "clientSecret": text(cache, "clientSecret")?,
                    "refreshToken": text(cache, "refreshToken")?,
                }),
                None,
            )
            .await?;
        let mut renewed = cache.clone();
        renewed["accessToken"] = text(&answer, "accessToken")?.into();
        renewed["expiresAt"] = expiry(number(&answer, "expiresIn")?)?.into();
        if let Ok(refresh) = text(&answer, "refreshToken") {
            renewed["refreshToken"] = refresh.into();
        }
        Ok(renewed)
    }

    async fn portal(
        &self,
        region: &str,
        access: &str,
        path: &str,
        pairs: &[(&str, &str)],
    ) -> Result<Value, SignInCause> {
        let url = with_query(&format!("{}{path}", self.reach.portal(region)), pairs);
        let request = self.http.get(url).header("x-amz-sso_bearer_token", access);
        self.answer(request).await
    }

    pub(super) async fn role_keys(
        &self,
        region: &str,
        access: &str,
        account: &str,
        role: &str,
    ) -> Result<AwsKeys, SignInCause> {
        let answer = self
            .portal(
                region,
                access,
                "/federation/credentials",
                &[("role_name", role), ("account_id", account)],
            )
            .await?;
        let keys = answer.get("roleCredentials").ok_or(SignInCause::Refused)?;
        Ok(AwsKeys {
            access_key: text(keys, "accessKeyId")?.to_owned(),
            secret_key: SecretValue::new(text(keys, "secretAccessKey")?),
            session_token: Some(SecretValue::new(text(keys, "sessionToken")?)),
            expires_at_ms: Some(number(keys, "expiration")?),
        })
    }
}

fn console_keys(answer: &Value, account: &str) -> Result<Value, SignInCause> {
    let keys = answer.get("accessToken").ok_or(SignInCause::Refused)?;
    Ok(json!({
        "accessKeyId": text(keys, "accessKeyId")?,
        "secretAccessKey": text(keys, "secretAccessKey")?,
        "sessionToken": text(keys, "sessionToken")?,
        "accountId": account,
        "expiresAt": expiry(number(answer, "expiresIn")?)?,
    }))
}

#[async_trait]
impl AwsDoor for AwsDoors {
    fn proof(&self) -> Result<Proof, SignInCause> {
        Ok(Proof {
            state: random_text(24)?,
            verifier: Hidden::new(random_text(48)?),
        })
    }

    fn console_url(&self, region: &str, redirect: &str, proof: &Proof) -> String {
        with_query(
            &format!("{}/v1/authorize", self.reach.console(region)),
            &[
                ("response_type", "code"),
                ("client_id", CONSOLE_CLIENT),
                ("state", &proof.state),
                ("code_challenge_method", "SHA-256"),
                ("scope", "openid"),
                ("redirect_uri", redirect),
                ("code_challenge", &challenge(proof)),
            ],
        )
    }

    async fn console_grant(
        &self,
        region: &str,
        redirect: &str,
        proof: &Proof,
        code: &str,
    ) -> Result<ConsoleGrant, SignInCause> {
        let key = DpopKey::fresh().map_err(|_| SignInCause::Refused)?;
        let answer = self
            .console_token(
                region,
                &key,
                &json!({
                    "clientId": CONSOLE_CLIENT,
                    "grantType": "authorization_code",
                    "code": code,
                    "codeVerifier": proof.verifier.expose(),
                    "redirectUri": redirect,
                }),
            )
            .await?;
        let id_token = text(&answer, "idToken")?;
        let claims = claims(id_token).ok_or(SignInCause::Refused)?;
        let session = text(&claims, "sub")?;
        if !is_session(session) {
            return Err(SignInCause::Refused);
        }
        let account = session.split(':').nth(4).unwrap_or("");
        let cache = json!({
            "accessToken": console_keys(&answer, account)?,
            "tokenType": text(&answer, "tokenType")?,
            "clientId": CONSOLE_CLIENT,
            "refreshToken": text(&answer, "refreshToken")?,
            "idToken": id_token,
            "dpopKey": key.pem().expose(),
            "signInRegion": region,
        });
        Ok(ConsoleGrant {
            session: session.to_owned(),
            cache: Hidden::new(cache.to_string()),
        })
    }

    async fn center_client(
        &self,
        start_url: &str,
        guess: &str,
    ) -> Result<CenterClient, SignInCause> {
        let mut heard = match self.registered(start_url, guess).await {
            Ok(client) => return Ok(client),
            Err(cause) => cause,
        };
        if !matches!(
            heard,
            SignInCause::UnknownAddress | SignInCause::Unreachable
        ) {
            return Err(heard);
        }
        let mut asked = tokio::task::JoinSet::new();
        for region in REGIONS.iter().filter(|region| region.id != guess) {
            let doors = self.clone();
            let start_url = start_url.to_owned();
            asked.spawn(async move { doors.registered(&start_url, region.id).await });
        }
        while let Some(answer) = asked.join_next().await {
            match answer {
                Ok(Ok(client)) => return Ok(client),
                Ok(Err(SignInCause::UnknownAddress)) => heard = SignInCause::UnknownAddress,
                Ok(Err(_)) | Err(_) => {}
            }
        }
        Err(heard)
    }

    fn center_url(&self, client: &CenterClient, redirect: &str, proof: &Proof) -> String {
        with_query(
            &format!("{}/authorize", self.reach.center(&client.region)),
            &[
                ("response_type", "code"),
                ("client_id", &client.id),
                ("redirect_uri", redirect),
                ("state", &proof.state),
                ("code_challenge_method", "S256"),
                ("scopes", CENTER_SCOPE),
                ("code_challenge", &challenge(proof)),
            ],
        )
    }

    async fn center_grant(
        &self,
        client: &CenterClient,
        redirect: &str,
        proof: &Proof,
        code: &str,
    ) -> Result<CenterGrant, SignInCause> {
        let answer = self
            .post(
                &format!("{}/token", self.reach.center(&client.region)),
                &json!({
                    "grantType": "authorization_code",
                    "clientId": client.id,
                    "clientSecret": client.secret.expose(),
                    "redirectUri": redirect,
                    "codeVerifier": proof.verifier.expose(),
                    "code": code,
                }),
                None,
            )
            .await?;
        let access = text(&answer, "accessToken")?;
        let mut cache = json!({
            "startUrl": client.start_url,
            "region": client.region,
            "accessToken": access,
            "expiresAt": expiry(number(&answer, "expiresIn")?)?,
            "clientId": client.id,
            "clientSecret": client.secret.expose(),
            "registrationExpiresAt": expiration_text(client.expires_at_ms)
                .ok_or(SignInCause::Refused)?,
        });
        if let Ok(refresh) = text(&answer, "refreshToken") {
            cache["refreshToken"] = refresh.into();
        }
        Ok(CenterGrant {
            start_url: client.start_url.clone(),
            region: client.region.clone(),
            access: Hidden::new(access),
            cache: Hidden::new(cache.to_string()),
        })
    }

    async fn accounts(&self, grant: &CenterGrant) -> Result<Listed<AwsAccount>, SignInCause> {
        let mut accounts = Vec::new();
        let mut next: Option<String> = None;
        for _ in 0..ACCOUNT_PAGES {
            let mut pairs = vec![("max_result", "100")];
            if let Some(next) = &next {
                pairs.push(("next_token", next));
            }
            let answer = self
                .portal(
                    &grant.region,
                    grant.access.expose(),
                    "/assignment/accounts",
                    &pairs,
                )
                .await?;
            for account in items(&answer, "accountList") {
                let id = text(account, "accountId")?;
                if is_account(id) {
                    let name = text(account, "accountName").unwrap_or(id);
                    accounts.push(AwsAccount {
                        id: id.to_owned(),
                        name: name.chars().take(128).collect(),
                    });
                }
            }
            next = text(&answer, "nextToken").ok().map(str::to_owned);
            if next.is_none() || accounts.len() > ACCOUNTS_LISTED {
                break;
            }
        }
        let truncated = next.is_some() || accounts.len() > ACCOUNTS_LISTED;
        accounts.truncate(ACCOUNTS_LISTED);
        accounts.sort_by_key(|account| (account.name.to_lowercase(), account.id.clone()));
        Ok(Listed {
            items: accounts,
            truncated,
        })
    }

    async fn roles(
        &self,
        grant: &CenterGrant,
        account: &str,
    ) -> Result<Listed<String>, SignInCause> {
        let mut roles = Vec::new();
        let mut next: Option<String> = None;
        for _ in 0..ROLE_PAGES {
            let mut pairs = vec![("max_result", "100"), ("account_id", account)];
            if let Some(next) = &next {
                pairs.push(("next_token", next));
            }
            let answer = self
                .portal(
                    &grant.region,
                    grant.access.expose(),
                    "/assignment/roles",
                    &pairs,
                )
                .await?;
            roles.extend(
                items(&answer, "roleList")
                    .iter()
                    .filter_map(|role| text(role, "roleName").ok())
                    .filter(|role| is_role(role))
                    .map(str::to_owned),
            );
            next = text(&answer, "nextToken").ok().map(str::to_owned);
            if next.is_none() || roles.len() > ROLES_LISTED {
                break;
            }
        }
        let truncated = next.is_some() || roles.len() > ROLES_LISTED;
        roles.truncate(ROLES_LISTED);
        roles.sort();
        Ok(Listed {
            items: roles,
            truncated,
        })
    }

    async fn reaches(
        &self,
        grant: &CenterGrant,
        account: &str,
        role: &str,
    ) -> Result<(), SignInCause> {
        match self
            .role_keys(&grant.region, grant.access.expose(), account, role)
            .await
        {
            Ok(_) => Ok(()),
            Err(SignInCause::Unreachable) => Err(SignInCause::Unreachable),
            Err(_) => Err(SignInCause::NoAccess),
        }
    }
}

fn items<'a>(answer: &'a Value, name: &str) -> &'a [Value] {
    answer
        .get(name)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

impl AwsDoors {
    async fn registered(&self, start_url: &str, region: &str) -> Result<CenterClient, SignInCause> {
        let answer = self
            .post(
                &format!("{}/client/register", self.reach.center(region)),
                &json!({
                    "clientName": CLIENT_NAME,
                    "clientType": "public",
                    "grantTypes": ["authorization_code", "refresh_token"],
                    "redirectUris": [CENTER_RETURN],
                    "issuerUrl": start_url,
                    "scopes": [CENTER_SCOPE],
                }),
                None,
            )
            .await?;
        Ok(CenterClient {
            start_url: start_url.to_owned(),
            region: region.to_owned(),
            id: text(&answer, "clientId")?.to_owned(),
            secret: Hidden::new(text(&answer, "clientSecret")?),
            expires_at_ms: number(&answer, "clientSecretExpiresAt")?.saturating_mul(1000),
        })
    }
}
