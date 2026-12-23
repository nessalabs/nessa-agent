use std::sync::Arc;

use async_trait::async_trait;
use nessa_app_package::{
    read_record_value, AppRecord as HeldRecord, RecordKey, RecordPrefix, RecordWriter,
};
use nessa_contract_work::methods::{RecordDelete, RecordList, RecordRead, RecordWrite};
use nessa_contract_work::methods::{
    RecordDeleteError, RecordListError, RecordReadError, RecordWriteError,
};
use nessa_contract_work::shapes::{
    AppRecord, AppRecordConflict, AppRecordCursor, AppRecordDeleteParams, AppRecordDeleteResult,
    AppRecordListParams, AppRecordListResult, AppRecordReadParams, AppRecordReadResult,
    AppRecordWriteParams, AppRecordWriteResult,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_installed_apps::application::{caller_of, AppsError, InstalledApps};
use nessa_installed_apps::record::{Cursor, Expected};
use nessa_installed_apps::records::RecordsError;
use nessa_product_values::SharedRefusal;
use nessa_types::app_identity::ExtensionAppId;

pub struct RecordsArea {
    pub apps: Option<Arc<InstalledApps>>,
}

impl RecordsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<RecordList, _>(&area)
            .on::<RecordRead, _>(&area)
            .on::<RecordWrite, _>(&area)
            .on::<RecordDelete, _>(&area)
    }

    fn open(&self, caller: &Caller) -> Result<(&InstalledApps, ExtensionAppId), SharedRefusal> {
        let app = match caller.admitted_as() {
            AdmittedAs::App { app, .. } => app.clone(),
            AdmittedAs::Owner
            | AdmittedAs::Grant { .. }
            | AdmittedAs::Share { .. }
            | AdmittedAs::Visitor { .. } => return Err(SharedRefusal::NotAllowed),
        };
        let apps = self.apps.as_deref().ok_or(SharedRefusal::NotSupported)?;
        Ok((apps, app))
    }
}

fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn key<E>(key: String) -> Result<RecordKey, Refused<E>> {
    RecordKey::new(key).map_err(|_| malformed())
}

enum Why {
    TooLarge,
    Full,
    Conflict(AppRecordConflict),
    NotInstalled,
    Unrecorded,
    Unavailable,
}

fn why(error: RecordsError) -> Why {
    match error {
        RecordsError::TooLarge => Why::TooLarge,
        RecordsError::Full => Why::Full,
        RecordsError::Conflict { held } => Why::Conflict(AppRecordConflict {
            revision: held.unwrap_or(0),
        }),
        RecordsError::Apps(error) => match error {
            AppsError::NotInstalled => Why::NotInstalled,
            AppsError::AuditUnavailable => Why::Unrecorded,
            AppsError::StorageUnavailable
            | AppsError::PackageInvalid
            | AppsError::PackageTooLarge
            | AppsError::ReviewStale
            | AppsError::AlreadyInstalled
            | AppsError::LimitReached
            | AppsError::RequestsNothing
            | AppsError::CredentialConflict
            | AppsError::CredentialsUnavailable
            | AppsError::ConversationsUnavailable
            | AppsError::Blocked
            | AppsError::TeamRulesFull
            | AppsError::SourceMissing
            | AppsError::RequestConflict
            | AppsError::PermissionNotRequested => Why::Unavailable,
        },
    }
}

#[async_trait]
impl Handle<RecordList> for RecordsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppRecordListParams,
    ) -> Result<AppRecordListResult, Refused<RecordListError>> {
        let (apps, app) = self.open(caller).map_err(Refused::Shared)?;
        let prefix =
            RecordPrefix::new(params.prefix.unwrap_or_default()).map_err(|_| malformed())?;
        let after = params.after.map(|cursor| Cursor {
            revision: cursor.revision,
            deletions: cursor.deletions,
        });
        let page = apps.records(app, prefix, after).await.map_err(|error| {
            Refused::Because(match why(error) {
                Why::NotInstalled => RecordListError::AppNotInstalled,
                Why::TooLarge
                | Why::Full
                | Why::Conflict(_)
                | Why::Unrecorded
                | Why::Unavailable => RecordListError::AppsStorageUnavailable,
            })
        })?;
        Ok(AppRecordListResult {
            records: page.records.into_iter().map(shown).collect(),
            cursor: AppRecordCursor {
                revision: page.cursor.revision,
                deletions: page.cursor.deletions,
            },
            more: page.more,
            restarted: page.restarted,
        })
    }
}

#[async_trait]
impl Handle<RecordRead> for RecordsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppRecordReadParams,
    ) -> Result<AppRecordReadResult, Refused<RecordReadError>> {
        let (apps, app) = self.open(caller).map_err(Refused::Shared)?;
        let record = apps
            .record_at(app, key(params.key)?)
            .await
            .map_err(|error| match why(error) {
                Why::TooLarge
                | Why::Full
                | Why::Conflict(_)
                | Why::NotInstalled
                | Why::Unrecorded
                | Why::Unavailable => Refused::Because(RecordReadError::AppsStorageUnavailable),
            })?;
        Ok(AppRecordReadResult {
            record: record.map(shown),
        })
    }
}

#[async_trait]
impl Handle<RecordWrite> for RecordsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppRecordWriteParams,
    ) -> Result<AppRecordWriteResult, Refused<RecordWriteError>> {
        let (apps, app) = self.open(caller).map_err(Refused::Shared)?;
        let key = key(params.key)?;
        let value = read_record_value(params.json).map_err(|_| malformed())?;
        let expected = Expected::if_revision(params.if_revision);
        let revision = apps
            .write_record(app, key, value, expected, RecordWriter::App)
            .await
            .map_err(|error| match why(error) {
                Why::TooLarge => malformed(),
                Why::Full => Refused::Because(RecordWriteError::AppRecordsFull),
                Why::Conflict(held) => Refused::Because(RecordWriteError::AppRecordConflict(held)),
                Why::NotInstalled => Refused::Because(RecordWriteError::AppNotInstalled),
                Why::Unrecorded | Why::Unavailable => {
                    Refused::Unknown(RecordWriteError::AppsStorageUnavailable)
                }
            })?;
        Ok(AppRecordWriteResult { revision })
    }
}

#[async_trait]
impl Handle<RecordDelete> for RecordsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppRecordDeleteParams,
    ) -> Result<AppRecordDeleteResult, Refused<RecordDeleteError>> {
        let (apps, app) = self.open(caller).map_err(Refused::Shared)?;
        let deleted = apps
            .delete_record(
                caller_of(caller.session()),
                caller.frame().to_owned(),
                app,
                key(params.key)?,
                Expected::if_revision(params.if_revision),
            )
            .await
            .map_err(|error| match why(error) {
                Why::Conflict(held) => Refused::Because(RecordDeleteError::AppRecordConflict(held)),
                Why::NotInstalled => Refused::Because(RecordDeleteError::AppNotInstalled),
                Why::Unrecorded => Refused::Unknown(RecordDeleteError::AppsAuditUnavailable),
                Why::TooLarge | Why::Full | Why::Unavailable => {
                    Refused::Unknown(RecordDeleteError::AppsStorageUnavailable)
                }
            })?;
        Ok(AppRecordDeleteResult { deleted })
    }
}

fn shown(record: HeldRecord) -> AppRecord {
    AppRecord {
        key: record.key,
        json: record.json,
        revision: record.revision,
        conversation_id: match record.writer {
            RecordWriter::App => None,
            RecordWriter::Agent { chat } => Some(chat),
        },
    }
}
