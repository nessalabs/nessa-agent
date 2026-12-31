use super::{lent_beside, lent_everywhere};
use crate::conversation::application::{
    ConversationError, ConversationFuture, KeptCompanion, LendsEverywhere, LentToolNames,
};
use nessa_app_package::LentToolPolicyEvaluator;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{AudienceId, OrganizationId, PrincipalId};
use nessa_installed_apps::application::{AppsCaller, InstalledApps};
use std::sync::Arc;

pub struct LentNames {
    pub apps: Arc<InstalledApps>,
    pub organization: OrganizationId,
    pub audience: AudienceId,
    pub clock: Arc<dyn Clock>,
    pub policy: Arc<dyn LentToolPolicyEvaluator>,
    pub command: String,
}

fn unavailable<E>(_: E) -> ConversationError {
    ConversationError::Unavailable
}

impl LentNames {
    async fn lenders(
        &self,
        organization: &OrganizationId,
    ) -> Result<Vec<LendsEverywhere>, ConversationError> {
        if organization != &self.organization {
            return Ok(Vec::new());
        }
        let apps = self.apps.lend_everywhere().await.map_err(unavailable)?;
        let Some(credentials) = self.apps.credentials().filter(|_| !apps.is_empty()) else {
            return Ok(Vec::new());
        };
        let person = credentials.person().map_err(unavailable)?;
        let acts_for = PrincipalId::new(&person).map_err(unavailable)?;
        let owner = AppsCaller {
            organization_id: organization.as_str().to_owned(),
            principal_id: person,
            credential_id: String::new(),
            audience_id: self.audience.as_str().to_owned(),
        };
        let now = self.clock.unix_seconds();
        let mut lending = Vec::with_capacity(apps.len());
        for app in apps {
            let principal = credentials.principal(&owner, &app).map_err(unavailable)?;
            let principal = PrincipalId::new(principal).map_err(unavailable)?;
            let sessions = credentials.sessions();
            let signed_in = sessions.live_app(organization, &principal, now).await;
            if signed_in.map_err(unavailable)?.is_none() {
                continue;
            }
            lending.push(LendsEverywhere {
                app,
                principal,
                acts_for: acts_for.clone(),
                organization: organization.clone(),
            });
        }
        Ok(lending)
    }
}

impl LentToolNames for LentNames {
    fn command(&self) -> &str {
        &self.command
    }

    fn everywhere<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> ConversationFuture<'a, Vec<LendsEverywhere>> {
        Box::pin(self.lenders(organization))
    }

    fn names<'a>(
        &'a self,
        standing: &'a [KeptCompanion],
        everywhere: &'a [LendsEverywhere],
    ) -> ConversationFuture<'a, Vec<String>> {
        Box::pin(async move {
            let (apps, policy) = (&self.apps, self.policy.as_ref());
            let beside = lent_beside(apps, policy, standing.to_vec());
            let mut lent = beside.await.map_err(unavailable)?;
            let everywhere = lent_everywhere(apps, policy, everywhere.to_vec());
            lent.extend(everywhere.await.map_err(unavailable)?);
            Ok(lent.into_iter().map(|one| one.name).collect())
        })
    }
}
