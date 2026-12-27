use super::config::key;
use super::environment::read_optional;
use super::error::EnvironmentError;
use super::source::EnvSource;
use nessa_auth::adapters::oidc::Tenancy;
use nessa_auth::application::identity_verifier::MembershipSource;
use nessa_auth::domain::NormalizedEmail;

const OPENID: &str = "openid";
const EMAIL: &str = "email";
const OFFLINE_ACCESS: &str = "offline_access";
const WITH_REFRESH: &str = "openid profile email offline_access";
const WITHOUT_REFRESH: &str = "openid profile email";
const DEFAULT_ADMIN_ROLE: &str = "admin";
const DEFAULT_ORGANIZATION_CLAIM: &str = "org_id";
const DEFAULT_ROLE_CLAIM: &str = "role";
const DEFAULT_WORKOS_API: &str = "https://api.workos.com";
pub const COGNITO_ROLE_CLAIM: &str = "cognito:groups";

const EVERY_SETTING: [&str; 13] = [
    key::IDENTITY_PROVIDER,
    key::IDENTITY_CLIENT_ID,
    key::IDENTITY_ORGANIZATION,
    key::IDENTITY_ADMIN_ROLE,
    key::IDENTITY_ORGANIZATION_CLAIM,
    key::IDENTITY_ROLE_CLAIM,
    key::IDENTITY_SCOPES,
    key::IDENTITY_MEMBERS,
    key::IDENTITY_FIRST_ADMIN,
    key::IDENTITY_USER_POOL_ID,
    key::IDENTITY_API_URL,
    key::IDENTITY_API_KEY,
    key::IDENTITY_TOKEN_AUDIENCE,
];

#[derive(Clone, PartialEq, Eq)]
pub struct HostedIdentity {
    issuer: String,
    client_id: String,
    admin_role: String,
    scopes: Vec<String>,
    membership: HostedMembership,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostedMembership {
    Token {
        organization_claim: String,
        organization: String,
        role_claim: String,
    },
    Roster {
        tenancy: Tenancy,
        first_admin: NormalizedEmail,
    },
    Feed(WorkosDirectorySettings),
    Listing(CognitoPool),
}

#[derive(Clone, PartialEq, Eq)]
pub struct WorkosDirectorySettings {
    pub organization: String,
    pub api_url: String,
    pub api_key: String,
    pub token_audience: String,
}

impl std::fmt::Debug for WorkosDirectorySettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorkosDirectorySettings")
            .field("organization", &self.organization)
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CognitoPool {
    pub organization: String,
    pub user_pool_id: String,
    pub region: String,
    pub api_url: Option<String>,
}

const MAX_POOL_ID_BYTES: usize = 55;

fn pool_region(user_pool_id: &str) -> Option<&str> {
    let (region, id) = user_pool_id.split_once('_')?;
    let region_named = !region.is_empty()
        && region
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    let id_named = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
    (user_pool_id.len() <= MAX_POOL_ID_BYTES && region_named && id_named).then_some(region)
}

fn pool_issuer(region: &str, user_pool_id: &str) -> String {
    format!("https://cognito-idp.{region}.amazonaws.com/{user_pool_id}")
}

impl HostedIdentity {
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn admin_role(&self) -> &str {
        &self.admin_role
    }

    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    pub fn membership(&self) -> &HostedMembership {
        &self.membership
    }

    pub fn source(&self) -> MembershipSource {
        match &self.membership {
            HostedMembership::Token { .. } => MembershipSource::Token,
            HostedMembership::Roster { .. } => MembershipSource::Roster,
            HostedMembership::Feed(_) => MembershipSource::Feed,
            HostedMembership::Listing(_) => MembershipSource::Listing,
        }
    }

    pub fn organization(&self) -> &str {
        match &self.membership {
            HostedMembership::Token { organization, .. }
            | HostedMembership::Roster {
                tenancy:
                    Tenancy::Claim {
                        value: organization,
                        ..
                    }
                    | Tenancy::WholeIssuer { organization },
                ..
            }
            | HostedMembership::Feed(WorkosDirectorySettings { organization, .. })
            | HostedMembership::Listing(CognitoPool { organization, .. }) => organization,
        }
    }
}

impl std::fmt::Debug for HostedIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HostedIdentity")
            .field("issuer", &self.issuer)
            .field("organization", &self.organization())
            .field("source", &self.source())
            .field("scopes", &self.scopes)
            .finish_non_exhaustive()
    }
}

fn refused<T>(message: &'static str) -> Result<T, EnvironmentError> {
    Err(EnvironmentError::Backend(message))
}

fn none_set(
    source: &impl EnvSource,
    variables: &[&'static str],
    message: &'static str,
) -> Result<(), EnvironmentError> {
    for variable in variables {
        if read_optional(source, variable)?.is_some() {
            return refused(message);
        }
    }
    Ok(())
}

fn is_scope_token(scope: &str) -> bool {
    scope
        .bytes()
        .all(|byte| matches!(byte, 0x21 | 0x23..=0x5b | 0x5d..=0x7e))
}

fn scopes(
    source: &impl EnvSource,
    preset_default: &'static str,
) -> Result<Vec<String>, EnvironmentError> {
    let named = read_optional(source, key::IDENTITY_SCOPES)?;
    let mut scopes = vec![OPENID.to_owned()];
    for scope in named.as_deref().unwrap_or(preset_default).split(' ') {
        if scope.is_empty() || !is_scope_token(scope) {
            return refused("NESSA_IDENTITY_SCOPES must be scope names separated by single spaces");
        }
        if !scopes.iter().any(|held| held == scope) {
            scopes.push(scope.to_owned());
        }
    }
    Ok(scopes)
}

fn roster_asked(source: &impl EnvSource) -> Result<bool, EnvironmentError> {
    match read_optional(source, key::IDENTITY_MEMBERS)?.as_deref() {
        None => Ok(false),
        Some("roster") => Ok(true),
        Some(_) => refused("NESSA_IDENTITY_MEMBERS must be roster when it is set"),
    }
}

fn roster(
    source: &impl EnvSource,
    tenancy: Tenancy,
    scopes: &[String],
) -> Result<HostedMembership, EnvironmentError> {
    if !scopes.iter().any(|scope| scope == EMAIL) {
        return refused(
            "NESSA_IDENTITY_MEMBERS=roster needs the email scope in NESSA_IDENTITY_SCOPES: an invite is matched by verified email",
        );
    }
    let Some(first_admin) = read_optional(source, key::IDENTITY_FIRST_ADMIN)? else {
        return refused("NESSA_IDENTITY_MEMBERS=roster needs NESSA_IDENTITY_FIRST_ADMIN");
    };
    let Ok(first_admin) = NormalizedEmail::parse(&first_admin) else {
        return refused("NESSA_IDENTITY_FIRST_ADMIN must be one email address");
    };
    Ok(HostedMembership::Roster {
        tenancy,
        first_admin,
    })
}

fn oidc(
    source: &impl EnvSource,
    client_id: &str,
    scopes: &[String],
) -> Result<HostedMembership, EnvironmentError> {
    none_set(
        source,
        &[
            key::IDENTITY_USER_POOL_ID,
            key::IDENTITY_API_URL,
            key::IDENTITY_API_KEY,
            key::IDENTITY_TOKEN_AUDIENCE,
        ],
        "NESSA_IDENTITY_PROVIDER=oidc does not read NESSA_IDENTITY_USER_POOL_ID, NESSA_IDENTITY_API_URL, NESSA_IDENTITY_API_KEY or NESSA_IDENTITY_TOKEN_AUDIENCE",
    )?;
    let organization = read_optional(source, key::IDENTITY_ORGANIZATION)?;
    let organization_claim = read_optional(source, key::IDENTITY_ORGANIZATION_CLAIM)?;
    let roster_asked = roster_asked(source)?;
    let tenancy = match (organization, organization_claim) {
        (Some(organization), claim) => Tenancy::Claim {
            name: claim.unwrap_or_else(|| DEFAULT_ORGANIZATION_CLAIM.to_owned()),
            value: organization,
        },
        (None, Some(_)) => {
            return refused(
                "NESSA_IDENTITY_ORGANIZATION_CLAIM needs NESSA_IDENTITY_ORGANIZATION",
            )
        }
        (None, None) if roster_asked => Tenancy::WholeIssuer {
            organization: client_id.to_owned(),
        },
        (None, None) => {
            return refused(
                "NESSA_IDENTITY_PROVIDER=oidc without NESSA_IDENTITY_ORGANIZATION needs NESSA_IDENTITY_MEMBERS=roster: otherwise everyone with an account at the issuer would be a member",
            )
        }
    };
    if roster_asked {
        return roster(source, tenancy, scopes);
    }
    none_set(
        source,
        &[key::IDENTITY_FIRST_ADMIN],
        "NESSA_IDENTITY_FIRST_ADMIN needs NESSA_IDENTITY_MEMBERS=roster",
    )?;
    let Tenancy::Claim { name, value } = tenancy else {
        return refused("NESSA_IDENTITY_PROVIDER=oidc needs NESSA_IDENTITY_ORGANIZATION");
    };
    Ok(HostedMembership::Token {
        organization_claim: name,
        organization: value,
        role_claim: read_optional(source, key::IDENTITY_ROLE_CLAIM)?
            .unwrap_or_else(|| DEFAULT_ROLE_CLAIM.to_owned()),
    })
}

fn workos(source: &impl EnvSource) -> Result<HostedMembership, EnvironmentError> {
    none_set(
        source,
        &[
            key::IDENTITY_ORGANIZATION_CLAIM,
            key::IDENTITY_ROLE_CLAIM,
            key::IDENTITY_MEMBERS,
            key::IDENTITY_FIRST_ADMIN,
            key::IDENTITY_USER_POOL_ID,
        ],
        "NESSA_IDENTITY_PROVIDER=workos follows the WorkOS event feed and does not read NESSA_IDENTITY_ORGANIZATION_CLAIM, NESSA_IDENTITY_ROLE_CLAIM, NESSA_IDENTITY_MEMBERS, NESSA_IDENTITY_FIRST_ADMIN or NESSA_IDENTITY_USER_POOL_ID",
    )?;
    let required = |variable: &'static str, message: &'static str| {
        read_optional(source, variable)?.ok_or(EnvironmentError::Backend(message))
    };
    Ok(HostedMembership::Feed(WorkosDirectorySettings {
        organization: required(
            key::IDENTITY_ORGANIZATION,
            "NESSA_IDENTITY_PROVIDER=workos needs NESSA_IDENTITY_ORGANIZATION",
        )?,
        api_url: read_optional(source, key::IDENTITY_API_URL)?
            .unwrap_or_else(|| DEFAULT_WORKOS_API.to_owned()),
        api_key: required(
            key::IDENTITY_API_KEY,
            "NESSA_IDENTITY_PROVIDER=workos needs NESSA_IDENTITY_API_KEY",
        )?,
        token_audience: required(
            key::IDENTITY_TOKEN_AUDIENCE,
            "NESSA_IDENTITY_PROVIDER=workos needs NESSA_IDENTITY_TOKEN_AUDIENCE",
        )?,
    }))
}

fn cognito(
    source: &impl EnvSource,
    issuer: &str,
    scopes: &[String],
    aws_endpoint: Option<&str>,
) -> Result<HostedMembership, EnvironmentError> {
    none_set(
        source,
        &[
            key::IDENTITY_ORGANIZATION_CLAIM,
            key::IDENTITY_ROLE_CLAIM,
            key::IDENTITY_MEMBERS,
            key::IDENTITY_FIRST_ADMIN,
            key::IDENTITY_API_KEY,
            key::IDENTITY_TOKEN_AUDIENCE,
        ],
        "NESSA_IDENTITY_PROVIDER=cognito follows the user pool's member list and does not read NESSA_IDENTITY_ORGANIZATION_CLAIM, NESSA_IDENTITY_ROLE_CLAIM, NESSA_IDENTITY_MEMBERS, NESSA_IDENTITY_FIRST_ADMIN, NESSA_IDENTITY_API_KEY or NESSA_IDENTITY_TOKEN_AUDIENCE",
    )?;
    if scopes.iter().any(|scope| scope == OFFLINE_ACCESS) {
        return refused(
            "NESSA_IDENTITY_PROVIDER=cognito does not support the offline_access scope",
        );
    }
    let Some(user_pool_id) = read_optional(source, key::IDENTITY_USER_POOL_ID)? else {
        return refused("NESSA_IDENTITY_PROVIDER=cognito needs NESSA_IDENTITY_USER_POOL_ID");
    };
    let Some(region) = pool_region(&user_pool_id) else {
        return refused(
            "NESSA_IDENTITY_USER_POOL_ID must be a Cognito user pool id: its region, an underscore and the pool's own letters and digits, as in us-west-2_AbCd12345",
        );
    };
    let explicit_api_url = read_optional(source, key::IDENTITY_API_URL)?;
    let api_url = match aws_endpoint {
        Some(endpoint) => {
            if explicit_api_url.is_some() {
                return refused(
                    "AWS_ENDPOINT_URL cannot be combined with NESSA_IDENTITY_API_URL under NESSA_IDENTITY_PROVIDER=cognito",
                );
            }
            if issuer != format!("{endpoint}/{user_pool_id}") {
                return refused(
                    "NESSA_IDENTITY_ISSUER must be the user pool's own issuer under AWS_ENDPOINT_URL: <AWS_ENDPOINT_URL>/<user pool id>",
                );
            }
            Some(endpoint.to_owned())
        }
        None => {
            if issuer != pool_issuer(region, &user_pool_id) {
                return refused(
                    "NESSA_IDENTITY_ISSUER must be the user pool's own issuer under NESSA_IDENTITY_PROVIDER=cognito: https://cognito-idp.<region>.amazonaws.com/<user pool id>",
                );
            }
            explicit_api_url
        }
    };
    Ok(HostedMembership::Listing(CognitoPool {
        organization: read_optional(source, key::IDENTITY_ORGANIZATION)?
            .unwrap_or_else(|| user_pool_id.clone()),
        region: region.to_owned(),
        api_url,
        user_pool_id,
    }))
}

pub(super) fn load(
    source: &impl EnvSource,
    aws_endpoint: Option<&str>,
) -> Result<Option<HostedIdentity>, EnvironmentError> {
    let Some(issuer) = read_optional(source, key::IDENTITY_ISSUER)? else {
        none_set(
            source,
            &EVERY_SETTING,
            "an identity setting is set without NESSA_IDENTITY_ISSUER",
        )?;
        return Ok(None);
    };
    let Some(client_id) = read_optional(source, key::IDENTITY_CLIENT_ID)? else {
        return refused("NESSA_IDENTITY_ISSUER needs NESSA_IDENTITY_CLIENT_ID");
    };
    let provider = read_optional(source, key::IDENTITY_PROVIDER)?;
    let (scopes, membership) = match provider.as_deref() {
        None | Some("oidc") => {
            let scopes = scopes(source, WITH_REFRESH)?;
            let membership = oidc(source, &client_id, &scopes)?;
            (scopes, membership)
        }
        Some("workos") => (scopes(source, WITH_REFRESH)?, workos(source)?),
        Some("cognito") => {
            let scopes = scopes(source, WITHOUT_REFRESH)?;
            let membership = cognito(source, &issuer, &scopes, aws_endpoint)?;
            (scopes, membership)
        }
        Some(_) => return refused("NESSA_IDENTITY_PROVIDER must be oidc, workos or cognito"),
    };
    Ok(Some(HostedIdentity {
        issuer,
        client_id,
        admin_role: read_optional(source, key::IDENTITY_ADMIN_ROLE)?
            .unwrap_or_else(|| DEFAULT_ADMIN_ROLE.to_owned()),
        scopes,
        membership,
    }))
}

#[cfg(test)]
#[path = "../../tests/env/hosted_identity.rs"]
mod tests;
