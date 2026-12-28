use std::{collections::HashSet, sync::Arc, time::Duration};

use nessa_auth::{
    adapters::listing::{ListedMember, MemberList},
    application::{
        hosted_people::{
            is_plain_subject, HostedPeopleError, InviteRequest, MemberManagement, ProviderInvite,
        },
        identity_verifier::{ExternalProfile, ExternalRole},
        ports::{AccessError, PortFuture},
    },
    domain::{NormalizedEmail, PersonName},
};
use nessa_aws::AwsCredentials;
use serde_json::{json, Value};

use crate::{
    answers::{created, page, PoolUser, Refusal, FORCE_CHANGE_PASSWORD},
    calls::{Calls, CALL_SPACING},
};

const PAGE_USERS: usize = 60;
const MAX_PAGES: usize = 50;
pub const MAX_POOL_USERS: usize = PAGE_USERS * MAX_PAGES;
pub const MAX_CALLS_PER_SECOND: u64 = 1000 / CALL_SPACING.as_millis() as u64;
pub const USER_LIST_QUOTA_PER_SECOND: u64 = 30;
const _: () = assert!(MAX_CALLS_PER_SECOND < USER_LIST_QUOTA_PER_SECOND);
const MAX_NAME_BYTES: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CognitoConfig {
    pub region: String,
    pub user_pool_id: String,
    pub issuer: String,
    pub admin_group: String,
    pub endpoint: Option<String>,
    pub call_timeout: Duration,
}

pub struct CognitoUsers {
    calls: Calls,
    taking_admin: tokio::sync::Mutex<()>,
    pool: String,
    issuer: String,
    admin_group: String,
}

fn plain(text: &str, also: &[u8], longest: usize) -> bool {
    !text.is_empty()
        && text.len() <= longest
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || also.contains(&byte))
}

fn quoted(value: &str) -> Option<&str> {
    (!value.contains(['"', '\\']) && !value.chars().any(char::is_control)).then_some(value)
}

fn refused(refusal: Refusal) -> HostedPeopleError {
    match refusal {
        Refusal::NoSuchUser => HostedPeopleError::NotFound,
        Refusal::UserExists | Refusal::WrongState => HostedPeopleError::Conflict,
        Refusal::Invalid => HostedPeopleError::Invalid,
        Refusal::Unavailable(_) => HostedPeopleError::Unavailable,
    }
}

fn after_a_change(refusal: Refusal) -> HostedPeopleError {
    match refused(refusal) {
        HostedPeopleError::Unavailable => {}
        error => tracing::warn!(?error, "the user pool refused the second half of a change"),
    }
    HostedPeopleError::Unavailable
}

fn too_many(what: &str) -> Refusal {
    Refusal::Unavailable(format!(
        "{what} did not end within {MAX_PAGES} pages of {PAGE_USERS}"
    ))
}

impl CognitoUsers {
    pub fn new(
        config: CognitoConfig,
        credentials: Arc<dyn AwsCredentials>,
    ) -> Result<Self, String> {
        if !plain(&config.region, b"-", 32) {
            return Err("the Cognito region is not a region name".to_owned());
        }
        if !plain(&config.user_pool_id, b"-_", 55) {
            return Err("the Cognito user pool id is not a pool id".to_owned());
        }
        if !plain(&config.admin_group, b"-_.+=,@", MAX_NAME_BYTES) {
            return Err("the Cognito admin group is not a group name".to_owned());
        }
        Ok(Self {
            calls: Calls::new(
                &config.region,
                config.endpoint.as_deref(),
                credentials,
                config.call_timeout,
            )?,
            taking_admin: tokio::sync::Mutex::new(()),
            pool: config.user_pool_id,
            issuer: config.issuer,
            admin_group: config.admin_group,
        })
    }

    async fn pages(
        &self,
        operation: &'static str,
        token_field: &'static str,
        mut ask: Value,
    ) -> Result<Vec<PoolUser>, Refusal> {
        let mut users = Vec::new();
        for _ in 0..MAX_PAGES {
            let read = page(&self.calls.call(operation, &ask).await?, operation)?;
            users.extend(read.users);
            if users.len() > MAX_POOL_USERS {
                return Err(too_many(operation));
            }
            let Some(next) = read.next else {
                return Ok(users);
            };
            ask[token_field] = Value::String(next);
        }
        Err(too_many(operation))
    }

    async fn users(&self, filter: Option<String>) -> Result<Vec<PoolUser>, Refusal> {
        let mut ask = json!({ "UserPoolId": self.pool, "Limit": PAGE_USERS });
        if let Some(filter) = filter {
            ask["Filter"] = Value::String(filter);
        }
        self.pages("ListUsers", "PaginationToken", ask).await
    }

    async fn admin_users(&self) -> Result<Vec<PoolUser>, Refusal> {
        let ask = json!({
            "UserPoolId": self.pool,
            "GroupName": self.admin_group,
            "Limit": PAGE_USERS,
        });
        self.pages("ListUsersInGroup", "NextToken", ask).await
    }

    async fn admins(&self) -> Result<HashSet<String>, Refusal> {
        Ok(self
            .admin_users()
            .await?
            .into_iter()
            .map(|user| user.subject)
            .collect())
    }

    async fn members(&self) -> Result<Vec<ListedMember>, Refusal> {
        let users = self.users(None).await?;
        let admins = self.admins().await?;
        Ok(users
            .into_iter()
            .filter(PoolUser::is_member)
            .map(|user| ListedMember {
                role: if admins.contains(&user.subject) {
                    ExternalRole::Admin
                } else {
                    ExternalRole::Member
                },
                profile: ExternalProfile {
                    display_name: user.name,
                    email: user.email.filter(|_| user.email_verified),
                },
                subject: user.subject,
            })
            .collect())
    }

    async fn by_subject(&self, subject: &str) -> Result<PoolUser, HostedPeopleError> {
        if !is_plain_subject(subject) {
            return Err(HostedPeopleError::NotFound);
        }
        let mut found = self
            .users(Some(format!("sub = \"{subject}\"")))
            .await
            .map_err(refused)?;
        found.retain(|user| user.subject == subject);
        match (found.pop(), found.is_empty()) {
            (Some(user), true) => Ok(user),
            (None, _) => Err(HostedPeopleError::NotFound),
            (Some(_), false) => Err(HostedPeopleError::Unavailable),
        }
    }

    async fn change(&self, operation: &'static str, username: &str) -> Result<(), Refusal> {
        let ask = json!({ "UserPoolId": self.pool, "Username": username });
        self.calls.call(operation, &ask).await.map(drop)
    }

    async fn group(&self, operation: &'static str, username: &str) -> Result<(), Refusal> {
        let ask = json!({
            "UserPoolId": self.pool,
            "Username": username,
            "GroupName": self.admin_group,
        });
        self.calls.call(operation, &ask).await.map(drop)
    }

    async fn give_role(&self, user: &PoolUser, role: ExternalRole) -> Result<(), Refusal> {
        let admin = self.admins().await?.contains(&user.subject);
        match (role, admin) {
            (ExternalRole::Admin, false) => self.group("AdminAddUserToGroup", &user.username).await,
            (ExternalRole::Member, true) => {
                self.group("AdminRemoveUserFromGroup", &user.username).await
            }
            (ExternalRole::Admin, true) | (ExternalRole::Member, false) => Ok(()),
        }
    }

    async fn create(&self, request: &InviteRequest, email: &str) -> Result<PoolUser, Refusal> {
        let mut attributes = vec![
            json!({ "Name": "email", "Value": email }),
            json!({ "Name": "email_verified", "Value": "true" }),
        ];
        if let Some(name) = &request.display_name {
            attributes.push(json!({ "Name": "name", "Value": name.as_str() }));
        }
        let ask = json!({
            "UserPoolId": self.pool,
            "Username": email,
            "UserAttributes": attributes,
            "DesiredDeliveryMediums": ["EMAIL"],
        });
        created(&self.calls.call("AdminCreateUser", &ask).await?)
    }

    async fn send_again(&self, user: &PoolUser) -> Result<(), HostedPeopleError> {
        if !user.enabled {
            self.change("AdminEnableUser", &user.username)
                .await
                .map_err(refused)?;
        }
        let ask = json!({
            "UserPoolId": self.pool,
            "Username": user.username,
            "MessageAction": "RESEND",
            "DesiredDeliveryMediums": ["EMAIL"],
        });
        let refusal: fn(Refusal) -> HostedPeopleError = if user.enabled {
            refused
        } else {
            after_a_change
        };
        let sent = self.calls.call("AdminCreateUser", &ask).await;
        sent.map(drop).map_err(refusal)
    }

    async fn invite_person(&self, request: &InviteRequest) -> Result<String, HostedPeopleError> {
        let email = quoted(request.email.as_str()).ok_or(HostedPeopleError::Invalid)?;
        let mut holding = self
            .users(Some(format!("email = \"{email}\"")))
            .await
            .map_err(refused)?;
        holding.retain(|user| {
            user.email
                .as_deref()
                .and_then(|held| NormalizedEmail::parse(held).ok())
                .is_some_and(|held| held == request.email)
        });
        let user = match (holding.pop(), holding.is_empty()) {
            (None, _) => self.create(request, email).await.map_err(refused)?,
            (Some(user), true) if user.is_invited() => {
                self.send_again(&user).await?;
                user
            }
            (Some(_), _) => return Err(HostedPeopleError::Conflict),
        };
        if !is_plain_subject(&user.subject) {
            return Err(HostedPeopleError::Unavailable);
        }
        self.give_role(&user, request.role)
            .await
            .map_err(after_a_change)?;
        Ok(user.subject)
    }

    async fn waiting(&self) -> Result<Vec<ProviderInvite>, HostedPeopleError> {
        let filter = format!("cognito:user_status = \"{FORCE_CHANGE_PASSWORD}\"");
        let users = self.users(Some(filter)).await.map_err(refused)?;
        let admins = self.admins().await.map_err(refused)?;
        Ok(users
            .into_iter()
            .filter(|user| user.enabled && user.is_invited())
            .filter_map(|user| {
                Some(ProviderInvite {
                    email: NormalizedEmail::parse(user.email.as_deref()?).ok()?,
                    role: if admins.contains(&user.subject) {
                        ExternalRole::Admin
                    } else {
                        ExternalRole::Member
                    },
                    display_name: user.name.and_then(|name| PersonName::new(name).ok()),
                    at: user.created,
                    subject: user.subject,
                })
            })
            .collect())
    }

    async fn withdraw_invite(&self, subject: &str) -> Result<(), HostedPeopleError> {
        let user = self.by_subject(subject).await?;
        if !user.is_invited() {
            return Err(HostedPeopleError::NotFound);
        }
        match self.change("AdminDisableUser", &user.username).await {
            Ok(()) => {}
            Err(Refusal::NoSuchUser) => return Ok(()),
            Err(other) => return Err(refused(other)),
        }
        let held = match self.by_subject(subject).await {
            Ok(held) => held,
            Err(HostedPeopleError::NotFound) => return Ok(()),
            Err(_) => return Err(HostedPeopleError::Unavailable),
        };
        if !held.is_invited() {
            self.change("AdminEnableUser", &held.username)
                .await
                .map_err(after_a_change)?;
            return Err(HostedPeopleError::Conflict);
        }
        match self.change("AdminDeleteUser", &held.username).await {
            Ok(()) | Err(Refusal::NoSuchUser) => Ok(()),
            Err(other) => Err(after_a_change(other)),
        }
    }

    async fn another_admin_stays(&self, subject: &str) -> Result<(), HostedPeopleError> {
        let admins: Vec<PoolUser> = self
            .admin_users()
            .await
            .map_err(refused)?
            .into_iter()
            .filter(PoolUser::is_member)
            .collect();
        let is_admin = admins.iter().any(|admin| admin.subject == subject);
        let another = admins.iter().any(|admin| admin.subject != subject);
        if is_admin && !another {
            Err(HostedPeopleError::LastAdmin)
        } else {
            Ok(())
        }
    }

    async fn remove_person(&self, subject: &str) -> Result<(), HostedPeopleError> {
        let user = self.by_subject(subject).await?;
        let _one_at_a_time = self.taking_admin.lock().await;
        self.another_admin_stays(subject).await?;
        self.change("AdminDisableUser", &user.username)
            .await
            .map_err(refused)?;
        self.change("AdminUserGlobalSignOut", &user.username)
            .await
            .map_err(after_a_change)
    }

    async fn restore_person(
        &self,
        subject: &str,
        role: ExternalRole,
    ) -> Result<(), HostedPeopleError> {
        let user = self.by_subject(subject).await?;
        if user.enabled {
            return Err(HostedPeopleError::Conflict);
        }
        self.give_role(&user, role).await.map_err(refused)?;
        self.change("AdminEnableUser", &user.username)
            .await
            .map_err(after_a_change)
    }

    async fn change_role(
        &self,
        subject: &str,
        role: ExternalRole,
    ) -> Result<(), HostedPeopleError> {
        let user = self.by_subject(subject).await?;
        if !user.enabled {
            return Err(HostedPeopleError::Conflict);
        }
        let _one_at_a_time = self.taking_admin.lock().await;
        if role == ExternalRole::Member {
            self.another_admin_stays(subject).await?;
        }
        self.give_role(&user, role).await.map_err(refused)
    }
}

impl MemberList for CognitoUsers {
    fn list<'a>(&'a self, _organization: &'a str, _now: u64) -> PortFuture<'a, Vec<ListedMember>> {
        Box::pin(async move { self.members().await.map_err(|_| AccessError::Unavailable) })
    }

    fn issuer(&self) -> &str {
        &self.issuer
    }
}

impl MemberManagement for CognitoUsers {
    fn issuer(&self) -> &str {
        &self.issuer
    }

    fn invite<'a>(
        &'a self,
        request: &'a InviteRequest,
    ) -> PortFuture<'a, String, HostedPeopleError> {
        Box::pin(self.invite_person(request))
    }

    fn invited(&self) -> PortFuture<'_, Vec<ProviderInvite>, HostedPeopleError> {
        Box::pin(self.waiting())
    }

    fn withdraw<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(self.withdraw_invite(subject))
    }

    fn remove<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(self.remove_person(subject))
    }

    fn restore<'a>(
        &'a self,
        subject: &'a str,
        role: ExternalRole,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(self.restore_person(subject, role))
    }

    fn set_role<'a>(
        &'a self,
        subject: &'a str,
        role: ExternalRole,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(self.change_role(subject, role))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_idp_005_the_list_rate_stays_under_the_user_list_quota() {
        assert_eq!(MAX_CALLS_PER_SECOND, 20);
        assert_eq!(USER_LIST_QUOTA_PER_SECOND, 30);
        assert_eq!(MAX_POOL_USERS, 3000);
    }

    #[test]
    fn spec_idp_005_a_filter_value_never_closes_its_quotes() {
        assert_eq!(quoted("ada@example.com"), Some("ada@example.com"));
        for unsafe_value in ["a\"b@example.com", "a\\b@example.com", "a\nb@example.com"] {
            assert_eq!(quoted(unsafe_value), None, "{unsafe_value:?}");
        }
    }
}
