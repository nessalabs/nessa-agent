use crate::application::EnterprisePolicyEvaluator;
use crate::domain::{Action, Actor, Change, EnterpriseRecord};
use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid,
    PolicySet, Request, RestrictedExpression, Schema, ValidationMode, Validator,
};
use nessa_auth::domain::OrganizationId;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const AUTHORITY: &str = "authority";
const NO_STATE: &str = "none";
const UNKNOWN_STANDING: &str = "unknown";
const VIEW: &str = "view";
const LIST_PEOPLE: &str = "listPeople";

pub struct CedarEnterprisePolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

struct Unavailable(String);

impl Unavailable {
    fn at(step: &str, error: impl std::fmt::Display) -> Self {
        Self(format!("{step}: {error}"))
    }
}

enum Resource<'a> {
    Enterprise,
    Organization(&'a OrganizationId),
}

fn resource_of(change: &Change) -> Resource<'_> {
    match (change.action(), change.target_org()) {
        (
            Action::Join
            | Action::Leave
            | Action::Offer
            | Action::WithdrawOffer
            | Action::Publish
            | Action::FinishLeave,
            Some(organization),
        ) => Resource::Organization(organization),
        _ => Resource::Enterprise,
    }
}

impl CedarEnterprisePolicy {
    pub fn new() -> Result<Self, String> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    pub fn from_sources(schema: &str, policies: &str) -> Result<Self, String> {
        let schema = Schema::from_json_str(schema)
            .map_err(|error| format!("the enterprise policy schema does not parse: {error}"))?;
        let policies = PolicySet::from_str(policies)
            .map_err(|error| format!("the enterprise policies do not parse: {error}"))?;
        if let Some(unnamed) = policies
            .policies()
            .find(|policy| policy.annotation("id").is_none_or(str::is_empty))
        {
            return Err(format!("an enterprise policy has no @id: {}", unnamed.id()));
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            let found: Vec<String> = validation
                .validation_errors()
                .map(ToString::to_string)
                .chain(validation.validation_warnings().map(ToString::to_string))
                .collect();
            return Err(format!(
                "the enterprise policies do not validate: {}",
                found.join("; ")
            ));
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn organization(
        record: &EnterpriseRecord,
        organization: &OrganizationId,
    ) -> Result<Entity, Unavailable> {
        let state = record
            .org_state(organization)
            .map_or(NO_STATE, |state| state.as_str());
        Entity::new(
            uid("NessaEnterprise::Organization", organization.as_str())?,
            HashMap::from([(
                "state".to_owned(),
                RestrictedExpression::new_string(state.to_owned()),
            )]),
            HashSet::new(),
        )
        .map_err(|error| Unavailable::at("the organization", error))
    }

    fn principal(record: &EnterpriseRecord, actor: &Actor) -> Result<Entity, Unavailable> {
        match actor {
            Actor::Person(person) => {
                let standing = record
                    .standing(person)
                    .map_or(UNKNOWN_STANDING, |standing| standing.as_str());
                Entity::new(
                    uid("NessaEnterprise::Person", person.as_str())?,
                    HashMap::from([(
                        "standing".to_owned(),
                        RestrictedExpression::new_string(standing.to_owned()),
                    )]),
                    HashSet::new(),
                )
                .map_err(|error| Unavailable::at("the person", error))
            }
            Actor::Organization(organization) => Self::organization(record, organization),
            Actor::Authority => Ok(Entity::new_no_attrs(
                uid("NessaEnterprise::Authority", AUTHORITY)?,
                HashSet::new(),
            )),
        }
    }

    fn enterprise(record: &EnterpriseRecord) -> Result<Entity, Unavailable> {
        let admins = record
            .admins()
            .iter()
            .map(|person| {
                uid("NessaEnterprise::Person", person.as_str())
                    .map(RestrictedExpression::new_entity_uid)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Entity::new(
            uid("NessaEnterprise::Enterprise", record.id().as_str())?,
            HashMap::from([
                ("admins".to_owned(), RestrictedExpression::new_set(admins)),
                (
                    "ofOne".to_owned(),
                    RestrictedExpression::new_bool(record.is_of_one()),
                ),
            ]),
            HashSet::new(),
        )
        .map_err(|error| Unavailable::at("the enterprise", error))
    }

    fn decide(
        &self,
        actor: &Actor,
        action: &str,
        resource: Resource<'_>,
        record: &EnterpriseRecord,
    ) -> Result<bool, Unavailable> {
        let principal = Self::principal(record, actor)?;
        let resource = match resource {
            Resource::Enterprise => Self::enterprise(record)?,
            Resource::Organization(organization) => Self::organization(record, organization)?,
        };
        self.decide_with_entities(principal, action, resource)
    }

    fn decide_with_entities(
        &self,
        principal: Entity,
        action: &str,
        resource: Entity,
    ) -> Result<bool, Unavailable> {
        let request = Request::new(
            principal.uid(),
            uid("NessaEnterprise::Action", action)?,
            resource.uid(),
            Context::empty(),
            Some(&self.schema),
        )
        .map_err(|error| Unavailable::at("the request", error))?;
        let mut entities = vec![resource];
        if !entities
            .iter()
            .any(|entity| entity.uid() == principal.uid())
        {
            entities.push(principal);
        }
        let entities = Entities::from_entities(entities, Some(&self.schema))
            .map_err(|error| Unavailable::at("the entities", error))?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if let Some(error) = response.diagnostics().errors().next() {
            return Err(Unavailable::at("evaluation", error));
        }
        let policies: Vec<&str> = response
            .diagnostics()
            .reason()
            .filter_map(|id| self.policies.annotation(id, "id"))
            .collect();
        let allowed = response.decision() == Decision::Allow;
        if !allowed {
            tracing::info!(action, ?policies, "an enterprise call was not permitted");
        }
        Ok(allowed)
    }

    fn decide_view_invite_list(
        &self,
        person: &crate::domain::PersonId,
        view: &crate::domain::EnterpriseView,
    ) -> Result<bool, Unavailable> {
        let standing = view
            .person(person)
            .map_or(UNKNOWN_STANDING, |entry| entry.standing().as_str());
        let principal = Entity::new(
            uid("NessaEnterprise::Person", person.as_str())?,
            HashMap::from([(
                "standing".to_owned(),
                RestrictedExpression::new_string(standing.to_owned()),
            )]),
            HashSet::new(),
        )
        .map_err(|error| Unavailable::at("the person", error))?;
        let admins = view
            .admins()
            .iter()
            .map(|admin| {
                uid("NessaEnterprise::Person", admin.as_str())
                    .map(RestrictedExpression::new_entity_uid)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let resource = Entity::new(
            uid("NessaEnterprise::Enterprise", view.enterprise().as_str())?,
            HashMap::from([
                ("admins".to_owned(), RestrictedExpression::new_set(admins)),
                (
                    "ofOne".to_owned(),
                    RestrictedExpression::new_bool(view.of_one()),
                ),
            ]),
            HashSet::new(),
        )
        .map_err(|error| Unavailable::at("the enterprise", error))?;
        self.decide_with_entities(principal, "listInvites", resource)
    }
}

impl CedarEnterprisePolicy {
    fn answer(
        &self,
        actor: &Actor,
        action: &str,
        resource: Resource<'_>,
        record: &EnterpriseRecord,
    ) -> bool {
        self.decide(actor, action, resource, record)
            .unwrap_or_else(|Unavailable(error)| {
                tracing::error!(
                    %error,
                    action,
                    "the enterprise policy could not decide; the call is refused"
                );
                false
            })
    }
}

impl EnterprisePolicyEvaluator for CedarEnterprisePolicy {
    fn evaluate(&self, actor: &Actor, change: &Change, record: &EnterpriseRecord) -> bool {
        self.answer(actor, change.action().as_str(), resource_of(change), record)
    }

    fn may_view(
        &self,
        actor: &Actor,
        organization: &OrganizationId,
        record: &EnterpriseRecord,
    ) -> bool {
        self.answer(actor, VIEW, Resource::Organization(organization), record)
    }

    fn may_list_people(&self, actor: &Actor, record: &EnterpriseRecord) -> bool {
        self.answer(actor, LIST_PEOPLE, Resource::Enterprise, record)
    }

    fn may_list_invites(
        &self,
        person: &crate::domain::PersonId,
        view: &crate::domain::EnterpriseView,
    ) -> bool {
        self.decide_view_invite_list(person, view)
            .unwrap_or_else(|Unavailable(error)| {
                tracing::error!(
                    %error,
                    action = "listInvites",
                    "the enterprise policy could not decide; the call is refused"
                );
                false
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checked_in_bundle_validates() {
        assert!(CedarEnterprisePolicy::new().is_ok());
    }

    #[test]
    fn an_unnamed_policy_is_refused() {
        let policies = r#"
            permit (
                principal is NessaEnterprise::Authority,
                action == NessaEnterprise::Action::"finishLeave",
                resource is NessaEnterprise::Organization
            );
        "#;
        match CedarEnterprisePolicy::from_sources(SCHEMA, policies) {
            Err(error) => assert!(error.contains("@id"), "{error}"),
            Ok(_) => panic!("an unnamed policy was accepted"),
        }
    }
}
