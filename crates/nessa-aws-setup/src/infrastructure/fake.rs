mod sign_in;

pub use sign_in::{FakeCompany, FakeSignIn};

use super::gateway_release::RELEASE_HEADER;
use super::host_image::HOST_IMAGE_PARAMETER;
use crate::domain::known_region;
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    Router,
};
use nessa_aws::credentials::{expiration_text, wall_ms};
use nessa_aws::sigv4::{self, Request, Signing};
use nessa_aws::xml::escape;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};

pub const ACCESS_KEY: &str = "AKIAFAKESTACKSFAKE00";
pub const SECRET_KEY: &str = "fake-stacks-secret-never-shown";
pub const REGION: &str = "us-west-2";
pub const ACCOUNT: &str = "000000000000";
pub const PUBLIC_ADDRESS: &str = "203.0.113.10";
const PAGE: usize = 25;
const TEMPLATE_BYTES: usize = 51_200;
const IAM_KINDS: [&str; 8] = [
    "AWS::IAM::AccessKey",
    "AWS::IAM::Group",
    "AWS::IAM::InstanceProfile",
    "AWS::IAM::ManagedPolicy",
    "AWS::IAM::Policy",
    "AWS::IAM::Role",
    "AWS::IAM::User",
    "AWS::IAM::UserToGroupAddition",
];
const IAM_NAMES: [&str; 5] = [
    "GroupName",
    "InstanceProfileName",
    "ManagedPolicyName",
    "RoleName",
    "UserName",
];

type Params = BTreeMap<String, String>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Done { boots: bool },
    Undone,
}

#[derive(Clone, Debug)]
pub struct FakeEvent {
    pub logical: String,
    pub physical: String,
    pub kind: String,
    pub status: String,
    pub reason: String,
    pub token: String,
    pub at_ms: u64,
}

#[derive(Clone, Debug)]
pub struct FakeStack {
    pub events: Vec<FakeEvent>,
    pub token: String,
    pub id: String,
    pub name: String,
    pub status: String,
    pub protected: bool,
    pub ever_created: bool,
    pub change_set: Option<String>,
    pub tags: BTreeMap<String, String>,
    pub parameters: BTreeMap<String, String>,
    pub resources: BTreeMap<String, String>,
    pub deleting: u32,
}

#[derive(Clone, Debug)]
pub struct FakeSet {
    pub template: String,
    pub kept: Vec<String>,
    pub id: String,
    pub name: String,
    pub stack: String,
    pub status: String,
    pub execution: String,
    pub reason: String,
    pub tags: BTreeMap<String, String>,
    pub parameters: BTreeMap<String, String>,
    pub resources: BTreeMap<String, String>,
    pub changes: Vec<(String, String, String)>,
    pub pending: u32,
}

#[derive(Clone, Debug)]
pub struct FakeZone {
    pub id: String,
    pub name: String,
    pub private: bool,
    pub records: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Cloud {
    pub zones: Vec<FakeZone>,
    pub zones_per_answer: Option<usize>,
    pub stacks: Vec<FakeStack>,
    pub sets: Vec<FakeSet>,
    pub requests: Vec<String>,
    pub executions: Vec<String>,
    pub refused_signatures: u32,
    pub plans: u32,
    pub execute_asks: u32,
    pub lose_execute_answers: u32,
    pub refuse_executes: u32,
    pub lose_plan_answers: u32,
    pub slow_sets: u32,
    pub slow_deletes: u32,
    pub denied: Vec<String>,
    pub serving: Option<String>,
    pub host_image: Option<String>,
    pub company: Option<String>,
    pub sign_in: FakeSignIn,
    made: u64,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Needs {
    Nothing,
    Iam,
    NamedIam,
}

fn given(value: &serde_json::Value, parameters: &BTreeMap<String, String>) -> Option<String> {
    match value.get("Ref").and_then(serde_json::Value::as_str) {
        Some(name) => parameters.get(name).cloned(),
        None => value.as_str().map(str::to_owned),
    }
}

fn holds(condition: &serde_json::Value, parameters: &BTreeMap<String, String>) -> bool {
    let list = |name: &str| condition.get(name).and_then(serde_json::Value::as_array);
    if let Some(sides) = list("Fn::Equals") {
        return matches!(sides.as_slice(), [a, b] if given(a, parameters) == given(b, parameters));
    }
    if let Some(all) = list("Fn::And") {
        return all.iter().all(|each| holds(each, parameters));
    }
    if let Some(any) = list("Fn::Or") {
        return any.iter().any(|each| holds(each, parameters));
    }
    list("Fn::Not").is_some_and(|not| !not.iter().any(|each| holds(each, parameters)))
}

struct Sent {
    conditions: BTreeMap<String, serde_json::Value>,
    rules: Vec<serde_json::Value>,
    under: BTreeMap<String, String>,
    defaults: BTreeMap<String, Option<String>>,
    resources: BTreeMap<String, String>,
    kept: Vec<String>,
    needs: Needs,
}

impl Sent {
    fn made(&self, parameters: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        self.resources
            .iter()
            .filter(|(name, _)| {
                self.under.get(*name).is_none_or(|condition| {
                    self.conditions
                        .get(condition)
                        .is_some_and(|condition| holds(condition, parameters))
                })
            })
            .map(|(name, kind)| (name.clone(), kind.clone()))
            .collect()
    }

    fn broken_rule(&self, parameters: &BTreeMap<String, String>) -> Option<String> {
        self.rules
            .iter()
            .filter_map(|rule| rule.get("Assertions")?.as_array())
            .flatten()
            .find(|assertion| {
                !assertion
                    .get("Assert")
                    .is_some_and(|assert| holds(assert, parameters))
            })
            .map(|assertion| {
                assertion
                    .get("AssertDescription")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("a rule failed")
                    .to_owned()
            })
    }
}

fn sent(body: &str) -> Result<Sent, String> {
    let json: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "not well-formed JSON".to_owned())?;
    let section = |name: &str| {
        json.get(name)
            .and_then(serde_json::Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let mut defaults = BTreeMap::new();
    for (name, parameter) in section("Parameters") {
        let default = match parameter.get("Default") {
            None => None,
            Some(serde_json::Value::String(text)) => Some(text.clone()),
            Some(other) => Some(other.to_string()),
        };
        defaults.insert(name, default);
    }
    let mut resources = BTreeMap::new();
    let mut kept = Vec::new();
    let mut under = BTreeMap::new();
    let mut needs = Needs::Nothing;
    for (name, resource) in section("Resources") {
        let Some(kind) = resource.get("Type").and_then(serde_json::Value::as_str) else {
            return Err(format!("resource {name} has no Type"));
        };
        if IAM_KINDS.contains(&kind) {
            let named = IAM_NAMES
                .iter()
                .any(|key| resource.pointer(&format!("/Properties/{key}")).is_some());
            if named {
                needs = Needs::NamedIam;
            } else if needs == Needs::Nothing {
                needs = Needs::Iam;
            }
        }
        if resource
            .get("DeletionPolicy")
            .and_then(serde_json::Value::as_str)
            == Some("Retain")
        {
            kept.push(name.clone());
        }
        if let Some(condition) = resource
            .get("Condition")
            .and_then(serde_json::Value::as_str)
        {
            under.insert(name.clone(), condition.to_owned());
        }
        resources.insert(name, kind.to_owned());
    }
    if resources.is_empty() {
        return Err("At least one Resources member must be defined.".to_owned());
    }
    Ok(Sent {
        conditions: section("Conditions").into_iter().collect(),
        rules: section("Rules").into_iter().map(|(_, rule)| rule).collect(),
        under,
        defaults,
        resources,
        kept,
        needs,
    })
}

fn failure(status: StatusCode, code: &str, message: &str) -> Response {
    let body = format!(
        "<ErrorResponse xmlns=\"http://cloudformation.amazonaws.com/doc/2010-05-15/\"><Error><Type>Sender</Type><Code>{}</Code><Message>{}</Message></Error><RequestId>fake</RequestId></ErrorResponse>",
        escape(code),
        escape(message)
    );
    (status, [("content-type", "text/xml")], body).into_response()
}

fn invalid(message: &str) -> Response {
    failure(StatusCode::BAD_REQUEST, "ValidationError", message)
}

fn success(action: &str, inner: &str) -> Response {
    let body = format!(
        "<{action}Response xmlns=\"http://cloudformation.amazonaws.com/doc/2010-05-15/\"><{action}Result>{inner}</{action}Result><ResponseMetadata><RequestId>fake</RequestId></ResponseMetadata></{action}Response>"
    );
    (StatusCode::OK, [("content-type", "text/xml")], body).into_response()
}

fn params(body: &[u8]) -> Option<Params> {
    std::str::from_utf8(body)
        .ok()?
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=')?;
            Some((sigv4::percent_decode(name)?, sigv4::percent_decode(value)?))
        })
        .collect()
}

struct Asked<'a> {
    service: &'a str,
    method: &'a str,
    path: &'a str,
    query: &'a str,
}

fn signed(headers: &HeaderMap, body: &[u8], asked: &Asked<'_>) -> bool {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let Some(authorization) = header("authorization") else {
        return false;
    };
    let Some(names) = authorization
        .split("SignedHeaders=")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
    else {
        return false;
    };
    let mut listed = Vec::new();
    for name in names.split(';') {
        match header(name) {
            Some(value) => listed.push((name, value)),
            None => return false,
        }
    }
    if !["host", "x-amz-date"]
        .iter()
        .all(|name| listed.iter().any(|(listed, _)| listed == name))
    {
        return false;
    }
    let Some(amz_date) = header("x-amz-date") else {
        return false;
    };
    let region = authorization
        .split('/')
        .nth(2)
        .filter(|region| known_region(region).is_some())
        .unwrap_or(REGION);
    let expected = sigv4::authorization(
        &Signing {
            access_key: ACCESS_KEY,
            secret_key: SECRET_KEY,
            region,
            service: asked.service,
            amz_date,
        },
        &Request {
            method: asked.method,
            path: asked.path,
            query: asked.query,
            headers: &listed,
            payload: body,
        },
    );
    expected == authorization
}

fn members(params: &Params, list: &str) -> Vec<Params> {
    let prefix = format!("{list}.member.");
    let mut entries: BTreeMap<u32, Params> = BTreeMap::new();
    for (name, value) in params {
        let Some(rest) = name.strip_prefix(&prefix) else {
            continue;
        };
        let (at, field) = rest.split_once('.').unwrap_or((rest, ""));
        if let Ok(at) = at.parse() {
            entries
                .entry(at)
                .or_default()
                .insert(field.to_owned(), value.clone());
        }
    }
    entries.into_values().collect()
}

fn table(entries: &BTreeMap<String, String>, key: &str, value: &str) -> String {
    entries
        .iter()
        .map(|(name, text)| {
            format!(
                "<member><{key}>{}</{key}><{value}>{}</{value}></member>",
                escape(name),
                escape(text)
            )
        })
        .collect()
}

fn live(stack: &FakeStack) -> bool {
    stack.status != "DELETE_COMPLETE"
}

fn plain_name(name: &str) -> bool {
    name.len() <= 128
        && name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

pub const NO_ROOM: &str = "there isn't enough capacity in this zone";

fn action_word(action: &str) -> &'static str {
    match action {
        "Add" => "CREATE",
        "Remove" => "DELETE",
        _ => "UPDATE",
    }
}

impl FakeStack {
    fn happened(&mut self, logical: &str, kind: &str, status: &str, reason: &str) {
        self.events.push(FakeEvent {
            logical: logical.to_owned(),
            physical: if logical == self.name {
                self.id.clone()
            } else {
                format!("fake-{logical}")
            },
            kind: kind.to_owned(),
            status: status.to_owned(),
            reason: reason.to_owned(),
            token: self.token.clone(),
            at_ms: wall_ms(),
        });
    }

    fn own(&mut self, status: &str) {
        let name = self.name.clone();
        self.happened(&name, "AWS::CloudFormation::Stack", status, "");
    }

    fn word(&self) -> &'static str {
        if self.ever_created {
            "UPDATE"
        } else {
            "CREATE"
        }
    }

    fn started(&mut self, changes: &[(String, String, String)]) {
        let word = self.word();
        self.own(&format!("{word}_IN_PROGRESS"));
        let (first, rest) = changes.split_at(changes.len() / 3);
        for (action, logical, kind) in first {
            let word = action_word(action);
            self.happened(logical, kind, &format!("{word}_IN_PROGRESS"), "");
            self.happened(logical, kind, &format!("{word}_COMPLETE"), "");
        }
        for (action, logical, kind) in &rest[..rest.len() / 2] {
            let word = action_word(action);
            self.happened(logical, kind, &format!("{word}_IN_PROGRESS"), "");
        }
    }

    fn finished(&mut self, changes: &[(String, String, String)]) {
        for (action, logical, kind) in &changes[changes.len() / 3..] {
            let word = action_word(action);
            self.happened(logical, kind, &format!("{word}_IN_PROGRESS"), "");
            self.happened(logical, kind, &format!("{word}_COMPLETE"), "");
        }
        let word = self.word();
        self.own(&format!("{word}_COMPLETE"));
    }

    fn undone(&mut self, changes: &[(String, String, String)], kept: &[String]) {
        let begun = changes.len() / 3 + (changes.len() - changes.len() / 3) / 2;
        let broken = changes
            .iter()
            .find(|(_, _, kind)| kind == "AWS::RDS::DBInstance")
            .or(changes.last());
        if let Some((action, logical, kind)) = broken {
            let word = action_word(action);
            self.happened(logical, kind, &format!("{word}_IN_PROGRESS"), "");
            self.happened(logical, kind, &format!("{word}_FAILED"), NO_ROOM);
        }
        let word = self.word();
        let rollback = if self.ever_created {
            "UPDATE_ROLLBACK"
        } else {
            "ROLLBACK"
        };
        for (_, logical, kind) in &changes[changes.len() / 3..begun] {
            self.happened(
                logical,
                kind,
                &format!("{word}_FAILED"),
                "Resource creation cancelled",
            );
        }
        self.own(&format!("{rollback}_IN_PROGRESS"));
        for (_, logical, kind) in &changes[..begun] {
            let status = if self.ever_created {
                "UPDATE_COMPLETE"
            } else if kept.contains(logical) {
                "DELETE_SKIPPED"
            } else {
                "DELETE_COMPLETE"
            };
            self.happened(logical, kind, status, "");
        }
        self.own(&format!("{rollback}_COMPLETE"));
    }
}

impl Cloud {
    fn describe_stack_events(&self, params: &Params) -> Response {
        let name = params.get("StackName").cloned().unwrap_or_default();
        let Some(at) = self.stack_at(&name) else {
            return invalid(&format!("Stack [{name}] does not exist"));
        };
        let events = &self.stacks[at].events;
        let from = params
            .get("NextToken")
            .and_then(|token| token.parse().ok())
            .unwrap_or(0_usize);
        let shown: String = events
            .iter()
            .rev()
            .skip(from)
            .take(PAGE)
            .map(|event| {
                format!(
                    "<member><StackId>{}</StackId><LogicalResourceId>{}</LogicalResourceId><PhysicalResourceId>{}</PhysicalResourceId><ResourceType>{}</ResourceType><Timestamp>{}</Timestamp><ResourceStatus>{}</ResourceStatus><ResourceStatusReason>{}</ResourceStatusReason><ClientRequestToken>{}</ClientRequestToken></member>",
                    escape(&self.stacks[at].id),
                    escape(&event.logical),
                    escape(&event.physical),
                    escape(&event.kind),
                    expiration_text(event.at_ms).unwrap_or_default(),
                    event.status,
                    escape(&event.reason),
                    escape(&event.token),
                )
            })
            .collect();
        let next = if from + PAGE < events.len() {
            format!("<NextToken>{}</NextToken>", from + PAGE)
        } else {
            String::new()
        };
        success(
            "DescribeStackEvents",
            &format!("<StackEvents>{shown}</StackEvents>{next}"),
        )
    }

    fn stack_at(&self, name: &str) -> Option<usize> {
        self.stacks
            .iter()
            .position(|stack| stack.id == name || (stack.name == name && live(stack)))
    }

    fn set_at(&self, params: &Params) -> Option<usize> {
        let name = params.get("ChangeSetName")?;
        let stack = params
            .get("StackName")
            .and_then(|stack| self.stack_at(stack))
            .map(|at| self.stacks[at].id.clone());
        self.sets.iter().position(|set| {
            set.id == *name || (set.name == *name && Some(&set.stack) == stack.as_ref())
        })
    }

    fn id(&mut self, kind: &str, name: &str) -> String {
        self.made += 1;
        format!(
            "arn:aws:cloudformation:{REGION}:{ACCOUNT}:{kind}/{name}/00000000-0000-4000-8000-{:012x}",
            self.made
        )
    }

    fn describe_stacks(&mut self, params: &Params) -> Response {
        let shown: Vec<usize> = match params.get("StackName") {
            Some(name) => match self.stack_at(name) {
                Some(at) => vec![at],
                None => return invalid(&format!("Stack with id {name} does not exist")),
            },
            None => (0..self.stacks.len())
                .filter(|at| live(&self.stacks[*at]))
                .collect(),
        };
        let mut inner = String::from("<Stacks>");
        for at in shown {
            let stack = &mut self.stacks[at];
            inner.push_str(&format!(
                "<member><StackId>{}</StackId><StackName>{}</StackName><StackStatus>{}</StackStatus><EnableTerminationProtection>{}</EnableTerminationProtection>{}<Tags>{}</Tags><Parameters>{}</Parameters><Outputs>{}</Outputs></member>",
                escape(&stack.id),
                escape(&stack.name),
                stack.status,
                stack.protected,
                stack
                    .change_set
                    .as_ref()
                    .map(|set| format!("<ChangeSetId>{}</ChangeSetId>", escape(set)))
                    .unwrap_or_default(),
                table(&stack.tags, "Key", "Value"),
                table(&stack.parameters, "ParameterKey", "ParameterValue"),
                if stack.ever_created {
                    table(
                        &BTreeMap::from([
                            (
                                "GatewayName".to_owned(),
                                stack.parameters.get("GatewayAddress").cloned().unwrap_or_default(),
                            ),
                            ("GatewayPublicAddress".to_owned(), PUBLIC_ADDRESS.to_owned()),
                        ]),
                        "OutputKey",
                        "OutputValue",
                    )
                } else {
                    String::new()
                },
            ));
            if stack.status == "DELETE_IN_PROGRESS" {
                if stack.deleting == 0 {
                    stack.status = "DELETE_COMPLETE".to_owned();
                } else {
                    stack.deleting -= 1;
                }
            }
        }
        inner.push_str("</Stacks>");
        success("DescribeStacks", &inner)
    }

    fn resolved(
        template: &Sent,
        params: &Params,
        stack: Option<&FakeStack>,
    ) -> Result<BTreeMap<String, String>, String> {
        let mut values = BTreeMap::new();
        for entry in members(params, "Parameters") {
            let Some(key) = entry.get("ParameterKey") else {
                return Err("a parameter has no key".to_owned());
            };
            if !template.defaults.contains_key(key) {
                return Err(format!("Parameters: [{key}] do not exist in the template"));
            }
            let value = match (entry.get("ParameterValue"), entry.get("UsePreviousValue")) {
                (Some(value), None) => value.clone(),
                (None, Some(previous)) if previous == "true" => stack
                    .and_then(|stack| stack.parameters.get(key))
                    .cloned()
                    .ok_or_else(|| {
                        format!("Invalid input for parameter key {key}. Cannot specify usePreviousValue as true for a parameter key not in the previous template")
                    })?,
                _ => return Err(format!("Parameters: [{key}] has no single value")),
            };
            values.insert(key.clone(), value);
        }
        for (name, default) in &template.defaults {
            if values.contains_key(name) {
                continue;
            }
            match default {
                Some(default) => values.insert(name.clone(), default.clone()),
                None => return Err(format!("Parameters: [{name}] must have values")),
            };
        }
        Ok(values)
    }

    fn create_change_set(&mut self, params: &Params) -> Response {
        let text = |name: &str| params.get(name).map(String::as_str).unwrap_or_default();
        let (stack_name, name, kind) = (
            text("StackName"),
            text("ChangeSetName"),
            text("ChangeSetType"),
        );
        if !plain_name(name) {
            return invalid("the change set name is not a name");
        }
        let body = text("TemplateBody");
        if body.len() > TEMPLATE_BYTES {
            return invalid("Template body exceeds the 51200 byte limit");
        }
        let template = match sent(body) {
            Ok(template) => template,
            Err(reason) => return invalid(&format!("Template format error: {reason}")),
        };
        let stated: Vec<String> = members(params, "Capabilities")
            .into_iter()
            .filter_map(|entry| entry.get("").cloned())
            .collect();
        let enough = match template.needs {
            Needs::Nothing => true,
            Needs::Iam => stated
                .iter()
                .any(|name| name == "CAPABILITY_IAM" || name == "CAPABILITY_NAMED_IAM"),
            Needs::NamedIam => stated.iter().any(|name| name == "CAPABILITY_NAMED_IAM"),
        };
        if !enough {
            return failure(
                StatusCode::BAD_REQUEST,
                "InsufficientCapabilitiesException",
                "Requires capabilities : [CAPABILITY_IAM]",
            );
        }
        let at = self.stack_at(stack_name);
        let status = at.map(|at| self.stacks[at].status.clone());
        match (kind, status.as_deref()) {
            ("CREATE", None | Some("REVIEW_IN_PROGRESS")) => {}
            ("CREATE", Some(_)) => {
                return invalid(&format!(
                    "Stack [{stack_name}] already exists and cannot be created again with the changeSet [{name}]"
                ))
            }
            ("UPDATE", Some(status))
                if status.ends_with("_COMPLETE")
                    && status != "ROLLBACK_COMPLETE"
                    && status != "DELETE_COMPLETE" => {}
            ("UPDATE", Some(status)) => {
                return invalid(&format!(
                    "Stack:{stack_name} is in {status} state and can not be updated."
                ))
            }
            ("UPDATE", None) => return invalid(&format!("Stack [{stack_name}] does not exist")),
            _ => return invalid("the change set type is unknown"),
        }
        let parameters = match Self::resolved(&template, params, at.map(|at| &self.stacks[at])) {
            Ok(parameters) => parameters,
            Err(reason) => return invalid(&reason),
        };
        let tags: BTreeMap<String, String> = members(params, "Tags")
            .into_iter()
            .filter_map(|entry| Some((entry.get("Key")?.clone(), entry.get("Value")?.clone())))
            .collect();
        let at = match at {
            Some(at) => at,
            None => {
                if !plain_name(stack_name) {
                    return invalid("the stack name is not a name");
                }
                let id = self.id("stack", stack_name);
                self.stacks.push(FakeStack {
                    events: Vec::new(),
                    token: String::new(),
                    id,
                    name: stack_name.to_owned(),
                    status: "REVIEW_IN_PROGRESS".to_owned(),
                    protected: false,
                    ever_created: false,
                    change_set: None,
                    tags: BTreeMap::new(),
                    parameters: BTreeMap::new(),
                    resources: BTreeMap::new(),
                    deleting: 0,
                });
                self.stacks.len() - 1
            }
        };
        let stack = self.stacks[at].clone();
        if self
            .sets
            .iter()
            .any(|set| set.stack == stack.id && set.name == name)
        {
            return failure(
                StatusCode::BAD_REQUEST,
                "AlreadyExistsException",
                &format!("ChangeSet {name} cannot be created due to a mismatch with existing attribute Template"),
            );
        }
        if let Some(reason) = template.broken_rule(&parameters) {
            return invalid(&reason);
        }
        let made = template.made(&parameters);
        let mut changes = Vec::new();
        for (logical, kind) in &made {
            if !stack.resources.contains_key(logical) {
                changes.push(("Add".to_owned(), logical.clone(), kind.clone()));
            }
        }
        for (logical, kind) in &stack.resources {
            if !made.contains_key(logical) {
                changes.push(("Remove".to_owned(), logical.clone(), kind.clone()));
            }
        }
        if stack.ever_created && parameters != stack.parameters {
            if let Some((logical, kind)) = made
                .iter()
                .find(|(_, kind)| kind.as_str() == "AWS::EC2::Instance")
            {
                changes.push(("Modify".to_owned(), logical.clone(), kind.clone()));
            }
        }
        let unchanged = changes.is_empty();
        let id = self.id("changeSet", name);
        self.plans += 1;
        self.sets.push(FakeSet {
            template: body.to_owned(),
            kept: template.kept.clone(),
            id: id.clone(),
            name: name.to_owned(),
            stack: stack.id.clone(),
            status: if unchanged { "FAILED" } else { "CREATE_COMPLETE" }.to_owned(),
            execution: if unchanged { "UNAVAILABLE" } else { "AVAILABLE" }.to_owned(),
            reason: if unchanged {
                "The submitted information didn't contain changes. Submit different information to create a change set."
            } else {
                ""
            }
            .to_owned(),
            tags,
            parameters,
            resources: made,
            changes,
            pending: self.slow_sets,
        });
        if self.lose_plan_answers > 0 {
            self.lose_plan_answers -= 1;
            return failure(
                StatusCode::INTERNAL_SERVER_ERROR,
                "InternalFailure",
                "the answer was lost",
            );
        }
        success(
            "CreateChangeSet",
            &format!(
                "<Id>{}</Id><StackId>{}</StackId>",
                escape(&id),
                escape(&stack.id)
            ),
        )
    }

    fn missing_set(params: &Params) -> Response {
        failure(
            StatusCode::NOT_FOUND,
            "ChangeSetNotFound",
            &format!(
                "ChangeSet [{}] does not exist",
                params.get("ChangeSetName").cloned().unwrap_or_default()
            ),
        )
    }

    fn describe_change_set(&mut self, params: &Params) -> Response {
        let Some(at) = self.set_at(params) else {
            return Self::missing_set(params);
        };
        let set = &mut self.sets[at];
        if set.pending > 0 {
            set.pending -= 1;
            return success(
                "DescribeChangeSet",
                &format!(
                    "<ChangeSetId>{}</ChangeSetId><Status>CREATE_IN_PROGRESS</Status><ExecutionStatus>UNAVAILABLE</ExecutionStatus>",
                    escape(&set.id)
                ),
            );
        }
        let from = match params.get("NextToken") {
            None => 0,
            Some(token) => match token.parse::<usize>() {
                Ok(from) if from < set.changes.len() => from,
                _ => return invalid("the next token is not one this change set gave"),
            },
        };
        let until = (from + PAGE).min(set.changes.len());
        let changes: String = set.changes[from..until]
            .iter()
            .map(|(action, logical, kind)| {
                format!(
                    "<member><Type>Resource</Type><ResourceChange><Action>{action}</Action><LogicalResourceId>{}</LogicalResourceId><ResourceType>{}</ResourceType>{}</ResourceChange></member>",
                    escape(logical),
                    escape(kind),
                    if action == "Modify" { "<Replacement>False</Replacement>" } else { "" },
                )
            })
            .collect();
        let next = if until < set.changes.len() {
            format!("<NextToken>{until}</NextToken>")
        } else {
            String::new()
        };
        success(
            "DescribeChangeSet",
            &format!(
                "<ChangeSetId>{}</ChangeSetId><StackId>{}</StackId><Status>{}</Status><ExecutionStatus>{}</ExecutionStatus><StatusReason>{}</StatusReason><Changes>{changes}</Changes>{next}",
                escape(&set.id),
                escape(&set.stack),
                set.status,
                set.execution,
                escape(&set.reason),
            ),
        )
    }

    fn delete_change_set(&mut self, params: &Params) -> Response {
        let Some(at) = self.set_at(params) else {
            return Self::missing_set(params);
        };
        if self.sets[at].execution.starts_with("EXECUTE_") || self.sets[at].pending > 0 {
            return failure(
                StatusCode::BAD_REQUEST,
                "InvalidChangeSetStatus",
                "the change set cannot be deleted in its current status",
            );
        }
        self.sets.remove(at);
        success("DeleteChangeSet", "")
    }

    fn execute_change_set(&mut self, params: &Params) -> Response {
        self.execute_asks += 1;
        if self.refuse_executes > 0 {
            self.refuse_executes -= 1;
            return failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "ServiceUnavailable",
                "try again",
            );
        }
        let Some(at) = self.set_at(params) else {
            return Self::missing_set(params);
        };
        let set = self.sets[at].clone();
        if set.status != "CREATE_COMPLETE" || set.execution != "AVAILABLE" {
            return failure(
                StatusCode::BAD_REQUEST,
                "InvalidChangeSetStatus",
                &format!(
                    "ChangeSet [{}] cannot be executed in its current execution status of [{}]",
                    set.id, set.execution
                ),
            );
        }
        let Some(stack) = self.stacks.iter_mut().find(|stack| stack.id == set.stack) else {
            return Self::missing_set(params);
        };
        stack.status = if stack.ever_created {
            "UPDATE_IN_PROGRESS"
        } else {
            "CREATE_IN_PROGRESS"
        }
        .to_owned();
        stack.change_set = Some(set.id.clone());
        stack.tags = set.tags.clone();
        stack.token = params
            .get("ClientRequestToken")
            .cloned()
            .unwrap_or_default();
        stack.started(&set.changes);
        self.sets
            .retain(|other| other.stack != set.stack || other.id == set.id);
        if let Some(held) = self.sets.iter_mut().find(|held| held.id == set.id) {
            held.execution = "EXECUTE_IN_PROGRESS".to_owned();
        }
        self.executions.push(set.id);
        if self.lose_execute_answers > 0 {
            self.lose_execute_answers -= 1;
            return failure(
                StatusCode::INTERNAL_SERVER_ERROR,
                "InternalFailure",
                "the answer was lost",
            );
        }
        success("ExecuteChangeSet", "")
    }

    fn protect(&mut self, params: &Params) -> Response {
        let name = params.get("StackName").cloned().unwrap_or_default();
        let Some(at) = self.stack_at(&name).filter(|at| live(&self.stacks[*at])) else {
            return invalid(&format!("Stack [{name}] does not exist"));
        };
        let stack = &mut self.stacks[at];
        stack.protected = params
            .get("EnableTerminationProtection")
            .is_some_and(|enable| enable == "true");
        let id = escape(&stack.id);
        success(
            "UpdateTerminationProtection",
            &format!("<StackId>{id}</StackId>"),
        )
    }

    fn delete_stack(&mut self, params: &Params) -> Response {
        let name = params.get("StackName").cloned().unwrap_or_default();
        let Some(at) = self.stack_at(&name).filter(|at| live(&self.stacks[*at])) else {
            return success("DeleteStack", "");
        };
        if self.stacks[at].protected {
            return invalid(&format!(
                "Stack [{name}] cannot be deleted while TerminationProtection is enabled"
            ));
        }
        let id = self.stacks[at].id.clone();
        self.sets.retain(|set| set.stack != id);
        let slow = self.slow_deletes;
        let stack = &mut self.stacks[at];
        stack.status = "DELETE_IN_PROGRESS".to_owned();
        stack.deleting = slow;
        success("DeleteStack", "")
    }

    fn settle(&mut self, outcome: Outcome) -> bool {
        let Some(at) = self.stacks.iter().position(|stack| {
            matches!(
                stack.status.as_str(),
                "CREATE_IN_PROGRESS" | "UPDATE_IN_PROGRESS"
            )
        }) else {
            return false;
        };
        let by = self.stacks[at]
            .change_set
            .clone()
            .and_then(|id| self.sets.iter().position(|set| set.id == id));
        let stack = &mut self.stacks[at];
        let set = by.map(|by| self.sets[by].clone());
        let (changes, kept) = set.map(|set| (set.changes, set.kept)).unwrap_or_default();
        match outcome {
            Outcome::Done { boots } => {
                stack.finished(&changes);
                stack.status = if stack.ever_created {
                    "UPDATE_COMPLETE"
                } else {
                    "CREATE_COMPLETE"
                }
                .to_owned();
                stack.ever_created = true;
                if let Some(by) = by {
                    let set = &mut self.sets[by];
                    set.execution = "EXECUTE_COMPLETE".to_owned();
                    stack.parameters = set.parameters.clone();
                    stack.resources = set.resources.clone();
                    if boots {
                        self.serving = stack.parameters.get("NessaVersion").cloned();
                    }
                }
            }
            Outcome::Undone => {
                stack.undone(&changes, &kept);
                stack.status = if stack.ever_created {
                    "UPDATE_ROLLBACK_COMPLETE"
                } else {
                    "ROLLBACK_COMPLETE"
                }
                .to_owned();
                if let Some(by) = by {
                    self.sets[by].execution = "EXECUTE_FAILED".to_owned();
                }
            }
        }
        true
    }
}

fn json(status: StatusCode, body: serde_json::Value) -> Response {
    (
        status,
        [("content-type", "application/x-amz-json-1.1")],
        body.to_string(),
    )
        .into_response()
}

fn parameter(cloud: &Cloud, target: &str, body: &[u8]) -> Response {
    let refused = |kind: &str| {
        json(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "__type": kind, "message": kind }),
        )
    };
    if cloud.denied.iter().any(|denied| denied == target) {
        return refused("AccessDeniedException");
    }
    if target != "AmazonSSM.GetParameter" {
        return refused("UnknownOperationException");
    }
    let name = serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .and_then(|asked| asked.get("Name")?.as_str().map(str::to_owned));
    match (name.as_deref(), &cloud.host_image) {
        (Some(HOST_IMAGE_PARAMETER), Some(image)) => json(
            StatusCode::OK,
            serde_json::json!({ "Parameter": {
                "Name": HOST_IMAGE_PARAMETER,
                "Type": "String",
                "Value": image,
                "DataType": "aws:ec2:image",
            }}),
        ),
        (Some(_), _) => refused("ParameterNotFound"),
        (None, _) => refused("ValidationException"),
    }
}

async fn health(State(shared): State<Arc<Mutex<Cloud>>>) -> Response {
    let serving = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .serving
        .clone();
    match serving {
        Some(version) => (StatusCode::OK, [(RELEASE_HEADER, version)]).into_response(),
        None => StatusCode::BAD_GATEWAY.into_response(),
    }
}

fn backwards(name: &str) -> String {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    let mut labels: Vec<&str> = name.split('.').collect();
    labels.reverse();
    labels.join(".")
}

fn dotted(name: &str) -> String {
    format!("{}.", name.trim_end_matches('.'))
}

fn zone_failure(status: StatusCode, code: &str, message: &str) -> Response {
    let body = format!(
        "<ErrorResponse xmlns=\"https://route53.amazonaws.com/doc/2013-04-01/\"><Error><Type>Sender</Type><Code>{}</Code><Message>{}</Message></Error><RequestId>fake</RequestId></ErrorResponse>",
        escape(code),
        escape(message)
    );
    (status, [("content-type", "text/xml")], body).into_response()
}

fn zone_answer(body: String) -> Response {
    (StatusCode::OK, [("content-type", "text/xml")], body).into_response()
}

fn count(asked: &Params, cap: Option<usize>) -> usize {
    asked
        .get("maxitems")
        .and_then(|text| text.parse::<usize>().ok())
        .unwrap_or(100)
        .min(cap.unwrap_or(100))
        .max(1)
}

impl Cloud {
    fn zones_by_name(&self, asked: &Params) -> Response {
        let from = backwards(asked.get("dnsname").map_or("", String::as_str));
        let mut zones: Vec<&FakeZone> = self
            .zones
            .iter()
            .filter(|zone| backwards(&zone.name) >= from)
            .collect();
        zones.sort_by_key(|zone| (backwards(&zone.name), zone.id.clone()));
        let count = count(asked, self.zones_per_answer);
        let next = zones.get(count).map(|zone| {
            format!(
                "<NextDNSName>{}</NextDNSName><NextHostedZoneId>{}</NextHostedZoneId>",
                escape(&dotted(&zone.name)),
                escape(&zone.id)
            )
        });
        let listed: String = zones
            .iter()
            .take(count)
            .map(|zone| {
                format!(
                    "<HostedZone><Id>/hostedzone/{}</Id><Name>{}</Name><CallerReference>fake</CallerReference><Config><PrivateZone>{}</PrivateZone></Config><ResourceRecordSetCount>{}</ResourceRecordSetCount></HostedZone>",
                    escape(&zone.id),
                    escape(&dotted(&zone.name)),
                    zone.private,
                    zone.records.len() + 2
                )
            })
            .collect();
        zone_answer(format!(
            "<?xml version=\"1.0\"?><ListHostedZonesByNameResponse xmlns=\"https://route53.amazonaws.com/doc/2013-04-01/\"><HostedZones>{listed}</HostedZones><IsTruncated>{}</IsTruncated>{}<MaxItems>{count}</MaxItems></ListHostedZonesByNameResponse>",
            next.is_some(),
            next.unwrap_or_default()
        ))
    }

    fn records(&self, zone: &str, asked: &Params) -> Response {
        let Some(zone) = self.zones.iter().find(|held| held.id == zone) else {
            return zone_failure(
                StatusCode::NOT_FOUND,
                "NoSuchHostedZone",
                &format!("No hosted zone found with ID: {zone}"),
            );
        };
        let from = (
            backwards(asked.get("name").map_or("", String::as_str)),
            asked.get("type").cloned().unwrap_or_default(),
        );
        let mut records: Vec<(String, &str, &str)> = zone
            .records
            .iter()
            .map(|(name, kind)| (backwards(name), name.as_str(), kind.as_str()))
            .filter(|(key, _, kind)| (key.clone(), (*kind).to_owned()) >= from)
            .collect();
        records.sort_by_key(|(key, _, kind)| (key.clone(), (*kind).to_owned()));
        let count = count(asked, None);
        let listed: String = records
            .iter()
            .take(count)
            .map(|(_, name, kind)| {
                format!(
                    "<ResourceRecordSet><Name>{}</Name><Type>{}</Type><TTL>300</TTL><ResourceRecords><ResourceRecord><Value>192.0.2.1</Value></ResourceRecord></ResourceRecords></ResourceRecordSet>",
                    escape(&dotted(name)),
                    escape(kind)
                )
            })
            .collect();
        zone_answer(format!(
            "<?xml version=\"1.0\"?><ListResourceRecordSetsResponse xmlns=\"https://route53.amazonaws.com/doc/2013-04-01/\"><ResourceRecordSets>{listed}</ResourceRecordSets><IsTruncated>{}</IsTruncated><MaxItems>{count}</MaxItems></ListResourceRecordSetsResponse>",
            records.len() > count
        ))
    }

    fn route53(&mut self, path: &str, query: &str) -> Response {
        let Some(asked) = params(query.as_bytes()) else {
            return zone_failure(StatusCode::BAD_REQUEST, "InvalidInput", "unreadable query");
        };
        let call = match path.strip_prefix("/2013-04-01/") {
            Some("hostedzonesbyname") => Some(("ListHostedZonesByName", None)),
            Some(rest) => rest
                .strip_prefix("hostedzone/")
                .and_then(|rest| rest.strip_suffix("/rrset"))
                .map(|zone| ("ListResourceRecordSets", Some(zone))),
            None => None,
        };
        let Some((call, zone)) = call else {
            return zone_failure(
                StatusCode::NOT_FOUND,
                "InvalidAction",
                "the fake has no such call",
            );
        };
        self.requests.push(call.to_owned());
        if self.denied.iter().any(|denied| denied == call) {
            return zone_failure(
                StatusCode::FORBIDDEN,
                "AccessDenied",
                &format!("this profile may not call route53:{call}"),
            );
        }
        match zone {
            None => self.zones_by_name(&asked),
            Some(zone) => self.records(zone, &asked),
        }
    }
}

async fn handle(
    State(shared): State<Arc<Mutex<Cloud>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut cloud = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let target = headers
        .get("x-amz-target")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let reads = method == Method::GET;
    let service = if reads {
        "route53"
    } else if target.is_some() {
        "ssm"
    } else {
        "cloudformation"
    };
    let asked = Asked {
        service,
        method: method.as_str(),
        path: uri.path(),
        query: uri.query().unwrap_or(""),
    };
    let posted_at_root = method == Method::POST && asked.path == "/" && asked.query.is_empty();
    if !(reads || posted_at_root) || !signed(&headers, &body, &asked) {
        cloud.refused_signatures += 1;
        return failure(
            StatusCode::FORBIDDEN,
            "SignatureDoesNotMatch",
            "the request signature does not match",
        );
    }
    if reads {
        return cloud.route53(asked.path, asked.query);
    }
    if let Some(target) = target {
        cloud.requests.push(target.clone());
        return parameter(&cloud, &target, &body);
    }
    let Some(params) = params(&body) else {
        return failure(
            StatusCode::BAD_REQUEST,
            "MalformedQueryString",
            "unreadable form",
        );
    };
    let action = params.get("Action").cloned().unwrap_or_default();
    cloud.requests.push(action.clone());
    if cloud.denied.contains(&action) {
        return failure(
            StatusCode::FORBIDDEN,
            "AccessDenied",
            &format!("this profile may not call cloudformation:{action}"),
        );
    }
    match action.as_str() {
        "DescribeStacks" => cloud.describe_stacks(&params),
        "DescribeStackEvents" => cloud.describe_stack_events(&params),
        "CreateChangeSet" => cloud.create_change_set(&params),
        "DescribeChangeSet" => cloud.describe_change_set(&params),
        "DeleteChangeSet" => cloud.delete_change_set(&params),
        "ExecuteChangeSet" => cloud.execute_change_set(&params),
        "UpdateTerminationProtection" => cloud.protect(&params),
        "DeleteStack" => cloud.delete_stack(&params),
        _ => failure(
            StatusCode::BAD_REQUEST,
            "InvalidAction",
            "the fake has no such action",
        ),
    }
}

async fn company(State(shared): State<Arc<Mutex<Cloud>>>) -> Response {
    let cloud = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match &cloud.company {
        Some(issuer) => serde_json::json!({
            "issuer": issuer,
            "jwks_uri": format!("{issuer}keys"),
            "authorization_endpoint": format!("{issuer}authorize"),
            "token_endpoint": format!("{issuer}token"),
        })
        .to_string()
        .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn settle(State(shared): State<Arc<Mutex<Cloud>>>, body: String) -> Response {
    let outcome = match body.trim() {
        "done" => Outcome::Done { boots: true },
        "dead" => Outcome::Done { boots: false },
        "undone" => Outcome::Undone,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let settled = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .settle(outcome);
    settled.to_string().into_response()
}

async fn reset(State(shared): State<Arc<Mutex<Cloud>>>) -> Response {
    let mut cloud = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *cloud = Cloud {
        host_image: cloud.host_image.take(),
        company: cloud.company.take(),
        zones: std::mem::take(&mut cloud.zones)
            .into_iter()
            .map(|zone| FakeZone {
                records: Vec::new(),
                ..zone
            })
            .collect(),
        ..Cloud::default()
    };
    StatusCode::NO_CONTENT.into_response()
}

async fn point(State(shared): State<Arc<Mutex<Cloud>>>, body: String) -> Response {
    let mut cloud = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let name = body.trim().to_owned();
    match cloud.zones.first_mut() {
        Some(zone) if !name.is_empty() => {
            zone.records.push((name, "A".to_owned()));
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

async fn state(State(shared): State<Arc<Mutex<Cloud>>>) -> Response {
    let cloud = shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let stacks: Vec<serde_json::Value> = cloud
        .stacks
        .iter()
        .map(|stack| {
            serde_json::json!({
                "name": stack.name,
                "status": stack.status,
                "protected": stack.protected,
                "tags": stack.tags,
                "parameters": stack.parameters,
            })
        })
        .collect();
    serde_json::json!({
        "stacks": stacks,
        "sets": cloud.sets.len(),
        "planned": cloud.sets.last().map(|set| &set.parameters),
        "plans": cloud.plans,
        "executions": cloud.executions.len(),
        "serving": cloud.serving,
    })
    .to_string()
    .into_response()
}

#[derive(Clone)]
pub struct FakeCloudFormation {
    shared: Arc<Mutex<Cloud>>,
    address: SocketAddr,
}

impl FakeCloudFormation {
    pub async fn serve() -> std::io::Result<Self> {
        let shared = Arc::new(Mutex::new(Cloud::default()));
        let routes = Router::new()
            .route("/health", axum::routing::get(health))
            .route(
                nessa_auth::adapters::oidc::DISCOVERY,
                axum::routing::get(company),
            )
            .route("/__fake/settle", axum::routing::post(settle))
            .route("/__fake/state", axum::routing::get(state))
            .route("/__fake/reset", axum::routing::post(reset))
            .route("/__fake/point", axum::routing::post(point))
            .merge(sign_in::routes(Arc::clone(&shared)))
            .fallback(handle)
            .with_state(shared.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        tokio::spawn(async move {
            let _ = axum::serve(listener, routes).await;
        });
        Ok(Self { shared, address })
    }

    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn lock(&self) -> MutexGuard<'_, Cloud> {
        self.shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn stack(&self, name: &str) -> Option<FakeStack> {
        let cloud = self.lock();
        cloud
            .stacks
            .iter()
            .find(|stack| stack.name == name && live(stack))
            .cloned()
    }

    pub fn put_stack(
        &self,
        name: &str,
        status: &str,
        tags: &[(&str, &str)],
        template: Option<(&str, &[(&str, &str)])>,
    ) -> String {
        let template = template.and_then(|(body, given)| Some((sent(body).ok()?, given)));
        let mut cloud = self.lock();
        let id = cloud.id("stack", name);
        let mut parameters = BTreeMap::new();
        let mut resources = BTreeMap::new();
        if let Some((template, given)) = &template {
            for (key, default) in &template.defaults {
                if let Some(default) = default {
                    parameters.insert(key.clone(), default.clone());
                }
            }
            for (key, value) in given.iter() {
                parameters.insert((*key).to_owned(), (*value).to_owned());
            }
            resources = template.made(&parameters);
            cloud.serving = parameters.get("NessaVersion").cloned();
        }
        cloud.stacks.push(FakeStack {
            events: Vec::new(),
            token: String::new(),
            id: id.clone(),
            name: name.to_owned(),
            status: status.to_owned(),
            protected: false,
            ever_created: template.is_some(),
            change_set: None,
            tags: tags
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            parameters,
            resources,
            deleting: 0,
        });
        id
    }

    pub fn protect(&self, name: &str, protected: bool) {
        let mut cloud = self.lock();
        if let Some(stack) = cloud
            .stacks
            .iter_mut()
            .find(|stack| stack.name == name && live(stack))
        {
            stack.protected = protected;
        }
    }

    pub fn settle(&self, outcome: Outcome) -> bool {
        self.lock().settle(outcome)
    }

    pub fn someone_else_updates(&self, name: &str) -> bool {
        let mut cloud = self.lock();
        let Some(at) = cloud.stacks.iter().position(|stack| {
            stack.name == name
                && stack.ever_created
                && stack.status.ends_with("_COMPLETE")
                && live(stack)
        }) else {
            return false;
        };
        cloud.stacks[at].status = "UPDATE_IN_PROGRESS".to_owned();
        cloud.stacks[at].change_set = None;
        let id = cloud.stacks[at].id.clone();
        for set in cloud.sets.iter_mut().filter(|set| set.stack == id) {
            if set.execution == "AVAILABLE" {
                set.execution = "OBSOLETE".to_owned();
            }
        }
        true
    }
}
