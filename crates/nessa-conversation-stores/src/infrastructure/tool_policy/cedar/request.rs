use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid,
    PolicySet, Request, RestrictedExpression,
};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use crate::application::{ToolDecision, ToolPolicyUnavailable};
use crate::domain::{ToolChoice, ToolPolicy, ToolPreset};

use super::bundle::Bundle;

pub(super) const OWNER: &str = "Nessa::Owner";
pub(super) const HELPER: &str = "Nessa::Helper";
pub(super) const GRANT: &str = "Nessa::Grant";
pub(super) const ACTION: &str = "Nessa::Action";
const RULES: &str = "rules";

pub(super) struct Ask {
    pub(super) principal: Entity,
    pub(super) action: &'static str,
    pub(super) resource: Entity,
    pub(super) others: Vec<Entity>,
    pub(super) context: Context,
}

pub(super) fn decide(
    authorizer: &Authorizer,
    bundle: &Bundle,
    policies: &PolicySet,
    ask: Ask,
) -> Result<ToolDecision, ToolPolicyUnavailable> {
    let schema = bundle.schema();
    let request = Request::new(
        ask.principal.uid(),
        uid(ACTION, ask.action)?,
        ask.resource.uid(),
        ask.context,
        Some(schema),
    )
    .map_err(|_| ToolPolicyUnavailable)?;
    let mut entities = vec![ask.principal, ask.resource];
    entities.extend(ask.others);
    let entities =
        Entities::from_entities(entities, Some(schema)).map_err(|_| ToolPolicyUnavailable)?;
    let response = authorizer.is_authorized(&request, policies, &entities);
    if response.diagnostics().errors().next().is_some() {
        return Err(ToolPolicyUnavailable);
    }
    let mut rules: Vec<String> = response
        .diagnostics()
        .reason()
        .map(ToString::to_string)
        .collect();
    rules.sort();
    Ok(match response.decision() {
        Decision::Allow => ToolDecision::Allow { rules },
        Decision::Deny => ToolDecision::Refuse { rules },
    })
}

pub(super) fn uid(entity_type: &str, id: &str) -> Result<EntityUid, ToolPolicyUnavailable> {
    let entity_type = EntityTypeName::from_str(entity_type).map_err(|_| ToolPolicyUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(
        entity_type,
        EntityId::new(id),
    ))
}

pub(super) fn entity(
    entity_type: &str,
    id: &str,
    attributes: impl IntoIterator<Item = (&'static str, RestrictedExpression)>,
) -> Result<Entity, ToolPolicyUnavailable> {
    Entity::new(
        uid(entity_type, id)?,
        attributes
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect::<HashMap<_, _>>(),
        HashSet::new(),
    )
    .map_err(|_| ToolPolicyUnavailable)
}

pub(super) fn owner() -> Result<Entity, ToolPolicyUnavailable> {
    entity(OWNER, "owner", [])
}

pub(super) fn helper() -> Result<Entity, ToolPolicyUnavailable> {
    entity(HELPER, "helper", [])
}

pub(super) fn grant(grant: &str, policy: &ToolPolicy) -> Result<Entity, ToolPolicyUnavailable> {
    let preset = match policy.tools() {
        ToolChoice::Preset(preset) => preset_name(*preset),
        ToolChoice::Rules(_) => RULES,
    };
    entity(
        GRANT,
        grant,
        [(
            "toolPreset",
            RestrictedExpression::new_string(preset.to_owned()),
        )],
    )
}

fn preset_name(preset: ToolPreset) -> &'static str {
    match preset {
        ToolPreset::ReadOnlyTools => "read_only_tools",
        ToolPreset::NoShell => "no_shell",
        ToolPreset::AskEverything => "ask_everything",
        ToolPreset::All => "all",
    }
}
