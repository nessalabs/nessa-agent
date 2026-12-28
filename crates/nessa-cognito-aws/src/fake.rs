use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use nessa_aws::sigv4::{self, Request, Signing, ALGORITHM};
use serde::Deserialize;
use serde_json::{json, Value};

pub const ACCESS_KEY: &str = "AKIAFAKECOGNITO00000";
pub const SECRET_KEY: &str = "fake-cognito-secret-never-shown";
pub const SERVICE: &str = "cognito-idp";
const TARGET_PREFIX: &str = "AWSCognitoIdentityProviderService.";
const CONTENT_TYPE: &str = "application/x-amz-json-1.1";
const MAX_SKEW_MINUTES: i64 = 5;
const MAX_LIMIT: usize = 60;
const FORCE_CHANGE_PASSWORD: &str = "FORCE_CHANGE_PASSWORD";
const SEARCHABLE: [&str; 10] = [
    "username",
    "email",
    "phone_number",
    "name",
    "given_name",
    "family_name",
    "preferred_username",
    "cognito:user_status",
    "status",
    "sub",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FakeUser {
    pub username: String,
    pub subject: String,
    pub attributes: BTreeMap<String, String>,
    pub enabled: bool,
    pub status: String,
    pub created: u64,
    pub groups: BTreeSet<String>,
    pub signed_out: u32,
}

struct Cursor {
    operation: &'static str,
    scope: String,
    offset: usize,
}

struct Service {
    pool: String,
    region: String,
    email_sign_in: bool,
    users: Vec<FakeUser>,
    groups: BTreeSet<String>,
    cursors: BTreeMap<String, Cursor>,
    page_size: usize,
    made: u64,
    throttled: bool,
    failing: Vec<Failing>,
    calls: Vec<String>,
    call_times: Vec<std::time::Instant>,
    accepting: Vec<(String, String)>,
    invitations: Vec<String>,
}

struct Failing {
    operation: String,
    passes: usize,
    status: u16,
    kind: String,
}

type Shared = Arc<Mutex<Service>>;

pub struct FakeCognito {
    service: Shared,
    address: SocketAddr,
    runtime: Option<tokio::runtime::Runtime>,
}

type Refused = (StatusCode, &'static str);

const INVALID: Refused = (StatusCode::BAD_REQUEST, "InvalidParameterException");
const NO_RESOURCE: Refused = (StatusCode::BAD_REQUEST, "ResourceNotFoundException");
const NO_USER: Refused = (StatusCode::BAD_REQUEST, "UserNotFoundException");
const BAD_SIGNATURE: Refused = (StatusCode::BAD_REQUEST, "InvalidSignatureException");
const UNSIGNED: Refused = (
    StatusCode::BAD_REQUEST,
    "MissingAuthenticationTokenException",
);
const UNKNOWN_KEY: Refused = (StatusCode::BAD_REQUEST, "UnrecognizedClientException");
const UNKNOWN_OPERATION: Refused = (StatusCode::BAD_REQUEST, "UnknownOperationException");
const UNREADABLE: Refused = (StatusCode::BAD_REQUEST, "SerializationException");
const THROTTLED: Refused = (StatusCode::BAD_REQUEST, "TooManyRequestsException");
const USER_EXISTS: Refused = (StatusCode::BAD_REQUEST, "UsernameExistsException");
const WRONG_STATE: Refused = (StatusCode::BAD_REQUEST, "UnsupportedUserStateException");

fn held(service: &Shared) -> MutexGuard<'_, Service> {
    service
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn refused(status: StatusCode, kind: &str) -> Response {
    (
        status,
        [("content-type", "application/x-amz-json-1.0")],
        json!({ "__type": kind, "message": kind }).to_string(),
    )
        .into_response()
}

fn answered(body: Value) -> Response {
    (
        StatusCode::OK,
        [("content-type", "application/x-amz-json-1.0")],
        body.to_string(),
    )
        .into_response()
}

fn now_seconds() -> i64 {
    nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .unwrap_or_default()
}

fn recent(stated: &str) -> bool {
    let now = now_seconds();
    (-MAX_SKEW_MINUTES..=MAX_SKEW_MINUTES).any(|minutes| {
        sigv4::amz_date(now + minutes * 60)
            .is_some_and(|near| stated.len() == near.len() && stated.get(..13) == near.get(..13))
    })
}

fn part<'a>(authorization: &'a str, name: &str) -> Option<&'a str> {
    authorization
        .split(name)
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .map(str::trim)
}

fn signed(region: &str, headers: &HeaderMap, body: &[u8]) -> Result<(), Refused> {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let authorization = header("authorization").ok_or(UNSIGNED)?;
    if !authorization.starts_with(ALGORITHM) {
        return Err(UNSIGNED);
    }
    let credential = part(authorization, "Credential=").ok_or(UNSIGNED)?;
    let names = part(authorization, "SignedHeaders=").ok_or(UNSIGNED)?;
    let amz_date = header("x-amz-date").ok_or(UNSIGNED)?;
    let scope: Vec<&str> = credential.split('/').collect();
    let [access_key, date, stated_region, service, "aws4_request"] = scope[..] else {
        return Err(BAD_SIGNATURE);
    };
    if access_key != ACCESS_KEY {
        return Err(UNKNOWN_KEY);
    }
    if stated_region != region || service != SERVICE || amz_date.get(..8) != Some(date) {
        return Err(BAD_SIGNATURE);
    }
    if !recent(amz_date) {
        return Err(BAD_SIGNATURE);
    }
    let mut listed = Vec::new();
    for name in names.split(';') {
        listed.push((name, header(name).ok_or(BAD_SIGNATURE)?));
    }
    let required = ["host", "x-amz-date"];
    if !required
        .iter()
        .all(|name| listed.iter().any(|(listed, _)| listed == name))
    {
        return Err(BAD_SIGNATURE);
    }
    let expected = sigv4::authorization(
        &Signing {
            access_key: ACCESS_KEY,
            secret_key: SECRET_KEY,
            region,
            service: SERVICE,
            amz_date,
        },
        &Request {
            method: "POST",
            path: "/",
            query: "",
            headers: &listed,
            payload: body,
        },
    );
    if expected == authorization {
        Ok(())
    } else {
        Err(BAD_SIGNATURE)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Attribute {
    name: String,
    #[serde(default)]
    value: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ListUsers {
    user_pool_id: String,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    pagination_token: Option<String>,
    #[serde(default)]
    filter: Option<String>,
    #[serde(default)]
    attributes_to_get: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ListUsersInGroup {
    user_pool_id: String,
    group_name: String,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    next_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct AdminCreateUser {
    user_pool_id: String,
    username: String,
    #[serde(default)]
    user_attributes: Vec<Attribute>,
    #[serde(default)]
    desired_delivery_mediums: Vec<String>,
    #[serde(default)]
    message_action: Option<String>,
    #[serde(default)]
    force_alias_creation: Option<bool>,
    #[serde(default)]
    temporary_password: Option<String>,
    #[serde(default)]
    validation_data: Option<Vec<Attribute>>,
    #[serde(default)]
    client_metadata: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct OnUser {
    user_pool_id: String,
    username: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct OnGroup {
    user_pool_id: String,
    username: String,
    group_name: String,
}

fn read<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, Refused> {
    serde_json::from_slice(body).map_err(|_| UNREADABLE)
}

fn is_pool_id(text: &str) -> bool {
    let Some((region, id)) = text.split_once('_') else {
        return false;
    };
    let word = |text: &str, also: &[u8]| {
        !text.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || also.contains(&byte))
    };
    text.len() <= 55 && word(region, b"-_") && word(id, b"")
}

enum Match {
    Exactly,
    StartsWith,
}

struct Filter {
    attribute: String,
    how: Match,
    value: String,
}

fn filter(text: &str) -> Result<Filter, Refused> {
    if text.len() > 256 {
        return Err(INVALID);
    }
    let text = text.trim();
    let at = text.find(['=', '^']).ok_or(INVALID)?;
    let attribute = text[..at].trim().trim_matches('"').to_owned();
    let (how, rest) = match text[at..].strip_prefix("^=") {
        Some(rest) => (Match::StartsWith, rest),
        None => (Match::Exactly, text[at..].strip_prefix('=').ok_or(INVALID)?),
    };
    let quoted = rest
        .trim()
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or(INVALID)?;
    let mut value = String::new();
    let mut characters = quoted.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => value.push(characters.next().ok_or(INVALID)?),
            '"' => return Err(INVALID),
            other => value.push(other),
        }
    }
    if !SEARCHABLE.contains(&attribute.as_str()) {
        return Err(INVALID);
    }
    Ok(Filter {
        attribute,
        how,
        value,
    })
}

impl Filter {
    fn admits(&self, user: &FakeUser) -> bool {
        let (held, fold) = match self.attribute.as_str() {
            "username" => (Some(user.username.clone()), false),
            "sub" => (Some(user.subject.clone()), false),
            "cognito:user_status" => (Some(user.status.clone()), true),
            "status" => (
                Some(if user.enabled { "Enabled" } else { "Disabled" }.to_owned()),
                false,
            ),
            name => (user.attributes.get(name).cloned(), false),
        };
        let Some(held) = held else {
            return false;
        };
        let (held, wanted) = if fold {
            (held.to_ascii_lowercase(), self.value.to_ascii_lowercase())
        } else {
            (held, self.value.clone())
        };
        match self.how {
            Match::Exactly => held == wanted,
            Match::StartsWith => held.starts_with(&wanted),
        }
    }
}

fn shown(user: &FakeUser) -> Value {
    let mut attributes = vec![json!({ "Name": "sub", "Value": user.subject })];
    attributes.extend(
        user.attributes
            .iter()
            .map(|(name, value)| json!({ "Name": name, "Value": value })),
    );
    json!({
        "Username": user.username,
        "Attributes": attributes,
        "Enabled": user.enabled,
        "UserStatus": user.status,
        "UserCreateDate": user.created as f64 + 0.578,
        "UserLastModifiedDate": user.created as f64 + 0.578,
    })
}

impl Service {
    fn pool(&self, stated: &str) -> Result<(), Refused> {
        if !is_pool_id(stated) {
            Err(INVALID)
        } else if stated != self.pool {
            Err(NO_RESOURCE)
        } else {
            Ok(())
        }
    }

    fn find(&self, name: &str) -> Result<usize, Refused> {
        self.users
            .iter()
            .position(|user| {
                user.username == name
                    || user.subject == name
                    || (self.email_sign_in
                        && user
                            .attributes
                            .get("email")
                            .is_some_and(|email| email.eq_ignore_ascii_case(name)))
            })
            .ok_or(NO_USER)
    }

    fn page(
        &mut self,
        operation: &'static str,
        scope: String,
        limit: Option<i64>,
        token: Option<String>,
        token_field: &str,
        admits: impl Fn(&FakeUser) -> bool,
    ) -> Result<Value, Refused> {
        let limit = match limit {
            None => MAX_LIMIT,
            Some(limit) => usize::try_from(limit)
                .ok()
                .filter(|limit| *limit <= MAX_LIMIT)
                .ok_or(INVALID)?,
        };
        let from = match token {
            None => 0,
            Some(token) => {
                let cursor = self.cursors.get(&token).ok_or(INVALID)?;
                if cursor.operation != operation || cursor.scope != scope {
                    return Err(INVALID);
                }
                cursor.offset
            }
        };
        let size = limit.min(self.page_size).max(1);
        let end = (from + size).min(self.users.len());
        let users: Vec<Value> = self
            .users
            .get(from..end)
            .unwrap_or_default()
            .iter()
            .filter(|user| admits(user))
            .map(shown)
            .collect();
        let mut answer = json!({ "Users": users });
        if end < self.users.len() {
            self.made += 1;
            let token = format!("page+{}/{}==", self.made, end);
            self.cursors.insert(
                token.clone(),
                Cursor {
                    operation,
                    scope,
                    offset: end,
                },
            );
            answer[token_field] = Value::String(token);
        }
        Ok(answer)
    }

    fn create(&mut self, call: AdminCreateUser) -> Result<Value, Refused> {
        self.pool(&call.user_pool_id)?;
        let _ = (
            call.force_alias_creation,
            call.temporary_password,
            call.validation_data,
            call.client_metadata,
        );
        if call
            .desired_delivery_mediums
            .iter()
            .any(|medium| medium != "EMAIL" && medium != "SMS")
        {
            return Err(INVALID);
        }
        let by_email = call
            .desired_delivery_mediums
            .iter()
            .any(|medium| medium == "EMAIL");
        match call.message_action.as_deref() {
            None | Some("SUPPRESS") => {}
            Some("RESEND") => {
                let at = self.find(&call.username)?;
                let user = &self.users[at];
                if user.status != FORCE_CHANGE_PASSWORD {
                    return Err(WRONG_STATE);
                }
                let email = user.attributes.get("email").cloned();
                match email.filter(|_| by_email) {
                    Some(email) => self.invitations.push(email),
                    None => return Err(INVALID),
                }
                return Ok(json!({ "User": shown(&self.users[at]) }));
            }
            Some(_) => return Err(INVALID),
        }
        let mut attributes = BTreeMap::new();
        for attribute in call.user_attributes {
            let value = attribute.value.ok_or(INVALID)?;
            if attribute.name == "sub" || attributes.insert(attribute.name, value).is_some() {
                return Err(INVALID);
            }
        }
        let email = attributes.get("email").cloned();
        let verified = attributes.get("email_verified").map(String::as_str);
        if !matches!(verified, None | Some("true" | "false")) {
            return Err(INVALID);
        }
        if (verified == Some("true") || by_email) && email.is_none() {
            return Err(INVALID);
        }
        let suppressed = call.message_action.is_some();
        if !suppressed && !by_email && !attributes.contains_key("phone_number") {
            return Err(INVALID);
        }
        self.made += 1;
        let subject = format!("{:08x}-0000-4000-8000-{:012x}", self.made, self.made);
        let username = if self.email_sign_in {
            if !call.username.contains('@') || email.as_deref() != Some(call.username.as_str()) {
                return Err(INVALID);
            }
            if self.find(&call.username).is_ok() {
                return Err(USER_EXISTS);
            }
            subject.clone()
        } else {
            if self.users.iter().any(|user| user.username == call.username) {
                return Err(USER_EXISTS);
            }
            call.username
        };
        if let Some(email) = email.filter(|_| !suppressed) {
            self.invitations.push(email);
        }
        self.users.push(FakeUser {
            username,
            subject,
            attributes,
            enabled: true,
            status: FORCE_CHANGE_PASSWORD.to_owned(),
            created: u64::try_from(now_seconds()).unwrap_or_default(),
            groups: BTreeSet::new(),
            signed_out: 0,
        });
        let made = self.users.last().map(shown).unwrap_or_default();
        Ok(json!({ "User": made }))
    }

    fn on_user(
        &mut self,
        body: &[u8],
        change: impl FnOnce(&mut Vec<FakeUser>, usize),
    ) -> Result<Value, Refused> {
        let call: OnUser = read(body)?;
        self.pool(&call.user_pool_id)?;
        let at = self.find(&call.username)?;
        change(&mut self.users, at);
        Ok(json!({}))
    }

    fn on_group(&mut self, body: &[u8], member: bool) -> Result<Value, Refused> {
        let call: OnGroup = read(body)?;
        self.pool(&call.user_pool_id)?;
        if !self.groups.contains(&call.group_name) {
            return Err(NO_RESOURCE);
        }
        let at = self.find(&call.username)?;
        let groups = &mut self.users[at].groups;
        if member {
            groups.insert(call.group_name);
        } else {
            groups.remove(&call.group_name);
        }
        Ok(json!({}))
    }

    fn run(&mut self, operation: &str, body: &[u8]) -> Result<Value, Refused> {
        match operation {
            "ListUsers" => {
                let call: ListUsers = read(body)?;
                self.pool(&call.user_pool_id)?;
                if call.attributes_to_get.is_some() {
                    return Err(INVALID);
                }
                let scope = call.filter.clone().unwrap_or_default();
                let chosen = match call.filter.as_deref() {
                    None | Some("") => None,
                    Some(text) => Some(filter(text)?),
                };
                self.page(
                    "ListUsers",
                    scope,
                    call.limit,
                    call.pagination_token,
                    "PaginationToken",
                    |user| chosen.as_ref().is_none_or(|filter| filter.admits(user)),
                )
            }
            "ListUsersInGroup" => {
                let call: ListUsersInGroup = read(body)?;
                self.pool(&call.user_pool_id)?;
                if !self.groups.contains(&call.group_name) {
                    return Err(NO_RESOURCE);
                }
                let group = call.group_name.clone();
                self.page(
                    "ListUsersInGroup",
                    call.group_name,
                    call.limit,
                    call.next_token,
                    "NextToken",
                    |user| user.groups.contains(&group),
                )
            }
            "AdminCreateUser" => self.create(read(body)?),
            "AdminAddUserToGroup" => self.on_group(body, true),
            "AdminRemoveUserFromGroup" => self.on_group(body, false),
            "AdminDisableUser" => self.on_user(body, |users, at| users[at].enabled = false),
            "AdminEnableUser" => self.on_user(body, |users, at| users[at].enabled = true),
            "AdminUserGlobalSignOut" => self.on_user(body, |users, at| users[at].signed_out += 1),
            "AdminDeleteUser" => self.on_user(body, |users, at| {
                users.remove(at);
            }),
            _ => Err(UNKNOWN_OPERATION),
        }
    }

    fn accept(&mut self, email: &str) -> Option<String> {
        let user = self.users.iter_mut().find(|user| {
            user.enabled
                && user.status == FORCE_CHANGE_PASSWORD
                && user.attributes.get("email").map(String::as_str) == Some(email)
        })?;
        user.status = "CONFIRMED".to_owned();
        Some(user.subject.clone())
    }

    fn serve(&mut self, headers: &HeaderMap, body: &[u8]) -> Result<Value, (StatusCode, String)> {
        let named = |(status, kind): Refused| (status, kind.to_owned());
        signed(&self.region, headers, body).map_err(named)?;
        let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
        if header("content-type") != Some(CONTENT_TYPE) {
            return Err(named(UNKNOWN_OPERATION));
        }
        let operation = header("x-amz-target")
            .and_then(|target| target.strip_prefix(TARGET_PREFIX))
            .ok_or_else(|| named(UNKNOWN_OPERATION))?;
        self.calls.push(operation.to_owned());
        self.call_times.push(nessa_timer::clock::os::now());
        if let Some(at) = self
            .accepting
            .iter()
            .position(|(before, _)| before == operation)
        {
            let (_, email) = self.accepting.remove(at);
            self.accept(&email);
        }
        if self.throttled {
            return Err(named(THROTTLED));
        }
        let failing = self
            .failing
            .iter()
            .position(|one| one.operation == operation);
        if let Some(at) = failing {
            if self.failing[at].passes == 0 {
                let Failing { status, kind, .. } = self.failing.remove(at);
                return Err((
                    StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                    kind,
                ));
            }
            self.failing[at].passes -= 1;
        }
        self.run(operation, body).map_err(named)
    }
}

async fn serve(State(service): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    match held(&service).serve(&headers, &body) {
        Ok(answer) => answered(answer),
        Err((status, kind)) => refused(status, &kind),
    }
}

impl FakeCognito {
    pub fn start(pool: &str, groups: &[&str]) -> std::io::Result<Self> {
        let region = pool
            .split_once('_')
            .map(|(region, _)| region.to_owned())
            .filter(|_| is_pool_id(pool))
            .ok_or_else(|| std::io::Error::other("not a user pool id"))?;
        let service = Arc::new(Mutex::new(Service {
            pool: pool.to_owned(),
            region,
            email_sign_in: true,
            users: Vec::new(),
            groups: groups.iter().map(|group| (*group).to_owned()).collect(),
            cursors: BTreeMap::new(),
            page_size: MAX_LIMIT,
            made: 0,
            throttled: false,
            failing: Vec::new(),
            calls: Vec::new(),
            call_times: Vec::new(),
            accepting: Vec::new(),
            invitations: Vec::new(),
        }));
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("nessa-fake-cognito")
            .enable_all()
            .build()?;
        let router = Router::new()
            .route("/", post(serve))
            .with_state(Arc::clone(&service));
        runtime.spawn(async move {
            if let Ok(listener) = tokio::net::TcpListener::from_std(listener) {
                let _ = axum::serve(listener, router).await;
            }
        });
        Ok(Self {
            service,
            address,
            runtime: Some(runtime),
        })
    }

    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn region(&self) -> String {
        held(&self.service).region.clone()
    }

    pub fn sign_in_with_usernames(&self) {
        held(&self.service).email_sign_in = false;
    }

    pub fn put_user(&self, subject: &str, email: Option<&str>, name: Option<&str>) {
        let mut service = held(&self.service);
        service.users.retain(|user| user.subject != subject);
        let mut attributes = BTreeMap::new();
        if let Some(email) = email {
            attributes.insert("email".to_owned(), email.to_owned());
            attributes.insert("email_verified".to_owned(), "true".to_owned());
        }
        if let Some(name) = name {
            attributes.insert("name".to_owned(), name.to_owned());
        }
        service.users.push(FakeUser {
            username: subject.to_owned(),
            subject: subject.to_owned(),
            attributes,
            enabled: true,
            status: "CONFIRMED".to_owned(),
            created: u64::try_from(now_seconds()).unwrap_or_default(),
            groups: BTreeSet::new(),
            signed_out: 0,
        });
    }

    pub fn change_user(&self, subject: &str, change: impl FnOnce(&mut FakeUser)) -> bool {
        let mut service = held(&self.service);
        match service
            .users
            .iter_mut()
            .find(|user| user.subject == subject)
        {
            Some(user) => {
                change(user);
                true
            }
            None => false,
        }
    }

    pub fn delete_user(&self, subject: &str) {
        held(&self.service)
            .users
            .retain(|user| user.subject != subject);
    }

    pub fn accept_invite(&self, email: &str) -> Option<String> {
        held(&self.service).accept(email)
    }

    pub fn accept_invite_before(&self, operation: &str, email: &str) {
        held(&self.service)
            .accepting
            .push((operation.to_owned(), email.to_owned()));
    }

    pub fn shortest_gap_between_calls(&self) -> Option<std::time::Duration> {
        held(&self.service)
            .call_times
            .windows(2)
            .map(|pair| pair[1].duration_since(pair[0]))
            .min()
    }

    pub fn user(&self, subject: &str) -> Option<FakeUser> {
        held(&self.service)
            .users
            .iter()
            .find(|user| user.subject == subject)
            .cloned()
    }

    pub fn users(&self) -> Vec<FakeUser> {
        held(&self.service).users.clone()
    }

    pub fn set_page_size(&self, size: usize) {
        held(&self.service).page_size = size;
    }

    pub fn set_throttled(&self, throttled: bool) {
        held(&self.service).throttled = throttled;
    }

    pub fn fail_next(&self, operation: &str, status: u16, kind: &str) {
        self.fail_after(0, operation, status, kind);
    }

    pub fn fail_after(&self, passes: usize, operation: &str, status: u16, kind: &str) {
        held(&self.service).failing.push(Failing {
            operation: operation.to_owned(),
            passes,
            status,
            kind: kind.to_owned(),
        });
    }

    pub fn calls(&self) -> Vec<String> {
        held(&self.service).calls.clone()
    }

    pub fn forget_calls(&self) {
        let mut service = held(&self.service);
        service.calls.clear();
        service.call_times.clear();
    }

    pub fn invitations(&self) -> Vec<String> {
        held(&self.service).invitations.clone()
    }
}

impl Drop for FakeCognito {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}
