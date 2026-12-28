use crate::application::{
    Change, ChangeAction, CompanySignIns, Form, HostImages, Release, Sizes, StackError, StackFile,
    Stacks, Zones,
};
use crate::domain::{
    progress, ChangeSetId, ExecuteAnswer, Happened, Offer, Progress, Run, Seen, Settled,
};
use async_trait::async_trait;
use nessa_aws::credentials::expiration_ms;
use nessa_aws::query::{CallError, QueryApi};
use nessa_aws::xml::Element;
use nessa_aws::AwsCredentials;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

pub const STACK_NAME: &str = "Nessa";
pub const DEPLOYMENT_TAG: &str = "nessa_deployment";
pub const CELL_TAG: &str = "nessa_cell";
pub const API_VERSION: &str = "2010-05-15";
pub const MAX_TEMPLATE_BYTES: usize = 51_200;
const SHIPPED_TEMPLATE: &str =
    include_str!("../../../../deploy/aws/cdk/template/nessa.template.json");
pub const GATEWAY_SETUP: &str =
    include_str!("../../../../deploy/aws/cdk/lib/boot/gateway-setup.sh");
pub(super) const ZONE_PARAMETER: &str = "HostedZoneId";
pub(super) const ISSUER_PARAMETER: &str = "IdentityIssuer";
const SERVICE: &str = "cloudformation";
const MAX_PAGES: usize = 20;
const WAITS: u32 = 150;
const FOREIGN: &str = "a stack named Nessa that this app did not make is in the account";
const DENIED: [&str; 9] = [
    "AccessDenied",
    "AccessDeniedException",
    "UnauthorizedOperation",
    "InvalidClientTokenId",
    "SignatureDoesNotMatch",
    "ExpiredToken",
    "ExpiredTokenException",
    "UnrecognizedClientException",
    "OptInRequired",
];
const NAMED: [&str; 6] = [
    "RoleName",
    "InstanceProfileName",
    "ManagedPolicyName",
    "UserName",
    "GroupName",
    "PolicyName",
];

type Pairs = Vec<(String, String)>;

fn pair(name: impl Into<String>, value: impl Into<String>) -> (String, String) {
    (name.into(), value.into())
}

pub(super) fn refused(error: CallError) -> StackError {
    match error {
        CallError::Api { code, message, .. } if DENIED.contains(&code.as_str()) => {
            StackError::Denied(if message.is_empty() { code } else { message })
        }
        CallError::Api { code, message, .. } => {
            StackError::Unavailable(format!("{code}: {message}"))
        }
        CallError::SignedOut(reason) => StackError::SignedOut(reason),
        CallError::NotSent(reason) | CallError::Lost(reason) => StackError::Unavailable(reason),
    }
}

fn unreadable(action: &str) -> StackError {
    StackError::Unavailable(format!("the {action} answer is unreadable"))
}

fn is(error: &CallError, codes: &[&str]) -> bool {
    matches!(error, CallError::Api { code, .. } if codes.contains(&code.as_str()))
}

fn absent(error: &CallError, name: &str) -> bool {
    matches!(
        error,
        CallError::Api { code, message, .. }
            if code == "ValidationError"
                && *message == format!("Stack with id {name} does not exist")
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Capability {
    None,
    Iam,
    NamedIam,
}

impl Capability {
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Iam => Some("CAPABILITY_IAM"),
            Self::NamedIam => Some("CAPABILITY_NAMED_IAM"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Template {
    body: String,
    defaults: BTreeMap<String, Option<String>>,
    resources: BTreeMap<String, String>,
    capability: Capability,
}

impl Template {
    pub fn shipped() -> Result<Self, String> {
        Self::read(SHIPPED_TEMPLATE)
    }

    pub fn read(body: &str) -> Result<Self, String> {
        if body.len() > MAX_TEMPLATE_BYTES {
            return Err(format!(
                "the template is {} bytes and CloudFormation takes {MAX_TEMPLATE_BYTES}",
                body.len()
            ));
        }
        let json: serde_json::Value =
            serde_json::from_str(body).map_err(|_| "the template is not JSON".to_owned())?;
        let listed = |section: &str| {
            json.get(section)
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        let defaults = listed("Parameters")
            .into_iter()
            .map(|(name, parameter)| {
                let default = parameter.get("Default").map(|value| match value {
                    serde_json::Value::String(text) => text.clone(),
                    other => other.to_string(),
                });
                (name, default)
            })
            .collect();
        let mut resources = BTreeMap::new();
        let mut capability = Capability::None;
        for (name, resource) in listed("Resources") {
            let kind = resource
                .get("Type")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("the template's {name} has no type"))?;
            if kind.starts_with("AWS::IAM::") {
                let named = resource
                    .get("Properties")
                    .and_then(serde_json::Value::as_object)
                    .is_some_and(|properties| {
                        NAMED.iter().any(|key| properties.contains_key(*key))
                    });
                if named {
                    capability = Capability::NamedIam;
                } else if capability == Capability::None {
                    capability = Capability::Iam;
                }
            }
            resources.insert(name, kind.to_owned());
        }
        if resources.is_empty() {
            return Err("the template makes nothing".to_owned());
        }
        Ok(Self {
            body: body.to_owned(),
            defaults,
            resources,
            capability,
        })
    }

    pub fn sized(&self, sizes: &Sizes) -> Result<Self, String> {
        let mut json: serde_json::Value =
            serde_json::from_str(&self.body).map_err(|_| "the template is not JSON".to_owned())?;
        let two_zones = sizes.two_zones.to_string();
        for (name, value) in [
            ("GatewayInstanceType", &sizes.gateway),
            ("DatabaseInstanceClass", &sizes.database),
            ("DatabaseMultiAz", &two_zones),
        ] {
            let default = json
                .get_mut("Parameters")
                .and_then(|parameters| parameters.get_mut(name))
                .and_then(|parameter| parameter.get_mut("Default"))
                .ok_or_else(|| format!("the template names no {name}"))?;
            *default = serde_json::Value::String(value.clone());
        }
        Self::read(&json.to_string())
    }

    pub fn body(&self) -> &str {
        &self.body
    }

    pub fn defaults(&self) -> &BTreeMap<String, Option<String>> {
        &self.defaults
    }

    pub fn resources(&self) -> &BTreeMap<String, String> {
        &self.resources
    }

    pub fn capability(&self) -> Capability {
        self.capability
    }

    fn default_of(&self, name: &str) -> Result<&str, StackError> {
        self.defaults
            .get(name)
            .and_then(Option::as_deref)
            .ok_or_else(|| StackError::Unavailable(format!("the template names no {name}")))
    }
}

impl StackFile for Template {
    fn text(&self, sizes: Option<&Sizes>) -> Result<String, StackError> {
        match sizes {
            None => Ok(self.body.clone()),
            Some(sizes) => self
                .sized(sizes)
                .map(|sized| sized.body)
                .map_err(StackError::Unavailable),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Standing {
    InReview,
    Changing,
    FirstCreationFailed,
    Created,
    Stuck,
}

#[derive(Clone, Debug)]
pub(super) struct Found {
    id: String,
    status: String,
    protected: bool,
    change_set: Option<ChangeSetId>,
    tags: BTreeMap<String, String>,
    pub(super) parameters: BTreeMap<String, String>,
    pub(super) outputs: BTreeMap<String, String>,
}

impl Found {
    fn standing(&self) -> Standing {
        match self.status.as_str() {
            "REVIEW_IN_PROGRESS" => Standing::InReview,
            "ROLLBACK_COMPLETE" => Standing::FirstCreationFailed,
            "CREATE_COMPLETE"
            | "UPDATE_COMPLETE"
            | "UPDATE_ROLLBACK_COMPLETE"
            | "IMPORT_COMPLETE"
            | "IMPORT_ROLLBACK_COMPLETE" => Standing::Created,
            status if status.ends_with("_IN_PROGRESS") => Standing::Changing,
            _ => Standing::Stuck,
        }
    }

    fn held(&self) -> bool {
        matches!(
            self.status.as_str(),
            "CREATE_COMPLETE" | "UPDATE_COMPLETE" | "IMPORT_COMPLETE"
        )
    }

    fn offer(&self) -> Option<Offer> {
        let begins = |with: &str| self.status.starts_with(with);
        if begins("CREATE_") || begins("ROLLBACK_") {
            Some(Offer::Create)
        } else if begins("UPDATE_") || begins("IMPORT_") {
            Some(Offer::Update)
        } else {
            None
        }
    }

    fn stuck(&self) -> StackError {
        StackError::Stuck(format!(
            "the stack is in {} and needs a hand in the AWS console",
            self.status
        ))
    }
}

enum Read {
    Missing,
    Foreign,
    Ours(Found),
}

fn table(stack: &Element, set: &str, key: &str, value: &str) -> BTreeMap<String, String> {
    stack
        .members(set)
        .map(|entry| {
            (
                entry.text_of(key).to_owned(),
                entry.text_of(value).to_owned(),
            )
        })
        .collect()
}

fn found(stack: &Element) -> Option<Found> {
    let id = stack.text_of("StackId");
    let status = stack.text_of("StackStatus");
    if id.is_empty() || status.is_empty() {
        return None;
    }
    let change_set = stack.text_of("ChangeSetId");
    Some(Found {
        id: id.to_owned(),
        status: status.to_owned(),
        protected: stack.text_of("EnableTerminationProtection") == "true",
        change_set: (!change_set.is_empty()).then(|| ChangeSetId::new(change_set)),
        tags: table(stack, "Tags", "Key", "Value"),
        parameters: table(stack, "Parameters", "ParameterKey", "ParameterValue"),
        outputs: table(stack, "Outputs", "OutputKey", "OutputValue"),
    })
}

fn change(entry: &Element) -> Option<Change> {
    let resource = entry.child("ResourceChange")?;
    let action = match resource.text_of("Action") {
        "Add" | "Import" => ChangeAction::Add,
        "Modify" | "Dynamic" => ChangeAction::Modify,
        "Remove" => ChangeAction::Remove,
        _ => return None,
    };
    let logical_id = resource.text_of("LogicalResourceId");
    if logical_id.is_empty() {
        return None;
    }
    Some(Change {
        action,
        logical_id: logical_id.to_owned(),
        kind: resource.text_of("ResourceType").to_owned(),
        replaces: matches!(resource.text_of("Replacement"), "True" | "Conditional"),
    })
}

fn token() -> Result<String, StackError> {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes)
        .map_err(|_| StackError::Unavailable("no random bytes".to_owned()))?;
    Ok(nessa_aws::hex(&bytes))
}

fn execute_token(set: &ChangeSetId) -> Option<String> {
    let last = set.as_str().rsplit('/').next()?;
    let plain = !last.is_empty()
        && last.len() <= 100
        && last
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    plain.then(|| format!("nessa-{last}"))
}

enum Page {
    Waiting,
    Failed(String),
    Ready {
        changes: Vec<Change>,
        next: Option<String>,
        execution: String,
    },
}

pub struct CloudFormationStacks {
    api: QueryApi,
    template: Template,
    images: Arc<dyn HostImages>,
    zones: Arc<dyn Zones>,
    sign_ins: Arc<dyn CompanySignIns>,
    poll: Duration,
}

impl CloudFormationStacks {
    pub fn endpoint(region: &str) -> String {
        format!("https://{SERVICE}.{region}.amazonaws.com")
    }

    pub fn api(
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<QueryApi, StackError> {
        QueryApi::new(
            SERVICE,
            API_VERSION,
            endpoint,
            region,
            credentials,
            call_timeout,
        )
        .map_err(refused)
    }

    pub fn new(
        api: QueryApi,
        template: Template,
        images: Arc<dyn HostImages>,
        zones: Arc<dyn Zones>,
        sign_ins: Arc<dyn CompanySignIns>,
        poll: Duration,
    ) -> Self {
        Self {
            api,
            template,
            images,
            zones,
            sign_ins,
            poll,
        }
    }

    async fn described(&self, name: &str) -> Result<Option<Found>, StackError> {
        match self
            .api
            .call("DescribeStacks", vec![pair("StackName", name)])
            .await
        {
            Ok(answer) => answer
                .child("DescribeStacksResult")
                .and_then(|result| result.members("Stacks").next())
                .and_then(found)
                .map(Some)
                .ok_or_else(|| unreadable("DescribeStacks")),
            Err(error) if absent(&error, name) => Ok(None),
            Err(error) => Err(refused(error)),
        }
    }

    async fn find(&self) -> Result<Read, StackError> {
        Ok(match self.described(STACK_NAME).await? {
            None => Read::Missing,
            Some(stack)
                if stack.tags.contains_key(DEPLOYMENT_TAG)
                    || stack.standing() == Standing::InReview =>
            {
                Read::Ours(stack)
            }
            Some(_) => Read::Foreign,
        })
    }

    async fn ours(&self) -> Result<Option<Found>, StackError> {
        match self.find().await? {
            Read::Missing => Ok(None),
            Read::Foreign => Err(StackError::Denied(FOREIGN.to_owned())),
            Read::Ours(stack) => Ok(Some(stack)),
        }
    }

    pub(super) async fn stack(&self) -> Result<Option<Found>, StackError> {
        self.ours().await
    }

    async fn parameters(
        &self,
        stack: Option<&Found>,
        form: Option<&Form>,
        release: &Release,
    ) -> Result<Pairs, StackError> {
        let sandbox = release.sandbox.clone().unwrap_or_default();
        let mut given: BTreeMap<&str, String> = BTreeMap::from([
            ("NessaVersion", release.version.clone()),
            ("BundleUrl", release.bundle_url.clone()),
            ("BundleSha256", release.bundle_sha256.clone()),
            ("SandboxArchiveUrl", sandbox.url),
            ("SandboxArchiveSha256", sandbox.sha256),
        ]);
        if stack.is_none() {
            let form = form.ok_or_else(|| {
                StackError::Unavailable(
                    "a first setup needs the gateway address and the admin's email".to_owned(),
                )
            })?;
            if let Some(company) = &form.sign_in {
                let company = self.sign_ins.checked(company).await?;
                given.insert(ISSUER_PARAMETER, company.issuer().to_owned());
                given.insert("IdentityClientId", company.client_id().to_owned());
                if let Some(name) = company.enterprise_name() {
                    given.insert("EnterpriseName", name.to_owned());
                }
            }
            given.insert("GatewayAddress", form.gateway_address.clone());
            given.insert(
                ZONE_PARAMETER,
                self.zones
                    .holding(&form.gateway_address)
                    .await?
                    .unwrap_or_default(),
            );
            given.insert("AdminEmail", form.admin_email.clone());
            given.insert("HostImageId", self.images.current().await?);
        }
        if let Some(name) = given
            .keys()
            .find(|name| !self.template.defaults.contains_key(**name))
        {
            return Err(StackError::Unavailable(format!(
                "the template takes no {name}"
            )));
        }
        let mut pairs = Pairs::new();
        let mut at = 0;
        for (name, default) in &self.template.defaults {
            let earlier = stack.is_some_and(|stack| stack.parameters.contains_key(name));
            let value = match given.get(name.as_str()) {
                Some(value) => pair("ParameterValue", value.as_str()),
                None if earlier => pair("UsePreviousValue", "true"),
                None if default.is_some() => continue,
                None => {
                    return Err(StackError::Unavailable(format!(
                        "the template needs a value for {name}"
                    )))
                }
            };
            at += 1;
            pairs.push(pair(
                format!("Parameters.member.{at}.ParameterKey"),
                name.as_str(),
            ));
            pairs.push(pair(format!("Parameters.member.{at}.{}", value.0), value.1));
        }
        Ok(pairs)
    }

    fn tags(&self, stack: Option<&Found>) -> Result<Pairs, StackError> {
        let tags = match stack {
            Some(stack) => stack.tags.clone(),
            None => BTreeMap::from([
                (
                    DEPLOYMENT_TAG.to_owned(),
                    self.template.default_of("DeploymentId")?.to_owned(),
                ),
                (
                    CELL_TAG.to_owned(),
                    self.template.default_of("CellId")?.to_owned(),
                ),
            ]),
        };
        Ok(tags
            .into_iter()
            .enumerate()
            .flat_map(|(at, (key, value))| {
                [
                    pair(format!("Tags.member.{}.Key", at + 1), key),
                    pair(format!("Tags.member.{}.Value", at + 1), value),
                ]
            })
            .collect())
    }

    async fn page(&self, set: &ChangeSetId, next: Option<&str>) -> Result<Page, StackError> {
        let mut pairs = vec![pair("ChangeSetName", set.as_str())];
        if let Some(next) = next {
            pairs.push(pair("NextToken", next));
        }
        let answer = self
            .api
            .call("DescribeChangeSet", pairs)
            .await
            .map_err(refused)?;
        let result = answer
            .child("DescribeChangeSetResult")
            .ok_or_else(|| unreadable("DescribeChangeSet"))?;
        match result.text_of("Status") {
            "CREATE_PENDING" | "CREATE_IN_PROGRESS" => Ok(Page::Waiting),
            "CREATE_COMPLETE" => {
                let changes = result
                    .members("Changes")
                    .map(change)
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| unreadable("DescribeChangeSet"))?;
                let next = result.text_of("NextToken");
                Ok(Page::Ready {
                    changes,
                    next: (!next.is_empty()).then(|| next.to_owned()),
                    execution: result.text_of("ExecutionStatus").to_owned(),
                })
            }
            "FAILED" => Ok(Page::Failed(result.text_of("StatusReason").to_owned())),
            other => Ok(Page::Failed(format!("the change set is {other}"))),
        }
    }

    fn text_for(&self, stack: Option<&Found>, form: Option<&Form>) -> Result<String, StackError> {
        let sizes = form.filter(|_| stack.is_none()).map(|form| &form.sizes);
        self.template.text(sizes)
    }

    async fn happened(&self, stack: &Found, token: &str) -> Result<Vec<Happened>, StackError> {
        let mut found = Vec::new();
        let mut next: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut pairs = vec![pair("StackName", stack.id.as_str())];
            if let Some(next) = next.take() {
                pairs.push(pair("NextToken", next));
            }
            let answer = self
                .api
                .call("DescribeStackEvents", pairs)
                .await
                .map_err(refused)?;
            let result = answer
                .child("DescribeStackEventsResult")
                .ok_or_else(|| unreadable("DescribeStackEvents"))?;
            for event in result.members("StackEvents") {
                if event.text_of("ClientRequestToken") != token {
                    return Ok(found);
                }
                found.push(Happened {
                    stack: event.text_of("PhysicalResourceId") == stack.id,
                    logical_id: event.text_of("LogicalResourceId").to_owned(),
                    kind: event.text_of("ResourceType").to_owned(),
                    status: event.text_of("ResourceStatus").to_owned(),
                    at_ms: expiration_ms(event.text_of("Timestamp"))
                        .ok_or_else(|| unreadable("DescribeStackEvents"))?,
                    reason: event.text_of("ResourceStatusReason").to_owned(),
                });
            }
            match result.text_of("NextToken") {
                "" => return Ok(found),
                more => next = Some(more.to_owned()),
            }
        }
        Err(unreadable("DescribeStackEvents"))
    }

    async fn named(&self, name: &str, stack: &str) -> Result<ChangeSetId, StackError> {
        let lost = || StackError::Unavailable("the change set's answer was lost".to_owned());
        let answer = self
            .api
            .call(
                "DescribeChangeSet",
                vec![pair("ChangeSetName", name), pair("StackName", stack)],
            )
            .await
            .map_err(|error| {
                if is(&error, &["ChangeSetNotFound", "ValidationError"]) {
                    lost()
                } else {
                    refused(error)
                }
            })?;
        answer
            .child("DescribeChangeSetResult")
            .map(|result| result.text_of("ChangeSetId"))
            .filter(|id| !id.is_empty())
            .map(ChangeSetId::new)
            .ok_or_else(lost)
    }

    async fn changes(&self, set: &ChangeSetId, available: bool) -> Result<Vec<Change>, StackError> {
        let mut waits = 0;
        let (mut all, mut next) = loop {
            match self.page(set, None).await? {
                Page::Waiting if waits < WAITS => {
                    waits += 1;
                    nessa_timer::clock::sleep(self.poll).await;
                }
                Page::Waiting => {
                    return Err(StackError::Unavailable(
                        "the change set was not ready in time".to_owned(),
                    ))
                }
                Page::Failed(reason) => return Err(StackError::Unavailable(reason)),
                Page::Ready {
                    changes,
                    next,
                    execution,
                } => {
                    if available && execution != "AVAILABLE" {
                        return Err(StackError::Unavailable(format!(
                            "the change set is {execution}"
                        )));
                    }
                    break (changes, next);
                }
            }
        };
        let mut pages = 1;
        while let Some(token) = next.take() {
            if pages == MAX_PAGES {
                return Err(unreadable("DescribeChangeSet"));
            }
            pages += 1;
            match self.page(set, Some(&token)).await? {
                Page::Ready {
                    changes,
                    next: more,
                    ..
                } => {
                    all.extend(changes);
                    next = more;
                }
                Page::Waiting | Page::Failed(_) => return Err(unreadable("DescribeChangeSet")),
            }
        }
        Ok(all)
    }

    async fn gone(&self, id: &str) -> Result<(), StackError> {
        for _ in 0..WAITS {
            match self.described(id).await? {
                None => return Ok(()),
                Some(stack) if stack.status == "DELETE_COMPLETE" => return Ok(()),
                Some(stack) if stack.status == "DELETE_IN_PROGRESS" => {
                    nessa_timer::clock::sleep(self.poll).await;
                }
                Some(stack) => return Err(stack.stuck()),
            }
        }
        Err(StackError::Unavailable(
            "the stack was not removed in time".to_owned(),
        ))
    }

    async fn delete(&self, stack: &Found) -> Result<(), StackError> {
        self.api
            .call("DeleteStack", vec![pair("StackName", stack.id.as_str())])
            .await
            .map_err(refused)?;
        self.gone(&stack.id).await
    }

    async fn drop_set(&self, set: &ChangeSetId) -> Result<(), StackError> {
        match self
            .api
            .call("DeleteChangeSet", vec![pair("ChangeSetName", set.as_str())])
            .await
        {
            Ok(_) => Ok(()),
            Err(error) if is(&error, &["ChangeSetNotFound"]) => Ok(()),
            Err(error) => Err(refused(error)),
        }
    }

    async fn ran(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        if let Read::Ours(stack) = self.find().await? {
            if stack.change_set.as_ref() == Some(set) {
                return Ok(ExecuteAnswer::AlreadyRan);
            }
        }
        match self
            .api
            .call(
                "DescribeChangeSet",
                vec![pair("ChangeSetName", set.as_str())],
            )
            .await
        {
            Ok(answer) => {
                let execution = answer
                    .child("DescribeChangeSetResult")
                    .ok_or_else(|| unreadable("DescribeChangeSet"))?
                    .text_of("ExecutionStatus");
                Ok(match execution {
                    "EXECUTE_IN_PROGRESS" | "EXECUTE_COMPLETE" | "EXECUTE_FAILED" => {
                        ExecuteAnswer::AlreadyRan
                    }
                    _ => ExecuteAnswer::NoLongerFits,
                })
            }
            Err(error) if is(&error, &["ChangeSetNotFound"]) => Ok(ExecuteAnswer::NoLongerFits),
            Err(error) => Err(refused(error)),
        }
    }
}

#[async_trait]
impl Stacks for CloudFormationStacks {
    async fn look(&self, release: &Release) -> Result<Seen, StackError> {
        let stack = match self.find().await? {
            Read::Missing => return Ok(Seen::Missing),
            Read::Foreign => return Ok(Seen::Foreign),
            Read::Ours(stack) => stack,
        };
        match stack.standing() {
            Standing::InReview => Ok(Seen::InReview),
            Standing::Changing => Ok(Seen::Changing(stack.offer())),
            Standing::FirstCreationFailed => Ok(Seen::FirstCreationFailed),
            Standing::Stuck => Err(stack.stuck()),
            Standing::Created => {
                let reads = |name: &str, value: &str| {
                    stack.parameters.get(name).map_or("", String::as_str) == value
                };
                Ok(Seen::Created {
                    protected: stack.protected,
                    on_this_release: reads("NessaVersion", &release.version)
                        && reads("BundleSha256", &release.bundle_sha256)
                        && reads(
                            "SandboxArchiveSha256",
                            release.sandbox.as_ref().map_or("", |of| &of.sha256),
                        ),
                })
            }
        }
    }

    async fn plan(
        &self,
        run: Run,
        offer: Offer,
        form: Option<&Form>,
        release: &Release,
    ) -> Result<Option<ChangeSetId>, StackError> {
        let stack = match (offer, self.ours().await?) {
            (Offer::Create, None) => None,
            (Offer::Create, Some(stack)) if stack.standing() == Standing::InReview => None,
            (Offer::Update, Some(stack)) if stack.standing() == Standing::Created => Some(stack),
            _ => return Ok(None),
        };
        let name = format!("nessa-{}-{}", run.get(), token()?);
        let target = stack
            .as_ref()
            .map_or(STACK_NAME, |stack| stack.id.as_str())
            .to_owned();
        let body = self.text_for(stack.as_ref(), form)?;
        let mut pairs = vec![
            pair("StackName", target.as_str()),
            pair("ChangeSetName", name.as_str()),
            pair("ClientToken", name.as_str()),
            pair(
                "ChangeSetType",
                if stack.is_some() { "UPDATE" } else { "CREATE" },
            ),
            pair("TemplateBody", body),
        ];
        if let Some(capability) = self.template.capability().name() {
            pairs.push(pair("Capabilities.member.1", capability));
        }
        pairs.extend(self.parameters(stack.as_ref(), form, release).await?);
        pairs.extend(self.tags(stack.as_ref())?);
        let made = match self.api.call("CreateChangeSet", pairs).await {
            Ok(answer) => answer
                .child("CreateChangeSetResult")
                .map(|result| result.text_of("Id").to_owned())
                .filter(|id| !id.is_empty()),
            Err(CallError::Lost(_)) => None,
            Err(CallError::Api { status, .. }) if status >= 500 => None,
            Err(error) => return Err(refused(error)),
        };
        Ok(Some(match made {
            Some(id) => ChangeSetId::new(id),
            None => self.named(&name, &target).await?,
        }))
    }

    async fn shown(&self, set: &ChangeSetId) -> Result<Vec<Change>, StackError> {
        self.changes(set, true).await
    }

    async fn discard(&self, set: &ChangeSetId) -> Result<(), StackError> {
        self.drop_set(set).await
    }

    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        let mut pairs = vec![pair("ChangeSetName", set.as_str())];
        if let Some(token) = execute_token(set) {
            pairs.push(pair("ClientRequestToken", token));
        }
        match self.api.call("ExecuteChangeSet", pairs).await {
            Ok(_) => Ok(ExecuteAnswer::Started),
            Err(error) if is(&error, &["InvalidChangeSetStatus", "ChangeSetNotFound"]) => {
                self.ran(set).await
            }
            Err(error) => Err(refused(error)),
        }
    }

    async fn settled(&self) -> Result<Option<Settled>, StackError> {
        let Some(stack) = self.ours().await? else {
            return Ok(Some(Settled::Undone(None)));
        };
        Ok(match stack.standing() {
            Standing::Changing => None,
            Standing::Created if stack.held() => Some(Settled::Applied(stack.change_set)),
            _ => Some(Settled::Undone(stack.change_set)),
        })
    }

    async fn asked(&self) -> Result<Vec<Change>, StackError> {
        match self.ours().await?.and_then(|stack| stack.change_set) {
            Some(set) => self.changes(&set, false).await,
            None => Ok(Vec::new()),
        }
    }

    async fn progress(&self) -> Result<Progress, StackError> {
        let Some(stack) = self.ours().await? else {
            return Ok(Progress::default());
        };
        let Some(token) = stack.change_set.as_ref().and_then(execute_token) else {
            return Ok(Progress::default());
        };
        let mut happened = self.happened(&stack, &token).await?;
        happened.reverse();
        Ok(progress(&happened))
    }

    async fn protect(&self) -> Result<(), StackError> {
        let stack = self
            .ours()
            .await?
            .filter(|stack| matches!(stack.standing(), Standing::Created | Standing::Changing))
            .ok_or_else(|| StackError::Unavailable("there is no stack".to_owned()))?;
        self.api
            .call(
                "UpdateTerminationProtection",
                vec![
                    pair("StackName", stack.id.as_str()),
                    pair("EnableTerminationProtection", "true"),
                ],
            )
            .await
            .map_err(refused)?;
        Ok(())
    }

    async fn remove(&self) -> Result<(), StackError> {
        let stack = self
            .ours()
            .await?
            .filter(|stack| stack.standing() == Standing::FirstCreationFailed)
            .ok_or_else(|| {
                StackError::Denied("only a stack whose first creation failed is removed".to_owned())
            })?;
        self.delete(&stack).await
    }
}
