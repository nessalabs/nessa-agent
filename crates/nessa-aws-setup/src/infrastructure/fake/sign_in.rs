use super::{Cloud, ACCESS_KEY, ACCOUNT, SECRET_KEY};
use crate::domain::REGIONS;
use axum::{
    extract::{Path, Query, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{from_fn_with_state, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_FIXED};
use serde_json::{json, Value};
use sha2::Digest as _;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const CENTER_CLIENT: &str = "center-client";
const CENTER_SECRET: &str = "center-client-secret";
const WEEK_SECONDS: u64 = 7 * 24 * 60 * 60;

#[derive(Clone, Debug)]
pub struct FakeCompany {
    pub start_url: String,
    pub region: String,
    pub accounts: Vec<(String, String, Vec<String>)>,
}

impl FakeCompany {
    pub fn example() -> Self {
        let roles = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        Self {
            start_url: "https://example.awsapps.com/start".to_owned(),
            region: "eu-west-1".to_owned(),
            accounts: vec![
                (
                    ACCOUNT.to_owned(),
                    "Production".to_owned(),
                    roles(&["AdministratorAccess", "ReadOnlyAccess"]),
                ),
                (
                    "000000000001".to_owned(),
                    "Sandbox".to_owned(),
                    roles(&["AdministratorAccess"]),
                ),
            ],
        }
    }
}

struct Code {
    console: bool,
    region: String,
    challenge: String,
    redirect: String,
}

pub struct FakeSignIn {
    pub session: String,
    pub company: FakeCompany,
    pub refuse: Option<String>,
    pub token_seconds: u64,
    pub grants: Vec<String>,
    pub slow: Option<(&'static str, Duration)>,
    pub before_renewal: Option<Box<dyn FnOnce() + Send>>,
    codes: BTreeMap<String, Code>,
    refresh: Option<String>,
    key: Option<Value>,
    access: Option<String>,
    made: u64,
}

impl Default for FakeSignIn {
    fn default() -> Self {
        Self {
            session: format!("arn:aws:iam::{ACCOUNT}:user/ada"),
            company: FakeCompany::example(),
            refuse: None,
            token_seconds: 900,
            grants: Vec::new(),
            slow: None,
            before_renewal: None,
            codes: BTreeMap::new(),
            refresh: None,
            key: None,
            access: None,
            made: 0,
        }
    }
}

type Shared = State<Arc<Mutex<Cloud>>>;
type Pairs = Query<BTreeMap<String, String>>;

fn lock(shared: &Arc<Mutex<Cloud>>) -> MutexGuard<'_, Cloud> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn said(status: StatusCode, body: Value) -> Response {
    (
        status,
        [("content-type", "application/json")],
        body.to_string(),
    )
        .into_response()
}

fn refused(code: &str, why: &str) -> Response {
    said(
        StatusCode::BAD_REQUEST,
        json!({ "error": code, "error_description": why }),
    )
}

fn held<'a>(body: &'a Value, name: &str) -> &'a str {
    body.get(name).and_then(Value::as_str).unwrap_or("")
}

fn proven(headers: &HeaderMap, url: &str) -> Option<Value> {
    let proof = headers.get("dpop")?.to_str().ok()?;
    let parts: Vec<&str> = proof.split('.').collect();
    let [header, claims, signature] = parts.as_slice() else {
        return None;
    };
    let json = |text: &str| -> Option<Value> {
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).ok()?).ok()
    };
    let key = json(header)?.get("jwk")?.clone();
    let claims_read = json(claims)?;
    if held(&claims_read, "htm") != "POST" || held(&claims_read, "htu") != url {
        return None;
    }
    let coordinate = |name: &str| URL_SAFE_NO_PAD.decode(held(&key, name)).ok();
    let point = [&[4u8][..], &coordinate("x")?, &coordinate("y")?].concat();
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
        .verify(
            format!("{header}.{claims}").as_bytes(),
            &URL_SAFE_NO_PAD.decode(signature).ok()?,
        )
        .ok()?;
    Some(key)
}

fn authorize(
    cloud: &mut Cloud,
    console: bool,
    region: String,
    asked: &BTreeMap<String, String>,
) -> Response {
    let ask = |name: &str| asked.get(name).cloned().unwrap_or_default();
    let redirect = ask("redirect_uri");
    let fits = redirect.starts_with("http://127.0.0.1:")
        && redirect.ends_with("/oauth/callback")
        && ask("response_type") == "code"
        && if console {
            ask("client_id") == "arn:aws:signin:::devtools/same-device"
                && ask("code_challenge_method") == "SHA-256"
                && ask("scope") == "openid"
        } else {
            ask("client_id") == CENTER_CLIENT
                && ask("code_challenge_method") == "S256"
                && ask("scopes") == "sso:account:access"
        };
    if !fits {
        return refused("invalid_request", "the authorization request does not fit");
    }
    let fake = &mut cloud.sign_in;
    let state = ask("state");
    if let Some(error) = &fake.refuse {
        return Redirect::to(&format!("{redirect}?error={error}&state={state}")).into_response();
    }
    fake.made += 1;
    let code = format!("code-{}", fake.made);
    fake.codes.insert(
        code.clone(),
        Code {
            console,
            region,
            challenge: ask("code_challenge"),
            redirect: redirect.clone(),
        },
    );
    Redirect::to(&format!("{redirect}?code={code}&state={state}")).into_response()
}

async fn console_authorize(
    State(shared): Shared,
    Path(region): Path<String>,
    Query(asked): Pairs,
) -> Response {
    authorize(&mut lock(&shared), true, region, &asked)
}

async fn center_authorize(
    State(shared): Shared,
    Path(region): Path<String>,
    Query(asked): Pairs,
) -> Response {
    authorize(&mut lock(&shared), false, region, &asked)
}

fn redeemed(fake: &mut FakeSignIn, console: bool, region: &str, body: &Value) -> bool {
    let Some(code) = fake.codes.remove(held(body, "code")) else {
        return false;
    };
    let challenge = URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(held(body, "codeVerifier")));
    code.console == console
        && code.region == region
        && code.challenge == challenge
        && code.redirect == held(body, "redirectUri")
}

fn next_refresh(fake: &mut FakeSignIn) -> String {
    fake.made += 1;
    let refresh = format!("refresh-{}", fake.made);
    fake.refresh = Some(refresh.clone());
    refresh
}

async fn console_token(
    State(shared): Shared,
    Path(region): Path<String>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let mut cloud = lock(&shared);
    let fake = &mut cloud.sign_in;
    let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let host = headers
        .get("host")
        .and_then(|host| host.to_str().ok())
        .unwrap_or("");
    let url = format!("http://{host}/signin/{region}/v1/token");
    let Some(key) = proven(&headers, &url) else {
        return refused("invalid_request", "the proof does not fit");
    };
    let grant = held(&body, "grantType").to_owned();
    if grant == "refresh_token" {
        if let Some(happens) = fake.before_renewal.take() {
            happens();
        }
    }
    let taken = match grant.as_str() {
        "authorization_code" => redeemed(fake, true, &region, &body),
        "refresh_token" => {
            fake.refresh.as_deref() == Some(held(&body, "refreshToken"))
                && fake.key.as_ref() == Some(&key)
        }
        _ => false,
    };
    if !taken {
        return said(
            StatusCode::FORBIDDEN,
            json!({ "error": "TOKEN_EXPIRED", "message": "sign in again" }),
        );
    }
    fake.grants.push(format!("console {grant}"));
    fake.key = Some(key);
    let refresh = next_refresh(fake);
    let mut answer = json!({
        "accessToken": {
            "accessKeyId": ACCESS_KEY,
            "secretAccessKey": SECRET_KEY,
            "sessionToken": "fake-console-session",
        },
        "tokenType": "aws_sigv4",
        "expiresIn": fake.token_seconds,
        "refreshToken": refresh,
    });
    if grant == "authorization_code" {
        let claims = URL_SAFE_NO_PAD.encode(json!({ "sub": fake.session }).to_string());
        answer["idToken"] = format!("e30.{claims}.c2ln").into();
    }
    said(StatusCode::OK, answer)
}

async fn register(State(shared): Shared, Path(region): Path<String>, body: String) -> Response {
    let mut cloud = lock(&shared);
    let fake = &mut cloud.sign_in;
    let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let known = REGIONS.iter().any(|known| known.id == region);
    if !known || held(&body, "issuerUrl") != fake.company.start_url || region != fake.company.region
    {
        return refused("invalid_request", "Invalid start url provided");
    }
    if body["redirectUris"] != json!(["http://127.0.0.1/oauth/callback"]) {
        return refused("invalid_redirect_uri", "the redirect does not fit");
    }
    fake.grants.push(format!("registered {region}"));
    let expires = nessa_aws::credentials::wall_ms() / 1000 + WEEK_SECONDS;
    said(
        StatusCode::OK,
        json!({
            "clientId": CENTER_CLIENT,
            "clientSecret": CENTER_SECRET,
            "clientSecretExpiresAt": expires,
        }),
    )
}

async fn center_token(State(shared): Shared, Path(region): Path<String>, body: String) -> Response {
    let mut cloud = lock(&shared);
    let fake = &mut cloud.sign_in;
    let body: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let grant = held(&body, "grantType").to_owned();
    if grant == "refresh_token" {
        if let Some(happens) = fake.before_renewal.take() {
            happens();
        }
    }
    let ours = held(&body, "clientId") == CENTER_CLIENT
        && held(&body, "clientSecret") == CENTER_SECRET
        && region == fake.company.region;
    let taken = ours
        && match grant.as_str() {
            "authorization_code" => redeemed(fake, false, &region, &body),
            "refresh_token" => fake.refresh.as_deref() == Some(held(&body, "refreshToken")),
            _ => false,
        };
    if !taken {
        return refused("invalid_grant", "sign in again");
    }
    fake.grants.push(format!("company {grant}"));
    let refresh = next_refresh(fake);
    let access = format!("access-{}", fake.made);
    fake.access = Some(access.clone());
    said(
        StatusCode::OK,
        json!({
            "accessToken": access,
            "expiresIn": fake.token_seconds,
            "refreshToken": refresh,
            "tokenType": "Bearer",
        }),
    )
}

fn admitted(fake: &FakeSignIn, region: &str, headers: &HeaderMap) -> bool {
    let bearer = headers
        .get("x-amz-sso_bearer_token")
        .and_then(|value| value.to_str().ok());
    region == fake.company.region && bearer.is_some() && bearer == fake.access.as_deref()
}

fn unauthorized() -> Response {
    said(
        StatusCode::UNAUTHORIZED,
        json!({ "message": "Session token not found or invalid" }),
    )
}

async fn accounts(
    State(shared): Shared,
    Path(region): Path<String>,
    Query(asked): Pairs,
    headers: HeaderMap,
) -> Response {
    let cloud = lock(&shared);
    let fake = &cloud.sign_in;
    if !admitted(fake, &region, &headers) {
        return unauthorized();
    }
    let number = |name: &str| asked.get(name).and_then(|text| text.parse::<usize>().ok());
    let from = number("next_token").unwrap_or(0);
    let to = from + number("max_result").unwrap_or(20);
    let page: Vec<Value> = fake
        .company
        .accounts
        .iter()
        .skip(from)
        .take(to - from)
        .map(|(id, name, _)| json!({ "accountId": id, "accountName": name }))
        .collect();
    let next = (to < fake.company.accounts.len()).then(|| to.to_string());
    said(
        StatusCode::OK,
        json!({ "accountList": page, "nextToken": next }),
    )
}

fn roles_of<'a>(fake: &'a FakeSignIn, asked: &BTreeMap<String, String>) -> &'a [String] {
    fake.company
        .accounts
        .iter()
        .find(|(id, ..)| Some(id) == asked.get("account_id"))
        .map_or(&[], |(_, _, roles)| roles.as_slice())
}

async fn roles(
    State(shared): Shared,
    Path(region): Path<String>,
    Query(asked): Pairs,
    headers: HeaderMap,
) -> Response {
    let cloud = lock(&shared);
    let fake = &cloud.sign_in;
    if !admitted(fake, &region, &headers) {
        return unauthorized();
    }
    let roles: Vec<Value> = roles_of(fake, &asked)
        .iter()
        .map(|role| json!({ "roleName": role }))
        .collect();
    said(StatusCode::OK, json!({ "roleList": roles }))
}

async fn role_keys(
    State(shared): Shared,
    Path(region): Path<String>,
    Query(asked): Pairs,
    headers: HeaderMap,
) -> Response {
    let cloud = lock(&shared);
    let fake = &cloud.sign_in;
    if !admitted(fake, &region, &headers) {
        return unauthorized();
    }
    let role = asked.get("role_name").cloned().unwrap_or_default();
    if !roles_of(fake, &asked).contains(&role) {
        return said(StatusCode::FORBIDDEN, json!({ "message": "No access" }));
    }
    said(
        StatusCode::OK,
        json!({ "roleCredentials": {
            "accessKeyId": ACCESS_KEY,
            "secretAccessKey": SECRET_KEY,
            "sessionToken": "fake-company-session",
            "expiration": nessa_aws::credentials::wall_ms() + 3_600_000,
        }}),
    )
}

async fn plan(State(shared): Shared, body: String) -> Response {
    let mut cloud = lock(&shared);
    let fake = &mut cloud.sign_in;
    match body.trim() {
        "refuse" => fake.refuse = Some("access_denied".to_owned()),
        "allow" => fake.refuse = None,
        "sign-out" => {
            fake.refresh = None;
            fake.access = None;
        }
        "short" => fake.token_seconds = 1,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn slowly(State(shared): Shared, request: Request, next: Next) -> Response {
    let slow = lock(&shared).sign_in.slow;
    if let Some((_, wait)) = slow.filter(|(path, _)| request.uri().path().ends_with(path)) {
        nessa_timer::clock::sleep(wait).await;
    }
    next.run(request).await
}

pub fn routes(shared: Arc<Mutex<Cloud>>) -> Router<Arc<Mutex<Cloud>>> {
    Router::new()
        .route("/signin/{region}/v1/authorize", get(console_authorize))
        .route("/signin/{region}/v1/token", post(console_token))
        .route("/oidc/{region}/client/register", post(register))
        .route("/oidc/{region}/authorize", get(center_authorize))
        .route("/oidc/{region}/token", post(center_token))
        .route("/portal/{region}/assignment/accounts", get(accounts))
        .route("/portal/{region}/assignment/roles", get(roles))
        .route("/portal/{region}/federation/credentials", get(role_keys))
        .route("/__fake/sign-in", post(plan))
        .layer(from_fn_with_state(shared, slowly))
}
