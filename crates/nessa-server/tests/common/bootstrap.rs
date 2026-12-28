use nessa_auth::application::dto::{
    CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
    OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
};
use nessa_auth_adapters::local::BootstrapRequest;

pub struct OwnerBootstrap {
    gateway_id: String,
    organization_id: String,
    principal_id: String,
    display_name: Option<String>,
    membership_id: String,
    credential_id: String,
    issued_at: u64,
    grants: Vec<String>,
}

impl OwnerBootstrap {
    pub fn new(issued_at: u64, grants: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            gateway_id: "gateway".into(),
            organization_id: "org".into(),
            principal_id: "owner".into(),
            display_name: Some("Ada".to_owned()),
            membership_id: "member".into(),
            credential_id: "credential".into(),
            issued_at,
            grants: grants.into_iter().map(Into::into).collect(),
        }
    }

    pub fn gateway(mut self, gateway_id: impl Into<String>) -> Self {
        self.gateway_id = gateway_id.into();
        self
    }

    pub fn organization(mut self, organization_id: impl Into<String>) -> Self {
        self.organization_id = organization_id.into();
        self
    }

    pub fn principal(
        mut self,
        principal_id: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Self {
        self.principal_id = principal_id.into();
        self.display_name = Some(display_name.into());
        self
    }

    pub fn membership(mut self, membership_id: impl Into<String>) -> Self {
        self.membership_id = membership_id.into();
        self
    }

    pub fn credential_id(mut self, credential_id: impl Into<String>) -> Self {
        self.credential_id = credential_id.into();
        self
    }

    pub fn build(self) -> BootstrapRequest {
        let organization_id = self.organization_id;
        let gateway_id = self.gateway_id;
        let grants = self
            .grants
            .into_iter()
            .map(|action| CredentialGrantDto {
                action,
                resource: ResourceDto {
                    organization_id: organization_id.clone(),
                    id: gateway_id.clone(),
                },
            })
            .collect();
        BootstrapRequest {
            gateway_id,
            organization: OrganizationInputDto {
                id: organization_id.clone(),
            },
            principal: PrincipalInputDto {
                id: self.principal_id.clone(),
                kind: PrincipalKindDto::Human,
                display_name: self.display_name,
            },
            membership: MembershipInputDto {
                id: self.membership_id,
                principal_id: self.principal_id,
                organization_id,
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: self.credential_id,
            issued_at: self.issued_at,
            expires_at: None,
            grants,
        }
    }
}
