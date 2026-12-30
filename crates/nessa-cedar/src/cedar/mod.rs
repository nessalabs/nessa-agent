use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid, Policy,
    PolicyId, PolicySet, Request, Schema, ValidationMode, Validator,
};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CedarError {
    SchemaParse(String),
    SchemaWarnings(Vec<String>),
    PolicyParse(String),
    TemplateNotAllowed,
    MissingPolicyId { policy_id: String },
    ReservedPolicyId { policy_id: String },
    DuplicatePolicyId { policy_id: String, detail: String },
    Validation(Vec<String>),
    EntityType(String),
    Entities(String),
    Context(String),
    Request(String),
    Evaluation(Vec<String>),
}

impl fmt::Display for CedarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SchemaParse(error) => write!(f, "schema does not parse: {error}"),
            Self::SchemaWarnings(warnings) => {
                write!(f, "schema emitted warnings: {}", warnings.join("; "))
            }
            Self::PolicyParse(error) => write!(f, "policies do not parse: {error}"),
            Self::TemplateNotAllowed => write!(f, "policy templates are not allowed"),
            Self::MissingPolicyId { policy_id } => {
                write!(f, "policy {policy_id} has no @id")
            }
            Self::ReservedPolicyId { policy_id } => {
                write!(f, "policy @id {policy_id:?} uses a reserved prefix")
            }
            Self::DuplicatePolicyId { policy_id, detail } => {
                write!(f, "policy @id {policy_id:?} is not unique: {detail}")
            }
            Self::Validation(found) => {
                write!(f, "policies do not validate: {}", found.join("; "))
            }
            Self::EntityType(error) => write!(f, "invalid entity type: {error}"),
            Self::Entities(error) => write!(f, "invalid entities: {error}"),
            Self::Context(error) => write!(f, "invalid context: {error}"),
            Self::Request(error) => write!(f, "invalid request: {error}"),
            Self::Evaluation(errors) => {
                write!(f, "evaluation failed: {}", errors.join("; "))
            }
        }
    }
}

impl std::error::Error for CedarError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CedarOutcome {
    pub allowed: bool,
    pub reasons: Vec<String>,
}

pub fn entity_uid(entity_type: &str, id: &str) -> Result<EntityUid, CedarError> {
    let entity_type = EntityTypeName::from_str(entity_type)
        .map_err(|error| CedarError::EntityType(error.to_string()))?;
    Ok(EntityUid::from_type_name_and_id(
        entity_type,
        EntityId::new(id),
    ))
}

pub struct CedarBundle {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

impl CedarBundle {
    pub fn from_json_schema(schema: &str, policies: &str) -> Result<Self, CedarError> {
        Self::from_json_schema_files(schema, &[policies], &[])
    }

    pub fn from_json_schema_files(
        schema: &str,
        files: &[&str],
        reserved_prefixes: &[&str],
    ) -> Result<Self, CedarError> {
        let schema = Schema::from_json_str(schema)
            .map_err(|error| CedarError::SchemaParse(error.to_string()))?;
        Self::from_parsed_schema(schema, files, reserved_prefixes)
    }

    pub fn from_cedar_schema(schema: &str, policies: &str) -> Result<Self, CedarError> {
        let (schema, warnings) = Schema::from_cedarschema_str(schema)
            .map_err(|error| CedarError::SchemaParse(error.to_string()))?;
        let warnings: Vec<String> = warnings.map(|warning| warning.to_string()).collect();
        if !warnings.is_empty() {
            return Err(CedarError::SchemaWarnings(warnings));
        }
        Self::from_parsed_schema(schema, &[policies], &[])
    }

    fn from_parsed_schema(
        schema: Schema,
        files: &[&str],
        reserved_prefixes: &[&str],
    ) -> Result<Self, CedarError> {
        let mut policies = PolicySet::new();
        for file in files {
            let parsed = PolicySet::from_str(file)
                .map_err(|error| CedarError::PolicyParse(error.to_string()))?;
            if parsed.templates().next().is_some() {
                return Err(CedarError::TemplateNotAllowed);
            }
            for policy in parsed.policies() {
                let id = policy
                    .annotation("id")
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| CedarError::MissingPolicyId {
                        policy_id: policy.id().to_string(),
                    })?;
                if reserved_prefixes
                    .iter()
                    .any(|prefix| id.starts_with(prefix))
                {
                    return Err(CedarError::ReservedPolicyId {
                        policy_id: id.to_owned(),
                    });
                }
                policies
                    .add(policy.new_id(PolicyId::new(id)))
                    .map_err(|error| CedarError::DuplicatePolicyId {
                        policy_id: id.to_owned(),
                        detail: error.to_string(),
                    })?;
            }
        }
        let bundle = Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        };
        bundle.validate_policies(&bundle.policies)?;
        Ok(bundle)
    }

    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    pub fn policies(&self) -> &PolicySet {
        &self.policies
    }

    pub fn validate_policies(&self, policies: &PolicySet) -> Result<(), CedarError> {
        let validation =
            Validator::new(self.schema.clone()).validate(policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            let found = validation
                .validation_errors()
                .map(ToString::to_string)
                .chain(validation.validation_warnings().map(ToString::to_string))
                .collect();
            return Err(CedarError::Validation(found));
        }
        Ok(())
    }

    pub fn with_extra_policies(
        &self,
        extra: impl IntoIterator<Item = Policy>,
    ) -> Result<PolicySet, CedarError> {
        let mut policies = self.policies.clone();
        for policy in extra {
            let policy_id = policy.id().to_string();
            policies
                .add(policy)
                .map_err(|error| CedarError::DuplicatePolicyId {
                    policy_id,
                    detail: error.to_string(),
                })?;
        }
        self.validate_policies(&policies)?;
        Ok(policies)
    }

    pub fn entities(
        &self,
        entities: impl IntoIterator<Item = Entity>,
    ) -> Result<Entities, CedarError> {
        Entities::from_entities(entities, Some(&self.schema))
            .map_err(|error| CedarError::Entities(error.to_string()))
    }

    pub fn entities_from_json(&self, value: serde_json::Value) -> Result<Entities, CedarError> {
        Entities::from_json_value(value, Some(&self.schema))
            .map_err(|error| CedarError::Entities(error.to_string()))
    }

    pub fn context_from_json(
        &self,
        value: serde_json::Value,
        action: &EntityUid,
    ) -> Result<Context, CedarError> {
        Context::from_json_value(value, Some((&self.schema, action)))
            .map_err(|error| CedarError::Context(error.to_string()))
    }

    pub fn request(
        &self,
        principal: EntityUid,
        action: EntityUid,
        resource: EntityUid,
        context: Context,
    ) -> Result<Request, CedarError> {
        Request::new(principal, action, resource, context, Some(&self.schema))
            .map_err(|error| CedarError::Request(error.to_string()))
    }

    pub fn evaluate(
        &self,
        request: &Request,
        entities: &Entities,
    ) -> Result<CedarOutcome, CedarError> {
        self.evaluate_with_policies(&self.policies, request, entities)
    }

    pub fn evaluate_with_policies(
        &self,
        policies: &PolicySet,
        request: &Request,
        entities: &Entities,
    ) -> Result<CedarOutcome, CedarError> {
        let response = self.authorizer.is_authorized(request, policies, entities);
        let errors: Vec<String> = response
            .diagnostics()
            .errors()
            .map(ToString::to_string)
            .collect();
        if !errors.is_empty() {
            return Err(CedarError::Evaluation(errors));
        }
        let mut reasons: Vec<String> = response
            .diagnostics()
            .reason()
            .map(ToString::to_string)
            .collect();
        reasons.sort();
        Ok(CedarOutcome {
            allowed: response.decision() == Decision::Allow,
            reasons,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = r#"{
        "Demo": {
            "entityTypes": {
                "Person": {},
                "Doc": {
                    "shape": {
                        "type": "Record",
                        "attributes": {
                            "owner": { "type": "Entity", "name": "Person" }
                        }
                    }
                }
            },
            "actions": {
                "read": {
                    "appliesTo": {
                        "principalTypes": ["Person"],
                        "resourceTypes": ["Doc"]
                    }
                }
            }
        }
    }"#;

    const POLICIES: &str = r#"
        @id("demo.owner-reads")
        permit (
            principal is Demo::Person,
            action == Demo::Action::"read",
            resource is Demo::Doc
        ) when {
            resource.owner == principal
        };
    "#;

    #[test]
    fn validates_and_evaluates_allow_and_default_deny() {
        let bundle = CedarBundle::from_json_schema(SCHEMA, POLICIES).unwrap();
        let entities = bundle
            .entities_from_json(serde_json::json!([
                { "uid": { "type": "Demo::Person", "id": "dana" }, "attrs": {}, "parents": [] },
                { "uid": { "type": "Demo::Person", "id": "alex" }, "attrs": {}, "parents": [] },
                {
                    "uid": { "type": "Demo::Doc", "id": "d1" },
                    "attrs": { "owner": { "__entity": { "type": "Demo::Person", "id": "dana" } } },
                    "parents": []
                }
            ]))
            .unwrap();
        let action = entity_uid("Demo::Action", "read").unwrap();
        let doc = entity_uid("Demo::Doc", "d1").unwrap();

        let allow_req = bundle
            .request(
                entity_uid("Demo::Person", "dana").unwrap(),
                action.clone(),
                doc.clone(),
                Context::empty(),
            )
            .unwrap();
        let allowed = bundle.evaluate(&allow_req, &entities).unwrap();
        assert!(allowed.allowed);
        assert_eq!(allowed.reasons, vec!["demo.owner-reads"]);

        let deny_req = bundle
            .request(
                entity_uid("Demo::Person", "alex").unwrap(),
                action,
                doc,
                Context::empty(),
            )
            .unwrap();
        let denied = bundle.evaluate(&deny_req, &entities).unwrap();
        assert!(!denied.allowed);
        assert!(denied.reasons.is_empty());
    }

    #[test]
    fn refuses_unnamed_duplicate_and_reserved_policy_ids() {
        let unnamed = r#"
            permit (
                principal is Demo::Person,
                action == Demo::Action::"read",
                resource is Demo::Doc
            );
        "#;
        let err = CedarBundle::from_json_schema(SCHEMA, unnamed)
            .err()
            .unwrap();
        assert!(matches!(err, CedarError::MissingPolicyId { .. }));
        assert!(err.to_string().contains("@id"));

        let duplicate = format!("{POLICIES}\n{POLICIES}");
        let err = CedarBundle::from_json_schema(SCHEMA, &duplicate)
            .err()
            .unwrap();
        assert!(matches!(err, CedarError::DuplicatePolicyId { .. }));

        let err = CedarBundle::from_json_schema_files(SCHEMA, &[POLICIES], &["demo."])
            .err()
            .unwrap();
        assert!(matches!(err, CedarError::ReservedPolicyId { .. }));
    }

    #[test]
    fn refuses_policy_templates_and_cedarschema_warnings() {
        let template = r#"
            @id("demo.template")
            permit (
                principal == ?principal,
                action == Demo::Action::"read",
                resource is Demo::Doc
            );
        "#;
        let err = CedarBundle::from_json_schema(SCHEMA, template)
            .err()
            .unwrap();
        assert_eq!(err, CedarError::TemplateNotAllowed);

        let clean_cedarschema = r#"
            namespace Demo {
                entity Person;
                entity Doc = { owner: Person };
                action "read" appliesTo { principal: [Person], resource: [Doc] };
            }
        "#;
        assert!(CedarBundle::from_cedar_schema(clean_cedarschema, POLICIES).is_ok());

        let warning_cedarschema = r#"
            namespace Demo {
                entity String;
                entity Person;
                entity Doc = { owner: Person };
                action "read" appliesTo { principal: [Person], resource: [Doc] };
            }
        "#;
        let err = CedarBundle::from_cedar_schema(warning_cedarschema, POLICIES)
            .err()
            .unwrap();
        assert!(matches!(err, CedarError::SchemaWarnings(warnings) if !warnings.is_empty()));
    }
}
