//! The conversation access bundle, loaded and validated once, and each
//! question decided by it.
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    AgentBillings, CompanionOf, ConversationAccessPolicyEvaluator, EgressAsk, RequestShape,
    SandboxEgressPolicyEvaluator, ShareTarget,
};
use crate::domain::Capabilities;
use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, RestrictedExpression, Schema, ValidationMode, Validator,
};
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_auth::application::{
    app_credential::{is_app_principal, AppReach, AppReaches},
    group_admin::GroupClosureReader,
    ports::AccessError,
    resource_shares::{ShareRow, ShareRows, SharedKind, SharedResource},
};
use nessa_auth::domain::{
    org_statement::is_org_qualified, MembershipRole, OrganizationId, Owner, OwnerRef, PrincipalId,
};
use nessa_types::app_rights::PluginRight;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
    sync::Arc,
};

const SCHEMA: &str = include_str!("schema.json");
/// The bundle, one file per kind of party: owners, sharing, paired readers.
pub const POLICIES: [&str; 6] = [
    include_str!("ownership.cedar"),
    include_str!("shares.cedar"),
    include_str!("readers.cedar"),
    include_str!("profiles.cedar"),
    include_str!("sandboxes.cedar"),
    include_str!("decisions.cedar"),
];

/// The checked-in conversation access policy, strictly validated.
pub struct CedarConversationAccessPolicy {
    schema: Schema,
    policies: PolicySet,
    built_from: String,
    authorizer: Authorizer,
    groups: Option<Arc<dyn GroupClosureReader>>,
    apps: Option<Arc<dyn AppReaches>>,
    shares: Option<Arc<dyn ShareRows>>,
    billings: Option<Arc<dyn AgentBillings>>,
    hosted: bool,
}

/// A step of building a request or its entities, or of evaluating it, that
/// failed, and how: the access is denied, and this logged.
struct Unavailable(String);

impl Unavailable {
    /// `step` failed with `error`.
    fn at(step: &str, error: impl std::fmt::Display) -> Self {
        Self(format!("{step}: {error}"))
    }
}

impl CedarConversationAccessPolicy {
    /// Immutable inputs to the composed receiver read-policy fingerprint.
    /// The receiver profile owner hashes these exact enforcing sources; no
    /// caller copies this bundle or derives authorization from the digest.
    pub fn profile_sources() -> [&'static str; 6] {
        [
            SCHEMA,
            POLICIES[0],
            POLICIES[1],
            POLICIES[2],
            POLICIES[3],
            POLICIES[4],
        ]
    }

    /// Load and strictly validate the checked-in bundle.
    ///
    /// # Errors
    /// The bundle does not parse, does not validate without warnings, or
    /// holds a policy without an `@id` or two under the same one; the
    /// message says which.
    pub fn new() -> Result<Self, String> {
        Self::from_sources(SCHEMA, &POLICIES.join("\n"))
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, String> {
        let built_from = Sha256::new()
            .chain_update((schema.len() as u64).to_be_bytes())
            .chain_update(schema)
            .chain_update(policies)
            .finalize();
        let built_from = format!("{built_from:x}");
        let schema = Schema::from_json_str(schema).map_err(|error| {
            format!("the conversation access policy schema does not parse: {error}")
        })?;
        let parsed = PolicySet::from_str(policies)
            .map_err(|error| format!("the conversation access policies do not parse: {error}"))?;
        // Each policy is re-identified by its `@id`, so a decision's reasons
        // are the names the bundle gives and a repeated name fails `add`.
        let mut policies = PolicySet::new();
        for policy in parsed.policies() {
            let Some(id) = policy.annotation("id").filter(|id| !id.is_empty()) else {
                return Err(format!(
                    "a conversation access policy has no @id: {}",
                    policy.id()
                ));
            };
            policies
                .add(policy.new_id(PolicyId::new(id)))
                .map_err(|error| {
                    format!("the conversation access policy @id {id:?} is not unique: {error}")
                })?;
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            let found: Vec<String> = validation
                .validation_errors()
                .map(ToString::to_string)
                .chain(validation.validation_warnings().map(ToString::to_string))
                .collect();
            return Err(format!(
                "the conversation access policies do not validate: {}",
                found.join("; ")
            ));
        }
        Ok(Self {
            schema,
            policies,
            built_from,
            authorizer: Authorizer::new(),
            groups: None,
            apps: None,
            shares: None,
            billings: None,
            hosted: false,
        })
    }

    /// Read each person's and turn's group closure from `groups` whenever a
    /// question is about work a group owns. Without it no group owner is
    /// ever reached.
    #[must_use]
    pub fn with_groups(mut self, groups: Arc<dyn GroupClosureReader>) -> Self {
        self.groups = Some(groups);
        self
    }

    #[must_use]
    pub fn with_apps(mut self, apps: Arc<dyn AppReaches>) -> Self {
        self.apps = Some(apps);
        self
    }

    #[must_use]
    pub fn with_shares(mut self, shares: Arc<dyn ShareRows>) -> Self {
        self.shares = Some(shares);
        self
    }

    /// Read what each chat's agent runs on when a share's use is asked.
    /// Unbound, no share drives a chat.
    #[must_use]
    pub fn with_billings(mut self, billings: Arc<dyn AgentBillings>) -> Self {
        self.billings = Some(billings);
        self
    }

    #[must_use]
    pub fn hosted(mut self) -> Self {
        self.hosted = true;
        self
    }

    /// What the chat's agent runs on, read now, when `ask` is a share's use
    /// of one chat with an agent.
    fn billing(&self, ask: &AccessAsk<'_>) -> Result<Option<&'static str>, Unavailable> {
        if !BILLED_ACTIONS.contains(&ask.action) {
            return Ok(None);
        }
        let AccessResource::Conversation {
            id,
            owner,
            agent: Some(agent),
            ..
        } = ask.resource
        else {
            return Ok(None);
        };
        let Some(billings) = &self.billings else {
            return Ok(None);
        };
        billings
            .billing(id, owner, agent)
            .map(|billing| Some(billing.as_str()))
            .map_err(|error| Unavailable::at("the agent's credential", format!("{error:?}")))
    }

    fn app_reach(&self, ask: &AccessAsk<'_>) -> Result<Option<AppReach>, Unavailable> {
        let AccessSubject::Person {
            organization,
            principal,
            ..
        } = ask.subject
        else {
            return Ok(None);
        };
        if !is_app_principal(principal) {
            return Ok(None);
        }
        let Some(apps) = &self.apps else {
            return Ok(None);
        };
        let now =
            u64::try_from(now_ms()? / 1000).map_err(|error| Unavailable::at("the clock", error))?;
        apps.reach(organization, principal, now)
            .map_err(|error| Unavailable::at("the app's credential", format!("{error:?}")))
    }

    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        resource: &AccessResource<'_>,
        rows: &[ShareRow],
    ) -> Result<Vec<EntityUid>, Unavailable> {
        let owned_by_other = match *resource {
            AccessResource::Conversation { owner, .. }
            | AccessResource::Catalogue { owner, .. }
            | AccessResource::Artifact { owner, .. }
            | AccessResource::Library { owner, .. }
            | AccessResource::Channel { owner, .. } => {
                owner.organization() == organization
                    && match owner.subject() {
                        OwnerRef::Group(_) => true,
                        OwnerRef::Person(owner) => owner != principal,
                    }
            }
            AccessResource::Profile {
                organization: held,
                owner,
                ..
            }
            | AccessResource::Connector {
                organization: held,
                owner,
                ..
            } => {
                held == organization
                    && match owner {
                        OwnerRef::Group(_) => true,
                        OwnerRef::Person(owner) => owner != principal,
                    }
            }
            AccessResource::Workspace { .. } | AccessResource::Setting { .. } => {
                return Ok(Vec::new())
            }
        };
        let shared_with_other = rows.iter().any(|row| match &row.subject {
            OwnerRef::Group(_) => true,
            OwnerRef::Person(subject) => subject != principal,
        });
        if !owned_by_other && !shared_with_other {
            return Ok(Vec::new());
        }
        let Some(groups) = &self.groups else {
            return Ok(Vec::new());
        };
        match groups.closure(organization, principal) {
            Ok(closure) => {
                let mut owners = closure
                    .groups
                    .into_iter()
                    .map(|group| owner_uid(&OwnerRef::Group(group)))
                    .collect::<Result<Vec<_>, _>>()?;
                if let Some(person) = closure.stands_for {
                    owners.push(person_uid(&person)?);
                }
                Ok(owners)
            }
            Err(AccessError::Denied | AccessError::InactiveMembership) => Ok(Vec::new()),
            Err(error) => Err(Unavailable::at("the group closure", format!("{error:?}"))),
        }
    }

    /// Whether the person asking is an active member of their organization
    /// now, as the registry answers: a fact Cedar reads (`memberNow`), which
    /// `share.member_only` holds every share to. With no registry bound,
    /// nobody is known to be one.
    fn member_now(&self, ask: &AccessAsk<'_>) -> Result<bool, Unavailable> {
        let (organization, principal) = match ask.subject {
            AccessSubject::AgentTurn {
                organization,
                principal,
                ..
            }
            | AccessSubject::Person {
                organization,
                principal,
                ..
            }
            | AccessSubject::ReviewRecipient {
                organization,
                principal,
                ..
            } => (organization, principal),
            _ => return Ok(true),
        };
        let Some(groups) = &self.groups else {
            return Ok(false);
        };
        match groups.closure(organization, principal) {
            Ok(_) => Ok(true),
            Err(AccessError::Denied | AccessError::InactiveMembership) => Ok(false),
            Err(error) => Err(Unavailable::at("the membership", format!("{error:?}"))),
        }
    }

    fn decide(&self, ask: &AccessAsk<'_>) -> Result<AccessDecision, Unavailable> {
        let first = self.decide_with(ask, &[], None)?;
        if matches!(first, AccessDecision::Allow { .. }) {
            return Ok(first);
        }
        let Some((organization, kind, id)) = shared(ask) else {
            return Ok(first);
        };
        let Some(shares) = &self.shares else {
            return Ok(first);
        };
        let rows = shares
            .reaching(organization, SharedResource { kind, id: &id })
            .map_err(|error| Unavailable::at("the share rows", format!("{error:?}")))?;
        if rows.is_empty() {
            return Ok(first);
        }
        let facts = ShareFacts {
            now_ms: now_ms()?,
            billing: self.billing(ask)?,
            member: self.member_now(ask)?,
        };
        for row in &rows {
            let decision = self.decide_with(ask, &rows, Some((row, facts)))?;
            if matches!(decision, AccessDecision::Allow { .. }) {
                return Ok(decision);
            }
        }
        Ok(first)
    }

    fn decide_egress(&self, ask: &EgressAsk<'_>) -> Result<AccessDecision, Unavailable> {
        let mut attributes = owned(ask.owner)?.to_vec();
        attributes.extend([
            ("appNamespace", string(ask.app_namespace.as_str())),
            ("deleted", RestrictedExpression::new_bool(ask.deleted)),
        ]);
        let principal = entity(
            "NessaConversation::Conversation",
            "conversation",
            attributes,
        )?;
        let resource = entity(
            "NessaConversation::EgressHost",
            "host",
            [
                ("organization", string(ask.organization.as_str())),
                ("host", string(ask.host)),
                ("port", RestrictedExpression::new_long(i64::from(ask.port))),
                ("origin", string(ask.origin)),
            ],
        )?;
        self.authorize(
            principal,
            uid("NessaConversation::Action", "sandbox.egress")?,
            resource,
            Context::empty(),
        )
    }

    fn decide_with(
        &self,
        ask: &AccessAsk<'_>,
        rows: &[ShareRow],
        share: Option<(&ShareRow, ShareFacts)>,
    ) -> Result<AccessDecision, Unavailable> {
        let groups = match ask.subject {
            AccessSubject::AgentTurn {
                organization,
                principal,
                ..
            }
            | AccessSubject::Person {
                organization,
                principal,
                ..
            }
            | AccessSubject::ReviewRecipient {
                organization,
                principal,
                ..
            } => self.closure(organization, principal, &ask.resource, rows)?,
            _ => Vec::new(),
        };
        let principal = subject(&ask.subject, groups, self.app_reach(ask)?)?;
        let resource = resource(&ask.resource)?;
        let action = uid("NessaConversation::Action", ask.action.name())?;
        let mut pairs = context(ask, share, self.hosted)?;
        if ask.action == AccessAction::WorkflowsStartDue {
            let member = RestrictedExpression::new_bool(self.member_now(ask)?);
            pairs.push(("memberNow".to_owned(), member));
        }
        let context =
            Context::from_pairs(pairs).map_err(|error| Unavailable::at("the context", error))?;
        self.authorize(principal, action, resource, context)
    }

    fn authorize(
        &self,
        principal: Entity,
        action: EntityUid,
        resource: Entity,
        context: Context,
    ) -> Result<AccessDecision, Unavailable> {
        let request = Request::new(
            principal.uid(),
            action,
            resource.uid(),
            context,
            Some(&self.schema),
        )
        .map_err(|error| Unavailable::at("the request", error))?;
        let entities = Entities::from_entities([principal, resource], Some(&self.schema))
            .map_err(|error| Unavailable::at("the entities", error))?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if let Some(error) = response.diagnostics().errors().next() {
            return Err(Unavailable::at("evaluation", error));
        }
        let policies: Vec<String> = response
            .diagnostics()
            .reason()
            .filter_map(|id| self.policies.annotation(id, "id"))
            .map(str::to_owned)
            .collect();
        Ok(match response.decision() {
            Decision::Allow => AccessDecision::Allow { policies },
            // Cedar denies by a forbid it names, or by no permit at all.
            Decision::Deny if policies.is_empty() => {
                AccessDecision::Deny(AccessDenial::NotPermitted)
            }
            Decision::Deny => AccessDecision::Deny(AccessDenial::Forbidden { policies }),
        })
    }
}

impl ConversationAccessPolicyEvaluator for CedarConversationAccessPolicy {
    fn built_from(&self) -> &str {
        &self.built_from
    }

    fn evaluate(&self, ask: &AccessAsk<'_>) -> AccessDecision {
        self.decide(ask).unwrap_or_else(|Unavailable(error)| {
            tracing::error!(
                %error,
                action = ask.action.name(),
                "the conversation access policy could not decide; access is refused"
            );
            AccessDecision::Deny(AccessDenial::Unavailable)
        })
    }
}

impl SandboxEgressPolicyEvaluator for CedarConversationAccessPolicy {
    fn evaluate_egress(&self, ask: &EgressAsk<'_>) -> AccessDecision {
        self.decide_egress(ask)
            .unwrap_or_else(|Unavailable(error)| {
                tracing::error!(
                    %error,
                    host = ask.host,
                    "the sandbox egress policy could not decide; the host is left out"
                );
                AccessDecision::Deny(AccessDenial::Unavailable)
            })
    }
}

fn uid(entity_type: &str, id: &str) -> Result<EntityUid, Unavailable> {
    let entity_type = EntityTypeName::from_str(entity_type)
        .map_err(|error| Unavailable::at("an entity type", error))?;
    Ok(EntityUid::from_type_name_and_id(
        entity_type,
        EntityId::new(id),
    ))
}

fn string(value: &str) -> RestrictedExpression {
    RestrictedExpression::new_string(value.to_owned())
}

fn entity(
    entity_type: &str,
    id: &str,
    attributes: impl IntoIterator<Item = (&'static str, RestrictedExpression)>,
) -> Result<Entity, Unavailable> {
    member(entity_type, id, attributes, [])
}

/// An entity that is `in` the owner entities `parents`.
fn member(
    entity_type: &str,
    id: &str,
    attributes: impl IntoIterator<Item = (&'static str, RestrictedExpression)>,
    parents: impl IntoIterator<Item = EntityUid>,
) -> Result<Entity, Unavailable> {
    Entity::new(
        uid(entity_type, id)?,
        attributes
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect::<HashMap<_, _>>(),
        parents.into_iter().collect::<HashSet<_>>(),
    )
    .map_err(|error| Unavailable::at(entity_type, error))
}

/// The `Owner` entity `owner` is: `person:<id>` or `group:<id>`.
fn owner_uid(owner: &OwnerRef) -> Result<EntityUid, Unavailable> {
    uid("NessaConversation::Owner", &owner.cedar_id())
}

/// The `Owner` entity a person is.
fn person_uid(principal: &PrincipalId) -> Result<EntityUid, Unavailable> {
    owner_uid(&OwnerRef::Person(principal.clone()))
}

fn reference(owner: EntityUid) -> RestrictedExpression {
    RestrictedExpression::new_entity_uid(owner)
}

/// The organization, owner entity and owner kind of a content resource.
fn owned(owner: &Owner) -> Result<[(&'static str, RestrictedExpression); 3], Unavailable> {
    Ok([
        ("organization", string(owner.organization().as_str())),
        ("owner", reference(owner_uid(owner.subject())?)),
        ("ownerKind", string(owner.subject().kind())),
    ])
}

/// Who asks, as the schema's person, review recipient, reader or grant holder.
/// A person and a turn are in their own `person:` owner and in `groups`.
fn subject(
    subject: &AccessSubject<'_>,
    groups: Vec<EntityUid>,
    app: Option<AppReach>,
) -> Result<Entity, Unavailable> {
    match *subject {
        AccessSubject::AgentTurn {
            organization,
            principal,
            owner_initiated,
            conversation,
            is_helper,
        } => member(
            "NessaConversation::AgentTurn",
            principal.as_str(),
            [
                ("organization", string(organization.as_str())),
                ("id", string(principal.as_str())),
                (
                    "ownerInitiated",
                    RestrictedExpression::new_bool(owner_initiated),
                ),
                ("conversation", string(conversation)),
                ("isHelper", RestrictedExpression::new_bool(is_helper)),
            ],
            groups.into_iter().chain([person_uid(principal)?]),
        ),
        AccessSubject::Person {
            organization,
            principal,
            app_namespace,
        } => member(
            "NessaConversation::Person",
            principal.as_str(),
            [
                ("organization", string(organization.as_str())),
                ("id", string(principal.as_str())),
                ("appNamespace", string(app_namespace.as_str())),
            ]
            .into_iter()
            .chain(app.as_ref().map(app_fact).transpose()?),
            groups.into_iter().chain([person_uid(principal)?]),
        ),
        AccessSubject::ReviewRecipient {
            organization,
            principal,
            membership,
            app_namespace,
        } => member(
            "NessaConversation::ReviewRecipient",
            principal.as_str(),
            [
                ("organization", string(organization.as_str())),
                ("id", string(principal.as_str())),
                (
                    "membership",
                    string(match membership {
                        MembershipRole::Admin => "admin",
                        MembershipRole::Member => "member",
                    }),
                ),
                ("appNamespace", string(app_namespace.as_str())),
            ],
            groups.into_iter().chain([person_uid(principal)?]),
        ),
        AccessSubject::PairedReader {
            organization,
            signed_in_as,
            binding_owner,
            receiver,
        } => entity(
            "NessaConversation::Reader",
            receiver,
            [
                ("organization", string(organization.as_str())),
                ("signedInAs", reference(person_uid(signed_in_as)?)),
                ("bindingOwner", reference(person_uid(binding_owner)?)),
                ("receiver", string(receiver)),
            ],
        ),
        AccessSubject::GrantHolder { receiver } => entity(
            "NessaConversation::GrantHolder",
            receiver,
            [("receiver", string(receiver))],
        ),
        AccessSubject::WebhookReader {
            organization,
            principal,
            registration_owner,
        } => entity(
            "NessaConversation::WebhookReader",
            principal.as_str(),
            [
                ("organization", string(organization.as_str())),
                (
                    "registrationOwner",
                    reference(person_uid(registration_owner)?),
                ),
            ],
        ),
    }
}

/// What is asked about, as the schema's `Conversation`, `Catalogue`,
/// `Workspace`, `Channel` or `Setting`.
fn resource(resource: &AccessResource<'_>) -> Result<Entity, Unavailable> {
    match *resource {
        AccessResource::Conversation {
            owner,
            app_namespace,
            id: _,
            agent: _,
            deleted,
            created_by,
            project_lead,
            asked_of,
            made_for,
            full_access,
            decision_helper,
        } => {
            let mut attributes = owned(owner)?.to_vec();
            attributes.extend([
                ("appNamespace", string(app_namespace.as_str())),
                ("deleted", RestrictedExpression::new_bool(deleted)),
                ("fullAccess", RestrictedExpression::new_bool(full_access)),
                (
                    "decisionHelper",
                    RestrictedExpression::new_bool(decision_helper),
                ),
            ]);
            if let Some(created_by) = created_by {
                attributes.push(("createdBy", string(created_by)));
            }
            if let Some(lead) = project_lead {
                attributes.push(("projectLead", string(lead)));
            }
            if let Some(asked_of) = asked_of {
                attributes.push(("askedOf", string(asked_of)));
            }
            if let Some(app) = made_for {
                attributes.push(("madeFor", string(app.as_str())));
            }
            entity(
                "NessaConversation::Conversation",
                "conversation",
                attributes,
            )
        }
        AccessResource::Catalogue {
            owner,
            app_namespace,
        } => entity(
            "NessaConversation::Catalogue",
            "catalogue",
            owned(owner)?
                .into_iter()
                .chain([("appNamespace", string(app_namespace.as_str()))]),
        ),
        AccessResource::Artifact {
            owner,
            app_namespace,
        } => entity(
            "NessaConversation::Artifact",
            "artifact",
            owned(owner)?
                .into_iter()
                .chain([("appNamespace", string(app_namespace.as_str()))]),
        ),
        AccessResource::Library {
            owner,
            app_namespace,
        } => entity(
            "NessaConversation::Library",
            "library",
            owned(owner)?
                .into_iter()
                .chain([("appNamespace", string(app_namespace.as_str()))]),
        ),
        AccessResource::Workspace {
            organization,
            owner,
        } => entity(
            "NessaConversation::Workspace",
            "workspace",
            [
                ("organization", string(organization.as_str())),
                ("owner", reference(person_uid(owner)?)),
            ],
        ),
        AccessResource::Channel {
            owner,
            id: _,
            made_for,
        } => entity(
            "NessaConversation::Channel",
            "channel",
            owned(owner)?
                .into_iter()
                .chain(made_for.map(|app| ("madeFor", string(app.as_str())))),
        ),
        AccessResource::Setting {
            organization,
            owner,
            setting,
        } => entity(
            "NessaConversation::Setting",
            setting.as_str(),
            [
                ("organization", string(organization.as_str())),
                ("owner", string(owner.as_str())),
                ("level", string(setting.level().as_str())),
            ],
        ),
        AccessResource::Profile {
            organization,
            owner,
            owner_is_root,
        } => entity(
            "NessaConversation::Profile",
            "profile",
            [
                ("organization", string(organization.as_str())),
                ("owner", reference(owner_uid(owner)?)),
                ("ownerIsRoot", RestrictedExpression::new_bool(owner_is_root)),
            ],
        ),
        AccessResource::Connector {
            organization,
            id,
            owner,
            owner_is_root,
            kind,
        } => entity(
            "NessaConversation::Connector",
            id,
            [
                ("organization", string(organization.as_str())),
                ("connectorId", string(id)),
                ("owner", reference(owner_uid(owner)?)),
                ("ownerKind", string(owner.kind())),
                ("ownerIsRoot", RestrictedExpression::new_bool(owner_is_root)),
                ("kind", string(kind)),
            ],
        ),
    }
}

/// The capability set as the policy reads it.
fn capability_set(capabilities: Capabilities) -> Result<RestrictedExpression, Unavailable> {
    let names = capabilities.names().map(string).collect::<Vec<_>>();
    Ok(RestrictedExpression::new_set(names))
}

fn long(value: u64) -> Result<RestrictedExpression, Unavailable> {
    i64::try_from(value)
        .map(RestrictedExpression::new_long)
        .map_err(|error| Unavailable::at("a context time", error))
}

fn record(
    fields: impl IntoIterator<Item = (&'static str, RestrictedExpression)>,
) -> Result<RestrictedExpression, Unavailable> {
    RestrictedExpression::new_record(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value)),
    )
    .map_err(|error| Unavailable::at("a context record", error))
}

fn request_shape(request: &RequestShape<'_>) -> Result<RestrictedExpression, Unavailable> {
    let mut fields = vec![
        (
            "attachments",
            RestrictedExpression::new_bool(request.attachments),
        ),
        ("files", RestrictedExpression::new_bool(request.files)),
    ];
    if let Some(operation) = request.receipt_operation {
        fields.push(("receiptOperation", string(operation)));
    }
    if let Some(grantee) = request.grantee {
        fields.push((
            "grantee",
            record([
                ("kind", string(grantee.kind())),
                ("id", string(grantee.id())),
                ("owner", reference(owner_uid(grantee)?)),
                (
                    "outside",
                    RestrictedExpression::new_bool(is_org_qualified(grantee.id())),
                ),
            ])?,
        ));
    }
    record(fields)
}

fn share_target(target: &ShareTarget<'_>) -> Result<RestrictedExpression, Unavailable> {
    let grants = target
        .grants
        .iter()
        .map(|grant| {
            record([
                ("action", string(grant.action().as_str())),
                (
                    "organization",
                    string(grant.resource().organization_id().as_str()),
                ),
                ("resource", string(grant.resource().id().as_str())),
            ])
        })
        .collect::<Result<Vec<_>, _>>()?;
    let gateway = record([
        (
            "organization",
            string(target.gateway.organization_id().as_str()),
        ),
        ("resource", string(target.gateway.id().as_str())),
    ])?;
    record([
        ("organization", string(target.organization.as_str())),
        ("bindingOwner", string(target.binding_owner.as_str())),
        ("grants", RestrictedExpression::new_set(grants)),
        ("gateway", gateway),
    ])
}

/// What is read once for every share row a request is asked under: the
/// clock, what the chat's agent runs on, and whether the person is an
/// active member.
#[derive(Clone, Copy)]
struct ShareFacts {
    now_ms: i64,
    billing: Option<&'static str>,
    member: bool,
}

/// The schema's `Ask` context: the capabilities held, the request's shape,
/// and a share's target, each only as present.
fn context(
    ask: &AccessAsk<'_>,
    share: Option<(&ShareRow, ShareFacts)>,
    hosted: bool,
) -> Result<Vec<(String, RestrictedExpression)>, Unavailable> {
    let mut pairs = vec![("request".to_owned(), request_shape(&ask.request)?)];
    if hosted {
        pairs.push(("hosted".to_owned(), RestrictedExpression::new_bool(true)));
    }
    if ask.request.team_profiles {
        pairs.push((
            "teamProfiles".to_owned(),
            RestrictedExpression::new_bool(true),
        ));
    }
    if let Some(role) = ask.request.actor_role {
        let role = match role {
            MembershipRole::Admin => "admin",
            MembershipRole::Member => "member",
        };
        pairs.push(("actorRole".to_owned(), string(role)));
    }
    if let Some(profile) = ask.request.profile {
        pairs.push((
            "profile".to_owned(),
            record([
                ("owner", reference(owner_uid(profile.owner)?)),
                (
                    "ownerIsRoot",
                    RestrictedExpression::new_bool(profile.owner_is_root),
                ),
                (
                    "connectors",
                    RestrictedExpression::new_set(profile.connectors.iter().copied().map(string)),
                ),
            ])?,
        ));
    }
    if let Some(access) = ask.request.thread_access {
        pairs.push((
            "threadAccess".to_owned(),
            record([
                ("asked", string(access.asked)),
                ("current", string(access.current)),
                (
                    "elsewhere",
                    RestrictedExpression::new_bool(access.elsewhere),
                ),
            ])?,
        ));
    }
    if ask.request.person_words {
        pairs.push((
            "personWords".to_owned(),
            RestrictedExpression::new_bool(true),
        ));
    }
    if let Some(settle) = ask.request.settle {
        let mut fields = vec![
            ("actor", string(settle.actor.as_str())),
            ("kind", string(settle.kind.as_str())),
            ("askKind", string(settle.ask_kind.as_str())),
            (
                "staleRuleBasis",
                RestrictedExpression::new_bool(settle.stale_rule_basis),
            ),
            (
                "stillScreening",
                RestrictedExpression::new_bool(settle.still_screening),
            ),
        ];
        if let Some(helper) = settle.helper {
            fields.push((
                "helper",
                record([
                    (
                        "sendBackOn",
                        RestrictedExpression::new_bool(helper.send_back_on),
                    ),
                    ("answerOn", RestrictedExpression::new_bool(helper.answer_on)),
                    (
                        "choiceEasy",
                        RestrictedExpression::new_bool(helper.choice_easy),
                    ),
                    ("access", RestrictedExpression::new_bool(helper.access)),
                ])?,
            ));
        }
        if let Some(pick) = settle.auto_pick {
            let mut facts = vec![
                (
                    "agentAllowed",
                    RestrictedExpression::new_bool(pick.agent_allowed),
                ),
                (
                    "recommendedEasy",
                    RestrictedExpression::new_bool(pick.recommended_easy),
                ),
                ("access", RestrictedExpression::new_bool(pick.access)),
                ("settingOn", RestrictedExpression::new_bool(pick.setting_on)),
                ("paused", RestrictedExpression::new_bool(pick.paused)),
                ("nowMs", long(pick.now_ms)?),
            ];
            if let Some(due) = pick.due_ms {
                facts.push(("dueMs", long(due)?));
            }
            fields.push(("autoPick", record(facts)?));
        }
        if let Some(voice) = settle.voice {
            let facts = vec![
                (
                    "grantLive",
                    RestrictedExpression::new_bool(voice.grant_live),
                ),
                (
                    "choiceEasy",
                    RestrictedExpression::new_bool(voice.choice_easy),
                ),
                ("ownWords", RestrictedExpression::new_bool(voice.own_words)),
                ("access", RestrictedExpression::new_bool(voice.access)),
            ];
            fields.push(("voice", record(facts)?));
        }
        pairs.push(("settle".to_owned(), record(fields)?));
    }
    if let Some(explain) = ask.request.explain {
        let mut fields = vec![
            ("settled", RestrictedExpression::new_bool(explain.settled)),
            ("nowMs", long(explain.now_ms)?),
            ("windowMs", long(explain.window_ms)?),
        ];
        if let Some(settler) = explain.settler {
            fields.push(("settler", string(settler)));
        }
        if let Some(settled_at_ms) = explain.settled_at_ms {
            fields.push(("settledAtMs", long(settled_at_ms)?));
        }
        pairs.push(("explain".to_owned(), record(fields)?));
    }
    if let Some(initiator) = ask.request.follow_up {
        let initiator = match initiator {
            Initiator::Owner => "owner",
            Initiator::Shared(_) => "shared",
            Initiator::Grant(_) => "grant",
            Initiator::Agent(_) => "agent",
        };
        pairs.push((
            "followUp".to_owned(),
            record([("initiator", string(initiator))])?,
        ));
    }
    if let Some(rule_change) = ask.request.rule_change {
        pairs.push((
            "ruleChange".to_owned(),
            record([
                ("actor", string(rule_change.actor.as_str())),
                ("operation", string(rule_change.operation.as_str())),
            ])?,
        ));
    }
    if let Some(holds) = ask.request.app_holds {
        pairs.push((
            "appHolds".to_owned(),
            RestrictedExpression::new_set(
                holds
                    .iter()
                    .flat_map(|held| held.included())
                    .filter(|held| held.covers().is_some())
                    .map(|held| string(held.as_str())),
            ),
        ));
    }
    if let Some(needed) = ask.request.app_needs {
        pairs.push((
            "appNeedsOneOf".to_owned(),
            RestrictedExpression::new_set(
                PluginRight::ALL
                    .into_iter()
                    .filter(|right| right.includes(needed))
                    .map(|right| string(right.as_str())),
            ),
        ));
    }
    if let Some(person) = ask.request.app_acts_for {
        pairs.push(("appActsFor".to_owned(), reference(person_uid(person)?)));
    }
    if let (Some(of), AccessSubject::Person { principal, .. }) =
        (ask.request.companion_of, ask.subject)
    {
        let mut fields = vec![(
            "askedByApp",
            RestrictedExpression::new_bool(is_app_principal(principal)),
        )];
        if let CompanionOf::App(app) = of {
            fields.push(("app", string(app.as_str())));
        }
        pairs.push(("companion".to_owned(), record(fields)?));
    }
    if let Some(owner) = ask.request.chat_owner {
        pairs.push((
            "chat".to_owned(),
            record([
                ("owner", reference(owner_uid(owner)?)),
                ("ownerKind", string(owner.kind())),
            ])?,
        ));
    }
    if let Some(connector) = ask.request.connector {
        pairs.push((
            "connector".to_owned(),
            record([
                ("connectorId", string(connector.id)),
                ("ownerKind", string(connector.owner.kind())),
                ("owner", reference(owner_uid(connector.owner)?)),
                (
                    "ownerIsRoot",
                    RestrictedExpression::new_bool(connector.owner_is_root),
                ),
            ])?,
        ));
    }
    if let Some((row, facts)) = share {
        pairs.push(("share".to_owned(), share_fact(row)?));
        pairs.push((
            "nowMs".to_owned(),
            RestrictedExpression::new_long(facts.now_ms),
        ));
        pairs.push((
            "memberNow".to_owned(),
            RestrictedExpression::new_bool(facts.member),
        ));
        if let Some(billing) = facts.billing {
            pairs.push(("agentCredential".to_owned(), string(billing)));
        }
    }
    if let Some(capabilities) = ask.held {
        pairs.push(("capabilities".to_owned(), capability_set(capabilities)?));
    }
    if let Some(target) = &ask.target {
        pairs.push(("target".to_owned(), share_target(target)?));
    }
    Ok(pairs)
}

const SHARED_ACTIONS: [AccessAction; 7] = [
    AccessAction::Read,
    AccessAction::ArtifactRead,
    AccessAction::Comment,
    AccessAction::ArtifactComment,
    AccessAction::Drive,
    AccessAction::ShareDrive,
    AccessAction::Settle,
];

/// The Nessa tools a turn a share started may call, each decided by the
/// share of the person who started it (`share.turn_tools`), never by the
/// name the chat was opened in.
const SHARED_TURN_ACTIONS: [AccessAction; 10] = [
    AccessAction::ReadTurns,
    AccessAction::AskOwner,
    AccessAction::PublishFile,
    AccessAction::ChangesRead,
    AccessAction::ChangesGuideWrite,
    AccessAction::PlanWrite,
    AccessAction::Post,
    AccessAction::ProjectRulesRead,
    AccessAction::DecisionScreen,
    AccessAction::HelperContextRead,
];

const BILLED_ACTIONS: [AccessAction; 11] = [
    AccessAction::Drive,
    AccessAction::Settle,
    AccessAction::ReadTurns,
    AccessAction::AskOwner,
    AccessAction::PublishFile,
    AccessAction::ChangesRead,
    AccessAction::ChangesGuideWrite,
    AccessAction::PlanWrite,
    AccessAction::Post,
    AccessAction::ProjectRulesRead,
    AccessAction::DecisionScreen,
];

fn shared<'a>(ask: &'a AccessAsk<'_>) -> Option<(&'a OrganizationId, SharedKind, String)> {
    let organization = match ask.subject {
        AccessSubject::Person { organization, .. } if SHARED_ACTIONS.contains(&ask.action) => {
            organization
        }
        AccessSubject::AgentTurn {
            organization,
            owner_initiated: false,
            ..
        } if SHARED_TURN_ACTIONS.contains(&ask.action) => organization,
        AccessSubject::AgentTurn {
            organization,
            is_helper: true,
            ..
        } if matches!(
            ask.action,
            AccessAction::DecisionScreen | AccessAction::HelperContextRead
        ) =>
        {
            organization
        }
        _ => return None,
    };
    match ask.resource {
        AccessResource::Conversation { id: Some(id), .. } => {
            Some((organization, SharedKind::Conversation, id.to_string()))
        }
        AccessResource::Channel { id: Some(id), .. } => {
            Some((organization, SharedKind::Channel, id.as_str().to_owned()))
        }
        _ => None,
    }
}

fn now_ms() -> Result<i64, Unavailable> {
    let since = nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| Unavailable::at("the clock", error))?;
    i64::try_from(since.as_millis()).map_err(|error| Unavailable::at("the clock", error))
}

fn app_fact(app: &AppReach) -> Result<(&'static str, RestrictedExpression), Unavailable> {
    Ok((
        "app",
        record([
            ("id", string(app.app.as_str())),
            ("actsFor", reference(person_uid(&app.acts_for)?)),
            (
                "rights",
                RestrictedExpression::new_set(
                    app.rights
                        .iter()
                        .flat_map(|held| held.included())
                        .filter(|held| held.covers().is_some())
                        .map(|held| string(held.as_str())),
                ),
            ),
        ])?,
    ))
}

fn share_fact(row: &ShareRow) -> Result<RestrictedExpression, Unavailable> {
    let mut fields = vec![
        ("subject", reference(owner_uid(&row.subject)?)),
        (
            "capabilities",
            RestrictedExpression::new_set(row.role.capabilities().iter().copied().map(string)),
        ),
    ];
    if let Some(ends) = row.ends_at_ms {
        let ends = i64::try_from(ends).map_err(|error| Unavailable::at("a share's end", error))?;
        fields.push(("endsAtMs", RestrictedExpression::new_long(ends)));
    }
    record(fields)
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/access_policy.rs"]
mod tests;
