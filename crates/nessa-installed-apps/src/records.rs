use nessa_app_package::{
    AppRecord, LentTool, RecordKey, RecordPage, RecordPrefix, RecordValue, RecordWriter, ViewPlace,
};
use nessa_apps_core::record::{Cursor, Expected, RecordRefusal};
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;
use tokio::sync::watch;
use uuid::Uuid;

use super::application::{
    reason, requested_of, store_error, AppPermissions, AppStore, AppsCaller, AppsError, AppsEvent,
    InstalledApps, StoreRefusal,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsRefusal {
    Store(StoreRefusal),
    Record(RecordRefusal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsError {
    Conflict { held: Option<u64> },
    TooLarge,
    Full,
    Apps(AppsError),
}

impl From<AppsError> for RecordsError {
    fn from(error: AppsError) -> Self {
        Self::Apps(error)
    }
}

impl From<RecordsRefusal> for RecordsError {
    fn from(refusal: RecordsRefusal) -> Self {
        match refusal {
            RecordsRefusal::Store(refusal) => Self::Apps(store_error(refusal)),
            RecordsRefusal::Record(RecordRefusal::Conflict { held }) => Self::Conflict { held },
            RecordsRefusal::Record(RecordRefusal::TooLarge) => Self::TooLarge,
            RecordsRefusal::Record(RecordRefusal::Full) => Self::Full,
            RecordsRefusal::Record(RecordRefusal::Exhausted) => {
                Self::Apps(AppsError::StorageUnavailable)
            }
        }
    }
}

pub trait AppRecords {
    fn records(
        &mut self,
        app: &ExtensionAppId,
        prefix: &RecordPrefix,
        after: Option<Cursor>,
    ) -> Result<RecordPage, RecordsRefusal>;
    fn record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
    ) -> Result<Option<AppRecord>, RecordsRefusal>;
    fn write_record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
        value: &RecordValue,
        expected: Expected,
        writer: &RecordWriter,
    ) -> Result<u64, RecordsRefusal>;
    fn delete_record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
        expected: Expected,
    ) -> Result<Option<u64>, RecordsRefusal>;
}

fn delete_reason(error: RecordsError) -> &'static str {
    match error {
        RecordsError::Conflict { .. } => "conflict",
        RecordsError::TooLarge | RecordsError::Full => "refused",
        RecordsError::Apps(error) => reason(error),
    }
}

impl InstalledApps {
    pub async fn holds(&self, app: &ExtensionAppId) -> Result<Vec<PluginRight>, AppsError> {
        match self.admits(app).await {
            Ok(()) => {}
            Err(AppsError::NotInstalled | AppsError::Blocked) => return Ok(Vec::new()),
            Err(error) => return Err(error),
        }
        let held = app.clone();
        let (manifest, setup) = self
            .with_store(move |store| Ok((store.manifest(&held)?, store.setup(&held)?)))
            .await?
            .map_err(store_error)?;
        let Some(manifest) = manifest else {
            return Ok(Vec::new());
        };
        let turned_off = setup.map(|setup| setup.turned_off).unwrap_or_default();
        Ok(AppPermissions::stored(requested_of(&manifest), &turned_off).on())
    }

    pub async fn stand_beside_chats(
        &self,
        views: &[(ExtensionAppId, String)],
    ) -> Result<Vec<bool>, AppsError> {
        let installed = self.installed().await?;
        Ok(views
            .iter()
            .map(|(app, view)| {
                installed
                    .iter()
                    .filter(|one| one.app_id == app.as_str())
                    .flat_map(|one| &one.views)
                    .any(|one| one.id() == view && one.places().contains(&ViewPlace::Focus))
            })
            .collect())
    }

    pub async fn lent_by(
        &self,
        views: &[(ExtensionAppId, String)],
    ) -> Result<Vec<Vec<LentTool>>, AppsError> {
        let installed = self.installed().await?;
        Ok(views
            .iter()
            .map(|(app, view)| {
                installed
                    .iter()
                    .filter(|one| one.app_id == app.as_str())
                    .flat_map(|one| &one.views)
                    .find(|one| one.id() == view)
                    .map(|one| one.tools().to_vec())
                    .unwrap_or_default()
            })
            .collect())
    }

    pub async fn lend_everywhere(&self) -> Result<Vec<ExtensionAppId>, AppsError> {
        let mut lending = Vec::new();
        for one in self.installed().await? {
            if one.tools.is_empty() {
                continue;
            }
            let app = ExtensionAppId::new(one.app_id).map_err(|_| AppsError::StorageUnavailable)?;
            match self.admits(&app).await {
                Ok(()) => lending.push(app),
                Err(AppsError::NotInstalled | AppsError::Blocked) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(lending)
    }

    pub async fn lent_everywhere_by(
        &self,
        apps: &[ExtensionAppId],
    ) -> Result<Vec<Vec<LentTool>>, AppsError> {
        let installed = self.installed().await?;
        let tools = |app: &ExtensionAppId| {
            let held = installed.iter().find(|one| one.app_id == app.as_str());
            held.map(|one| one.tools.clone()).unwrap_or_default()
        };
        Ok(apps.iter().map(tools).collect())
    }

    async fn with_records<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut dyn AppStore) -> Result<T, RecordsRefusal> + Send + 'static,
    ) -> Result<T, RecordsError> {
        Ok(self.with_store(work).await??)
    }

    pub fn record_changes(&self, app: &ExtensionAppId) -> watch::Receiver<u64> {
        self.record_changes.watch(app)
    }

    pub async fn records(
        &self,
        app: ExtensionAppId,
        prefix: RecordPrefix,
        after: Option<Cursor>,
    ) -> Result<RecordPage, RecordsError> {
        self.with_records(move |store| store.records(&app, &prefix, after))
            .await
    }

    pub async fn record_at(
        &self,
        app: ExtensionAppId,
        key: RecordKey,
    ) -> Result<Option<AppRecord>, RecordsError> {
        self.with_records(move |store| store.record(&app, &key))
            .await
    }

    pub async fn write_record(
        &self,
        app: ExtensionAppId,
        key: RecordKey,
        value: RecordValue,
        expected: Expected,
        writer: RecordWriter,
    ) -> Result<u64, RecordsError> {
        let changes = self.record_changes.clone();
        self.with_records(move |store| {
            let revision = store.write_record(&app, &key, &value, expected, &writer)?;
            changes.changed(&app);
            Ok(revision)
        })
        .await
    }

    pub async fn delete_record(
        &self,
        caller: AppsCaller,
        request_id: String,
        app: ExtensionAppId,
        key: RecordKey,
        expected: Expected,
    ) -> Result<bool, RecordsError> {
        let Some(held) = self.record_at(app.clone(), key.clone()).await? else {
            return match expected {
                Expected::At(_) => Err(RecordsError::Conflict { held: None }),
                Expected::Anything | Expected::Absent => Ok(false),
            };
        };
        let operation = Uuid::new_v4().to_string();
        let named = key.as_str().to_owned();
        self.record(
            &operation,
            &request_id,
            app.as_str(),
            &caller,
            AppsEvent::RecordDeleteRequested {
                key: named.clone(),
                revision: held.revision,
            },
        )?;
        let deleted = {
            let app = app.clone();
            let changes = self.record_changes.clone();
            self.with_records(move |store| {
                let deleted = store.delete_record(&app, &key, expected)?;
                changes.changed(&app);
                Ok(deleted)
            })
            .await
        };
        let event = match deleted {
            Ok(deleted) => AppsEvent::RecordDeleted {
                key: named,
                revision: deleted,
            },
            Err(error) => AppsEvent::RecordDeleteFailed {
                key: named,
                revision: held.revision,
                reason: delete_reason(error),
            },
        };
        match &deleted {
            Ok(_) => self.record(&operation, &request_id, app.as_str(), &caller, event)?,
            Err(_) => self.record_or_log(&operation, &request_id, app.as_str(), &caller, event),
        }
        Ok(deleted?.is_some())
    }
}
