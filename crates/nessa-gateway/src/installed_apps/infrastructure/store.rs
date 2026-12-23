//! [`AppStore`] over `nessa-app-package`'s private SQLite store. The store
//! verifies every package it loads; this only maps its refusals.
use std::path::Path;

use nessa_app_package::{
    AppEnding, AppRecord, AppSetup, AppsRequester, DroppedApproval, InstalledApp,
    InstalledAppStore, LoweredTrust, PackageManifest, RecordKey, RecordPage, RecordPrefix,
    RecordValue, RecordWriter, RenamedPermissions, StoreError, TeamRules, VerifiedPackage,
};
use nessa_apps_core::generation::Generation;
use nessa_apps_core::record::{Cursor, Expected, RecordRefusal};
use nessa_apps_core::setup::SetupStep;
use nessa_apps_core::source::AppSource;
use nessa_apps_core::source_request::HeldRequest;
use nessa_apps_core::update::VersionTrust;
use nessa_auth::application::ports::PortFuture;
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::AppRight;

use crate::installed_apps::application::{AppStore, Installed, SetupChoice, StoreRefusal};
use crate::installed_apps::records::{AppRecords, RecordsRefusal};
use crate::installed_apps::store_work::{StoreRunner, StoreWork, StoreWorkLost};

pub struct SqliteAppStore {
    store: InstalledAppStore,
}

impl SqliteAppStore {
    /// Open, or create, the store at `path`.
    ///
    /// # Errors
    /// The store's own open failure, for composition to log.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Ok(Self {
            store: InstalledAppStore::open(path)?,
        })
    }
}

fn refusal(error: StoreError) -> StoreRefusal {
    match error {
        StoreError::AlreadyInstalled => StoreRefusal::AlreadyInstalled,
        StoreError::NotInstalled => StoreRefusal::NotInstalled,
        StoreError::TeamRulesFull => StoreRefusal::Full,
        other => {
            tracing::error!(error = ?other, "the installed-app store refused");
            StoreRefusal::Unavailable
        }
    }
}

fn records_refusal(error: StoreError) -> RecordsRefusal {
    match error {
        StoreError::Record(refused) => RecordsRefusal::Record(refused),
        StoreError::RecordsExhausted => RecordsRefusal::Record(RecordRefusal::Exhausted),
        other => RecordsRefusal::Store(refusal(other)),
    }
}

impl AppRecords for SqliteAppStore {
    fn records(
        &mut self,
        app: &ExtensionAppId,
        prefix: &RecordPrefix,
        after: Option<Cursor>,
    ) -> Result<RecordPage, RecordsRefusal> {
        self.store
            .records(app, prefix, after)
            .map_err(records_refusal)
    }

    fn record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
    ) -> Result<Option<AppRecord>, RecordsRefusal> {
        self.store.record(app, key).map_err(records_refusal)
    }

    fn write_record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
        value: &RecordValue,
        expected: Expected,
        writer: &RecordWriter,
    ) -> Result<u64, RecordsRefusal> {
        self.store
            .write_record(app, key, value, expected, writer)
            .map_err(records_refusal)
    }

    fn delete_record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
        expected: Expected,
    ) -> Result<Option<u64>, RecordsRefusal> {
        self.store
            .delete_record(app, key, expected)
            .map_err(records_refusal)
    }
}

fn off_the_async_threads(work: StoreWork) -> PortFuture<'static, (), StoreWorkLost> {
    let done = nessa_telemetry::blocking(work);
    Box::pin(async move { done.await.map_err(|_| StoreWorkLost) })
}

impl AppStore for SqliteAppStore {
    fn runner(&self) -> StoreRunner {
        off_the_async_threads
    }

    fn install(
        &mut self,
        package: &VerifiedPackage,
        trust: VersionTrust,
        install_id: &str,
        choice: &SetupChoice,
    ) -> Result<(), StoreRefusal> {
        let names: Vec<&str> = choice.turned_off.iter().map(|each| each.as_str()).collect();
        self.store
            .install_with(package, trust, install_id, &names, choice.sidebar)
            .map_err(refusal)
    }

    fn update(
        &mut self,
        package: &VerifiedPackage,
        install_id: &str,
        turned_off: &[AppRight],
    ) -> Result<AppSetup, StoreRefusal> {
        let names: Vec<&str> = turned_off.iter().map(|each| each.as_str()).collect();
        self.store
            .update_with(package, install_id, &names)
            .map_err(refusal)
    }

    fn setup(&mut self, app: &ExtensionAppId) -> Result<Option<AppSetup>, StoreRefusal> {
        self.store.setup(app).map_err(refusal)
    }

    fn record_step(
        &mut self,
        app: &ExtensionAppId,
        install_id: &str,
        step: SetupStep,
        made: Option<String>,
    ) -> Result<AppSetup, StoreRefusal> {
        self.store
            .record_step(app, install_id, step, made.as_deref())
            .map_err(refusal)
    }

    fn bump_generation(&mut self, app: &ExtensionAppId) -> Result<Generation, StoreRefusal> {
        self.store.bump_generation(app).map_err(refusal)
    }

    fn set_turned_off(
        &mut self,
        app: &ExtensionAppId,
        turned_off: &[AppRight],
    ) -> Result<AppSetup, StoreRefusal> {
        let names: Vec<&str> = turned_off.iter().map(|each| each.as_str()).collect();
        self.store.set_turned_off(app, &names).map_err(refusal)
    }

    fn inventory(&mut self) -> Result<Vec<Installed>, StoreRefusal> {
        Ok(self
            .store
            .inventory()
            .map_err(refusal)?
            .iter()
            .map(listed)
            .collect())
    }

    fn set_mounted(
        &mut self,
        app: &ExtensionAppId,
        sidebar: bool,
    ) -> Result<Installed, StoreRefusal> {
        let updated = self.store.set_mounted(app, sidebar).map_err(refusal)?;
        Ok(listed(&updated))
    }

    fn load(&mut self, app: &ExtensionAppId) -> Result<Option<VerifiedPackage>, StoreRefusal> {
        self.store.load(app).map_err(refusal)
    }

    fn remove(&mut self, app: &ExtensionAppId) -> Result<(), StoreRefusal> {
        self.store.remove(app).map_err(refusal)
    }

    fn team_rules(&mut self) -> Result<TeamRules, StoreRefusal> {
        self.store.team_rules().map_err(refusal)
    }

    fn approve(&mut self, package: &VerifiedPackage) -> Result<bool, StoreRefusal> {
        self.store.approve(package).map_err(refusal)
    }

    fn withdraw(&mut self, app: &ExtensionAppId, digest: &str) -> Result<bool, StoreRefusal> {
        self.store.withdraw(app, digest).map_err(refusal)
    }

    fn approved_manifests(&mut self) -> Result<Vec<PackageManifest>, StoreRefusal> {
        self.store.approved_manifests().map_err(refusal)
    }

    fn load_approved(
        &mut self,
        app: &ExtensionAppId,
        digest: &str,
    ) -> Result<Option<VerifiedPackage>, StoreRefusal> {
        self.store.load_approved(app, digest).map_err(refusal)
    }

    fn dropped_approvals(&mut self) -> Result<Vec<DroppedApproval>, StoreRefusal> {
        self.store.dropped_approvals().map_err(refusal)
    }

    fn forget_dropped(&mut self, dropped: &DroppedApproval) -> Result<(), StoreRefusal> {
        self.store.forget_dropped(dropped).map_err(refusal)
    }

    fn lowered_trust(&mut self) -> Result<Vec<LoweredTrust>, StoreRefusal> {
        self.store.lowered_trust().map_err(refusal)
    }

    fn forget_lowered(&mut self, lowered: &LoweredTrust) -> Result<(), StoreRefusal> {
        self.store.forget_lowered(lowered).map_err(refusal)
    }

    fn renamed_permissions(&mut self) -> Result<Vec<RenamedPermissions>, StoreRefusal> {
        self.store.renamed_permissions().map_err(refusal)
    }

    fn forget_renamed(&mut self, renamed: &RenamedPermissions) -> Result<(), StoreRefusal> {
        self.store.forget_renamed(renamed).map_err(refusal)
    }

    fn set_blocked(
        &mut self,
        source: &AppSource,
        blocked: bool,
        by: &AppsRequester,
    ) -> Result<bool, StoreRefusal> {
        self.store.set_blocked(source, blocked, by).map_err(refusal)
    }

    fn source_request(
        &mut self,
        by: &AppsRequester,
    ) -> Result<Option<HeldRequest<AppSource>>, StoreRefusal> {
        self.store.source_request(by).map_err(refusal)
    }

    fn finish_source_request(&mut self, by: &AppsRequester) -> Result<(), StoreRefusal> {
        self.store.finish_source_request(by).map_err(refusal)
    }

    fn block_ended(&mut self, by: &AppsRequester) -> Result<Vec<String>, StoreRefusal> {
        self.store.block_ended(by).map_err(refusal)
    }

    fn manifest(&mut self, app: &ExtensionAppId) -> Result<Option<PackageManifest>, StoreRefusal> {
        self.store.manifest(app).map_err(refusal)
    }

    fn begin_ending(&mut self, ending: &AppEnding) -> Result<(), StoreRefusal> {
        self.store.begin_ending(ending).map_err(refusal)
    }

    fn ending(&mut self, app: &ExtensionAppId) -> Result<Option<AppEnding>, StoreRefusal> {
        self.store.ending(app).map_err(refusal)
    }

    fn removals_unrecorded(&mut self) -> Result<Vec<AppEnding>, StoreRefusal> {
        self.store.removals_unrecorded().map_err(refusal)
    }

    fn forget_ending(
        &mut self,
        app: &ExtensionAppId,
        operation_id: &str,
    ) -> Result<(), StoreRefusal> {
        self.store.forget_ending(app, operation_id).map_err(refusal)
    }
}

fn listed(app: &InstalledApp) -> Installed {
    Installed {
        app_id: app.app_id().as_str().to_owned(),
        package_version: app.package_version().to_owned(),
        digest: app.digest().to_owned(),
        source: app.source().map(|source| source.as_str().to_owned()),
        views: app.views().to_vec(),
        commands: app.commands().to_vec(),
        mounted_sidebar: app.mounted_sidebar(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::told_facts::told_in;

    #[tokio::test]
    async fn store_work_keeps_its_run_and_a_broken_one_is_lost() {
        let folder = tempfile::tempdir().unwrap();
        let private = folder.path().join("private");
        nessa_local_storage::create_directory(&private).unwrap();
        let store = SqliteAppStore::open(&private.join("apps.sqlite3")).unwrap();
        let run_store_work = store.runner();
        let told = told_in(async move {
            let asked_on = std::thread::current().id();
            let tell = move || {
                assert_ne!(std::thread::current().id(), asked_on);
                nessa_telemetry::Run::here().raise(nessa_telemetry::Fact::new("app.kept"));
            };
            assert_eq!(run_store_work(Box::new(tell)).await, Ok(()));
            let broken = run_store_work(Box::new(|| panic!("the store broke")));
            assert_eq!(broken.await, Err(StoreWorkLost));
        })
        .await;
        assert_eq!(told, ["app.kept"]);
    }
}
