use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrincipalKindDto {
    Human,
    Integration,
    Agent,
    Gateway,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PrincipalInputDto {
    pub id: String,
    pub kind: PrincipalKindDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OrganizationInputDto {
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MembershipRoleDto {
    Admin,
    Member,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MembershipStateDto {
    Active,
    Disabled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MembershipInputDto {
    pub id: String,
    pub principal_id: String,
    pub organization_id: String,
    pub role: MembershipRoleDto,
    pub state: MembershipStateDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ResourceDto {
    pub organization_id: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CredentialGrantDto {
    pub action: String,
    pub resource: ResourceDto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CredentialMetadataDto {
    pub id: String,
    pub principal_id: String,
    pub organization_id: String,
    pub audience_id: String,
    pub issued_at: u64,
    pub expires_at: Option<u64>,
    pub revoked_at: Option<u64>,
    pub grants: Vec<CredentialGrantDto>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CredentialLifecycleDto {
    pub issued_at: u64,
    pub expires_at: Option<u64>,
    pub revoked_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssuanceCauseDto {
    Bootstrap,
    AdminIssue,
    AppIssue,
    WebhookIssue,
    DevicePairing,
    SurfaceProvision,
    OwnerRecovery,
    WindowIssue,
    ExternalSignIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupersessionDto {
    Provision,
    OwnerRecovery,
    AppReissue,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "kind")]
pub enum RevocationCauseDto {
    Explicit,
    #[serde(rename_all = "camelCase")]
    Superseded {
        by: String,
        supersession: SupersessionDto,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "kind")]
pub enum TransitionCauseDto {
    Issued { cause: IssuanceCauseDto },
    Revoked { cause: RevocationCauseDto },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "kind")]
pub enum InitiatorDto {
    Principal { id: String },
    LocalOperator,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CredentialTransitionDto {
    pub sequence: u64,
    pub revision: u64,
    pub correlation: Option<String>,
    pub credential_id: String,
    pub before: Option<CredentialLifecycleDto>,
    pub after: CredentialLifecycleDto,
    pub cause: TransitionCauseDto,
    pub initiator: InitiatorDto,
    pub at: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_metadata_round_trips_without_secrets() {
        let metadata = CredentialMetadataDto {
            id: "credential-1".into(),
            principal_id: "principal-1".into(),
            organization_id: "organization-1".into(),
            audience_id: "gateway-1".into(),
            issued_at: 1_725_000_000,
            expires_at: Some(1_725_086_400),
            revoked_at: None,
            grants: vec![CredentialGrantDto {
                action: "machines.read".into(),
                resource: ResourceDto {
                    organization_id: "organization-1".into(),
                    id: "gateway-1".into(),
                },
            }],
        };

        let json = serde_json::to_string(&metadata).expect("metadata serializes");
        assert!(!json.contains("token"));
        assert!(!json.contains("secret"));
        assert!(!json.contains("verifier"));
        assert_eq!(
            serde_json::from_str::<CredentialMetadataDto>(&json).expect("metadata deserializes"),
            metadata
        );
    }

    #[test]
    fn transition_round_trips_and_names_its_cause_explicitly() {
        let transition = CredentialTransitionDto {
            sequence: 2,
            revision: 3,
            correlation: Some("request-1".into()),
            credential_id: "credential-1".into(),
            before: Some(CredentialLifecycleDto {
                issued_at: 100,
                expires_at: None,
                revoked_at: None,
            }),
            after: CredentialLifecycleDto {
                issued_at: 100,
                expires_at: None,
                revoked_at: Some(150),
            },
            cause: TransitionCauseDto::Revoked {
                cause: RevocationCauseDto::Superseded {
                    by: "credential-2".into(),
                    supersession: SupersessionDto::Provision,
                },
            },
            initiator: InitiatorDto::Principal {
                id: "principal-1".into(),
            },
            at: 150,
        };
        let json = serde_json::to_string(&transition).expect("transition serializes");
        assert!(json.contains(r#""kind":"superseded""#));
        assert!(json.contains(r#""supersession":"provision""#));
        assert!(!json.contains("verifier"));
        assert_eq!(
            serde_json::from_str::<CredentialTransitionDto>(&json).expect("deserializes"),
            transition
        );
        assert!(serde_json::from_str::<CredentialTransitionDto>(
            &json.replace(r#""at":150"#, r#""at":150,"secret":"x""#)
        )
        .is_err());
    }

    #[test]
    fn identity_inputs_round_trip() {
        let principal = PrincipalInputDto {
            id: "principal-1".into(),
            kind: PrincipalKindDto::Human,
            display_name: Some("Ada".to_owned()),
        };
        let organization = OrganizationInputDto {
            id: "organization-1".into(),
        };
        let membership = MembershipInputDto {
            id: "membership-1".into(),
            principal_id: principal.id.clone(),
            organization_id: organization.id.clone(),
            role: MembershipRoleDto::Admin,
            state: MembershipStateDto::Active,
        };

        let principal_json = serde_json::to_string(&principal).expect("principal serializes");
        let organization_json =
            serde_json::to_string(&organization).expect("organization serializes");
        let membership_json = serde_json::to_string(&membership).expect("membership serializes");

        assert_eq!(
            serde_json::from_str::<PrincipalInputDto>(&principal_json)
                .expect("principal deserializes"),
            principal
        );
        assert_eq!(
            serde_json::from_str::<OrganizationInputDto>(&organization_json)
                .expect("organization deserializes"),
            organization
        );
        assert_eq!(
            serde_json::from_str::<MembershipInputDto>(&membership_json)
                .expect("membership deserializes"),
            membership
        );
    }

    #[test]
    fn input_dtos_reject_unknown_fields() {
        let principal = r#"{
            "id":"principal-1",
            "kind":"human",
            "trusted":true
        }"#;
        assert!(serde_json::from_str::<PrincipalInputDto>(principal).is_err());
    }
}
