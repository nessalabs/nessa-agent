use std::collections::BTreeMap;
use std::sync::Mutex;

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;

use crate::application::{ProviderDay, ProviderUsageReport, ReportAccess, ReportError};
use crate::domain::{CostMicros, UtcDay};

#[derive(Default)]
pub struct FakeUsageReport {
    days: Mutex<BTreeMap<(EgressProvider, String, UtcDay), Result<CostMicros, ReportError>>>,
    asked: Mutex<Vec<(EgressProvider, String, UtcDay)>>,
}

impl FakeUsageReport {
    pub fn set(
        &self,
        provider: EgressProvider,
        scope: &str,
        day: UtcDay,
        answer: Result<CostMicros, ReportError>,
    ) {
        self.days
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert((provider, scope.to_owned(), day), answer);
    }

    pub fn asked(&self) -> Vec<(EgressProvider, String, UtcDay)> {
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

#[async_trait]
impl ProviderUsageReport for FakeUsageReport {
    async fn day(
        &self,
        access: &ReportAccess,
        day: UtcDay,
    ) -> Result<Option<ProviderDay>, ReportError> {
        let key = (access.provider, access.scope.clone(), day);
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(key.clone());
        match self
            .days
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&key)
        {
            None => Ok(None),
            Some(Ok(cost)) => Ok(Some(ProviderDay { cost: *cost })),
            Some(Err(error)) => Err(error.clone()),
        }
    }
}
