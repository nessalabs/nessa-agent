use std::io;
use std::path::PathBuf;

use async_trait::async_trait;
use nessa_agent_launch::protocol::PayerKind;
use nessa_agent_launch::spec::EgressProvider;
use serde::Deserialize;
use zeroize::Zeroizing;

use crate::application::{
    EgressStoreError, ProviderKey, ReportAccess, ReportAccount, ReportAccounts,
};

const MAX_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReportSchedule {
    pub final_after_ms: Option<u64>,
    pub every_ms: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    #[serde(default)]
    final_after_ms: Option<u64>,
    #[serde(default)]
    every_ms: Option<u64>,
    accounts: Vec<WrittenAccount>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WrittenAccount {
    payer_kind: PayerKind,
    payer_group: String,
    provider: EgressProvider,
    admin_key: String,
    #[serde(default)]
    scope: String,
}

pub struct ReportFile {
    pub schedule: ReportSchedule,
    pub accounts: Vec<ReportAccount>,
}

pub struct FileReportAccounts {
    path: PathBuf,
}

impl FileReportAccounts {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub async fn read(&self) -> Result<Option<ReportFile>, EgressStoreError> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || {
            let unavailable = |error: io::Error| EgressStoreError::Unavailable(error.to_string());
            let size = match std::fs::metadata(&path) {
                Ok(found) => found.len(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(unavailable(error)),
            };
            if size > MAX_FILE_BYTES {
                return Err(EgressStoreError::Corrupt("the report accounts file".into()));
            }
            let text = Zeroizing::new(std::fs::read(&path).map_err(unavailable)?);
            let written: Written = serde_json::from_slice(&text)
                .map_err(|_| EgressStoreError::Corrupt("the report accounts file".into()))?;
            let mut accounts = Vec::new();
            for account in written.accounts {
                if account.payer_group.is_empty() || account.admin_key.is_empty() {
                    return Err(EgressStoreError::Corrupt("the report accounts file".into()));
                }
                let shared = accounts.iter().any(|earlier: &ReportAccount| {
                    let payer = earlier.payer_kind == account.payer_kind
                        && earlier.payer_group == account.payer_group
                        && earlier.access.provider == account.provider;
                    let whole = account.provider == EgressProvider::Openai
                        && (earlier.access.scope.is_empty() || account.scope.is_empty());
                    let scope = earlier.access.scope == account.scope;
                    let key = earlier.access.key.expose() == account.admin_key;
                    let source = earlier.access.provider == account.provider
                        && ((scope && !account.scope.is_empty()) || (key && (scope || whole)));
                    payer || source
                });
                if shared {
                    return Err(EgressStoreError::Corrupt("the report accounts file".into()));
                }
                accounts.push(ReportAccount {
                    payer_kind: account.payer_kind,
                    payer_group: account.payer_group,
                    access: ReportAccess {
                        provider: account.provider,
                        key: ProviderKey::new(account.admin_key),
                        scope: account.scope,
                    },
                });
            }
            Ok(Some(ReportFile {
                schedule: ReportSchedule {
                    final_after_ms: written.final_after_ms,
                    every_ms: written.every_ms,
                },
                accounts,
            }))
        })
        .await
        .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?
    }
}

#[async_trait]
impl ReportAccounts for FileReportAccounts {
    async fn accounts(&self) -> Result<Vec<ReportAccount>, EgressStoreError> {
        Ok(self
            .read()
            .await?
            .map_or_else(Vec::new, |file| file.accounts))
    }
}
