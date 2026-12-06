use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;

use crate::application::{ProviderDay, ProviderUsageReport, ReportAccess, ReportError};
use crate::domain::UtcDay;

pub struct ProviderReports {
    pub anthropic: Arc<dyn ProviderUsageReport>,
    pub openai: Arc<dyn ProviderUsageReport>,
}

#[async_trait]
impl ProviderUsageReport for ProviderReports {
    async fn day(
        &self,
        access: &ReportAccess,
        day: UtcDay,
    ) -> Result<Option<ProviderDay>, ReportError> {
        match access.provider {
            EgressProvider::Anthropic => self.anthropic.day(access, day).await,
            EgressProvider::Openai => self.openai.day(access, day).await,
        }
    }
}
