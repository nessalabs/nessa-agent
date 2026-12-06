//! WorkOS as a hosted gateway's identity provider: OIDC settings for AuthKit,
//! and the directory feed read from the Events API.
//!
//! Membership facts are `organization_membership.created`, `.updated` and
//! `.deleted` events. An `active` membership is a member with the role whose
//! slug is the admin slug, or a member; `inactive` (deactivated), `pending`
//! (invited) and deleted are removed. The fact's subject is the membership's
//! `user_id`, the same `user_…` id AuthKit puts in the token's `sub`.
//!
//! Cursors are the provider's event ids. A resync stores `since:<time>`, the
//! moment before the member list was read, and the next read starts there
//! with `range_start`. The API keeps 90 days of events; a request whose
//! `after` it refuses is answered `CursorExpired`, and the leader resyncs.
#[cfg(test)]
mod tests;

use super::oidc::{default_name_claims, EmailTrust, OidcSettings, Tenancy};
use crate::adapters::provider_json;
use crate::application::directory_feed::{
    DirectoryFact, DirectoryFeed, DirectoryMember, DirectoryRead, DirectorySnapshot, FeedCursor,
    MembershipChange, SnapshotKind,
};
use crate::application::identity_verifier::{ExternalProfile, ExternalRole, PresentedToken};
use crate::application::ports::{AccessError, PortFuture};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

const EVENTS: &str =
    "organization_membership.created,organization_membership.updated,organization_membership.deleted";
const SINCE: &str = "since:";
/// Pages of one snapshot; 100 members each.
const MAX_PAGES: usize = 1_000;

/// One answer from the WorkOS API.
pub struct ApiAnswer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// GET a path (with query) on the WorkOS API. Composition supplies it and
/// adds the API key; this crate never sees the key and opens no socket.
pub trait WorkosApi: Send + Sync {
    fn get<'a>(&'a self, path_and_query: &'a str) -> PortFuture<'a, ApiAnswer>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkosSettings {
    /// The AuthKit domain, exactly as the tokens' `iss`.
    pub issuer: String,
    pub client_id: String,
    /// The `aud` AuthKit puts in this application's access tokens: the
    /// environment's client id, or the resource the application asks for.
    pub token_audience: String,
    /// The organization deployment's id, published to clients.
    pub audience: String,
    /// The WorkOS organization (`org_…`) this deployment serves.
    pub organization: String,
    /// The role slug that means admin.
    pub admin_role: String,
    pub scopes: Vec<String>,
}

impl WorkosSettings {
    /// OIDC settings for AuthKit. AuthKit names the organization (`org_id`)
    /// only in its access token; its ID token carries identity alone. So
    /// clients present the access token, whose `aud` is the environment or
    /// resource and whose `client_id` is this application, and sign-in asks
    /// for this organization. The role comes from the feed.
    pub fn oidc(&self) -> OidcSettings {
        OidcSettings {
            issuer: self.issuer.clone(),
            client_id: self.client_id.clone(),
            token_audience: self.token_audience.clone(),
            audience: self.audience.clone(),
            tenancy: Tenancy::Claim {
                name: "org_id".into(),
                value: self.organization.clone(),
            },
            role_claim: Some("role".into()),
            admin_role: self.admin_role.clone(),
            name_claims: default_name_claims(),
            email_trust: EmailTrust::Claim,
            scopes: self.scopes.clone(),
            authorize_parameters: vec![("organization_id".into(), self.organization.clone())],
            presented_token: PresentedToken::AccessToken,
        }
    }
}

pub struct WorkosDirectory {
    settings: WorkosSettings,
    api: Arc<dyn WorkosApi>,
}

impl WorkosDirectory {
    pub fn new(settings: WorkosSettings, api: Arc<dyn WorkosApi>) -> Self {
        Self { settings, api }
    }

    fn role(&self, membership: &Value) -> ExternalRole {
        let slug = membership
            .get("role")
            .and_then(|role| role.get("slug"))
            .and_then(Value::as_str);
        if slug == Some(self.settings.admin_role.as_str()) {
            ExternalRole::Admin
        } else {
            ExternalRole::Member
        }
    }

    /// One event as a fact, or `None` for an event this feed does not use.
    fn fact(&self, event: &Value) -> Result<Option<DirectoryFact>, AccessError> {
        let kind = event
            .get("event")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !EVENTS.split(',').any(|wanted| wanted == kind) {
            return Ok(None);
        }
        let id = event
            .get("id")
            .and_then(Value::as_str)
            .ok_or(AccessError::Unavailable)?;
        let cursor = FeedCursor::new(id)?;
        let Some(data) = event.get("data") else {
            return Err(AccessError::Unavailable);
        };
        let text = |name: &str| data.get(name).and_then(Value::as_str).map(str::to_owned);
        let (Some(subject), Some(organization)) = (text("user_id"), text("organization_id")) else {
            return Err(AccessError::Unavailable);
        };
        let change = match kind {
            "organization_membership.deleted" => MembershipChange::Removed,
            "organization_membership.created" | "organization_membership.updated" => {
                match data.get("status").and_then(Value::as_str) {
                    Some("active") => MembershipChange::Active(self.role(data)),
                    _ => MembershipChange::Removed,
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(DirectoryFact {
            issuer: self.settings.issuer.clone(),
            subject,
            organization,
            change,
            profile: ExternalProfile::default(),
            cursor,
        }))
    }

    async fn profile_of(&self, user: &str) -> Result<ExternalProfile, AccessError> {
        match self
            .json(&format!("/user_management/users/{}", encode(user)))
            .await?
        {
            Ok(user) => Ok(profile(&user)),
            Err(404) => Ok(ExternalProfile::default()),
            Err(_) => Err(AccessError::Unavailable),
        }
    }

    async fn profiles(
        &self,
        organization: &str,
    ) -> Result<HashMap<String, ExternalProfile>, AccessError> {
        let mut profiles = HashMap::new();
        let mut after: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut path = format!(
                "/user_management/users?organization_id={}&limit=100&order=asc",
                encode(organization)
            );
            if let Some(after) = &after {
                path.push_str(&format!("&after={}", encode(after)));
            }
            let page = self
                .json(&path)
                .await?
                .map_err(|_| AccessError::Unavailable)?;
            for user in page
                .get("data")
                .and_then(Value::as_array)
                .ok_or(AccessError::Unavailable)?
            {
                let id = user
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or(AccessError::Unavailable)?;
                profiles.insert(id.to_owned(), profile(user));
            }
            after = next_page(&page);
            if after.is_none() {
                return Ok(profiles);
            }
        }
        Err(AccessError::Unavailable)
    }
}

fn next_page(page: &Value) -> Option<String> {
    page.get("list_metadata")
        .and_then(|meta| meta.get("after"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn profile(user: &Value) -> ExternalProfile {
    let text = |name: &str| {
        user.get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
    };
    let name = [text("first_name"), text("last_name")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let verified = user.get("email_verified").and_then(Value::as_bool) == Some(true);
    ExternalProfile {
        display_name: (!name.is_empty()).then_some(name),
        email: text("email").filter(|_| verified).map(str::to_owned),
    }
}

impl WorkosDirectory {
    async fn json(&self, path: &str) -> Result<Result<Value, u16>, AccessError> {
        let answer = self.api.get(path).await?;
        if !(200..300).contains(&answer.status) {
            return Ok(Err(answer.status));
        }
        provider_json::decode(&answer.body)
            .map(Ok)
            .ok_or(AccessError::Unavailable)
    }
}

/// Percent-encode a query value (RFC 3986 unreserved characters pass).
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// Unix seconds as ISO 8601 UTC with `Z`, as `range_start` needs.
fn iso8601(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

impl DirectoryFeed for WorkosDirectory {
    fn read<'a>(&'a self, after: Option<&'a FeedCursor>) -> PortFuture<'a, DirectoryRead> {
        Box::pin(async move {
            let Some(after) = after.filter(|after| !after.is_listing()) else {
                return Ok(DirectoryRead::CursorExpired);
            };
            let position = match after.as_str().strip_prefix(SINCE) {
                Some(since) => format!("range_start={}", encode(since)),
                None => format!("after={}", encode(after.as_str())),
            };
            let path = format!(
                "/events?events={}&organization_id={}&limit=100&{position}",
                encode(EVENTS),
                encode(&self.settings.organization)
            );
            let page = match self.json(&path).await? {
                Ok(page) => page,
                Err(400 | 404 | 422) => return Ok(DirectoryRead::CursorExpired),
                Err(_) => return Err(AccessError::Unavailable),
            };
            let events = page
                .get("data")
                .and_then(Value::as_array)
                .ok_or(AccessError::Unavailable)?;
            let mut facts = Vec::with_capacity(events.len());
            for event in events {
                if let Some(fact) = self.fact(event)? {
                    facts.push(fact);
                }
            }
            let mut read: HashMap<String, ExternalProfile> = HashMap::new();
            for fact in &mut facts {
                if !matches!(fact.change, MembershipChange::Active(_)) {
                    continue;
                }
                if !read.contains_key(&fact.subject) {
                    let profile = self.profile_of(&fact.subject).await?;
                    read.insert(fact.subject.clone(), profile);
                }
                fact.profile = read[&fact.subject].clone();
            }
            Ok(DirectoryRead::Facts(facts))
        })
    }

    fn snapshot<'a>(
        &'a self,
        organization: &'a str,
        now: u64,
    ) -> PortFuture<'a, DirectorySnapshot> {
        Box::pin(async move {
            let mut members = Vec::new();
            let mut after: Option<String> = None;
            for _ in 0..MAX_PAGES {
                let mut path = format!(
                    "/user_management/organization_memberships?organization_id={}&statuses=active&limit=100&order=asc",
                    encode(organization)
                );
                if let Some(after) = &after {
                    path.push_str(&format!("&after={}", encode(after)));
                }
                let page = self
                    .json(&path)
                    .await?
                    .map_err(|_| AccessError::Unavailable)?;
                for membership in page
                    .get("data")
                    .and_then(Value::as_array)
                    .ok_or(AccessError::Unavailable)?
                {
                    if membership.get("status").and_then(Value::as_str) != Some("active") {
                        continue;
                    }
                    let user = membership
                        .get("user_id")
                        .and_then(Value::as_str)
                        .ok_or(AccessError::Unavailable)?;
                    members.push(DirectoryMember {
                        subject: user.to_owned(),
                        role: self.role(membership),
                        profile: ExternalProfile::default(),
                    });
                }
                after = next_page(&page);
                if after.is_none() {
                    let mut profiles = self.profiles(organization).await?;
                    for member in &mut members {
                        if let Some(profile) = profiles.remove(&member.subject) {
                            member.profile = profile;
                        }
                    }
                    return Ok(DirectorySnapshot {
                        issuer: self.settings.issuer.clone(),
                        organization: organization.to_owned(),
                        kind: SnapshotKind::Resync,
                        members,
                        cursor: Some(FeedCursor::new(format!("{SINCE}{}", iso8601(now)))?),
                        taken_at: now,
                    });
                }
            }
            Err(AccessError::Unavailable)
        })
    }
}
