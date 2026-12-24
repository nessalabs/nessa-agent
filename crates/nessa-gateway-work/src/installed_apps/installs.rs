use async_trait::async_trait;
use nessa_contract_work::methods::{
    AppsApproveVersion, AppsApproveVersionError, AppsBlockSource, AppsBlockSourceError,
    AppsInstall, AppsInstallError, AppsInstalled, AppsInstalledError, AppsUninstall,
    AppsUninstallError, AppsUpdate, AppsUpdateError,
};
use nessa_contract_work::shapes::{
    AppRight, AppsApproveVersionParams, AppsApproveVersionResult, AppsBlockSourceParams,
    AppsBlockSourceResult, AppsInstallParams, AppsInstallResult, AppsInstalledResult,
    AppsUninstallParams, AppsUninstallResult, AppsUpdateParams, AppsUpdateResult, InstalledApp,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_installed_apps::application::{
    caller_of, ApprovalChange, AppsError, InstalledApps, SetupChoice, UpdateApproval, UpdateOutcome,
};
use nessa_installed_apps::source::AppSource;
use nessa_product_values::NoParams;
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::AppRight as Right;

use super::refusals::{half_done, unchanged, unread};
use super::wire::{wire_app, wire_review};
use super::{asked, is_digest, malformed, named, InstalledAppsArea, LONGEST_REQUEST};

fn rights(named: Option<Vec<AppRight>>) -> Option<Vec<Right>> {
    named.map(|named| named.into_iter().map(Into::into).collect())
}

pub(super) fn wire_rights(rights: Vec<Right>) -> Vec<AppRight> {
    rights.into_iter().map(Into::into).collect()
}

pub(super) async fn setup_of(
    apps: &InstalledApps,
    app: &str,
) -> Option<nessa_app_package::AppSetup> {
    let app = ExtensionAppId::new(app).ok()?;
    apps.read_setup(&app).await.ok()
}

#[async_trait]
impl Handle<AppsInstalled> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<AppsInstalledResult, Refused<AppsInstalledError>> {
        let apps = self.apps()?;
        let installed = apps.installed().await.map_err(unread)?;
        let activity = apps
            .activity(
                &caller_of(caller.session()),
                self.conversations(),
                &installed,
            )
            .await;
        let mut listed: Vec<InstalledApp> = Vec::with_capacity(installed.len());
        for (app, activity) in installed.into_iter().zip(activity) {
            let setup = setup_of(apps, &app.app_id).await;
            listed.push(wire_app(app, activity, setup, self.sets_up()));
        }
        Ok(AppsInstalledResult { apps: listed })
    }
}

#[async_trait]
impl Handle<AppsInstall> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsInstallParams,
    ) -> Result<AppsInstallResult, Refused<AppsInstallError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let apps = self.apps()?;
        let package = self.package(caller.connection(), params.package, params.transfer)?;
        let projects = match &self.chats {
            None => None,
            Some(chats) => Some(chats.projects.now().ok_or(Refused::Because(
                AppsInstallError::AppConversationsUnavailable,
            ))?),
        };
        let by = caller_of(caller.session());
        let choice = SetupChoice {
            turned_off: rights(params.turned_off),
            sidebar: params.mounted_sidebar.unwrap_or(false),
        };
        let (installed, install_id) = apps
            .install_new(
                by.clone(),
                params.request_id.clone(),
                &package,
                &params.reviewed_digest,
                choice,
            )
            .await
            .map_err(unchanged)?;
        let app = ExtensionAppId::new(installed.app_id.clone())
            .map_err(|_| Refused::Unknown(AppsInstallError::AppPackageInvalid))?;
        let install_id = install_id.as_deref();
        let setup = match projects {
            Some(projects) => Some(
                apps.set_up_install(&by, projects.as_ref(), &app, install_id)
                    .await
                    .map_err(half_done)?,
            ),
            None => apps
                .read_setup(&app)
                .await
                .ok()
                .filter(|setup| install_id.is_none_or(|id| id == setup.install_id)),
        };
        Ok(AppsInstallResult {
            request_id: params.request_id,
            app: wire_app(installed, None, setup, self.sets_up()),
        })
    }
}

#[async_trait]
impl Handle<AppsUpdate> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsUpdateParams,
    ) -> Result<AppsUpdateResult, Refused<AppsUpdateError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let apps = self.apps()?;
        let approval = match (params.reviewed_digest, params.turned_off) {
            (Some(reviewed_digest), turned_off) => Some(UpdateApproval {
                reviewed_digest,
                turned_off: rights(turned_off),
            }),
            (None, None) => None,
            (None, Some(_)) => return Err(malformed()),
        };
        let package = self.package(caller.connection(), params.package, params.transfer)?;
        let outcome = apps
            .update(
                caller_of(caller.session()),
                self.conversations(),
                params.request_id.clone(),
                &package,
                approval,
            )
            .await
            .map_err(unchanged)?;
        Ok(match outcome {
            UpdateOutcome::Updated { app, setup, review } => AppsUpdateResult {
                request_id: params.request_id,
                review: wire_review(*review),
                app: Some(wire_app(app, None, Some(setup), self.sets_up())),
                turned_off: None,
                added: None,
            },
            UpdateOutcome::Asked {
                review,
                turned_off,
                added,
            } => AppsUpdateResult {
                request_id: params.request_id,
                review: wire_review(review),
                app: None,
                turned_off: Some(wire_rights(turned_off)),
                added: Some(wire_rights(added)),
            },
        })
    }
}

#[async_trait]
impl Handle<AppsUninstall> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsUninstallParams,
    ) -> Result<AppsUninstallResult, Refused<AppsUninstallError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let app = named(&params.app_id)?;
        let app_id = self
            .apps()?
            .uninstall(
                caller_of(caller.session()),
                self.conversations(),
                params.request_id.clone(),
                app,
            )
            .await
            .map_err(unchanged)?;
        Ok(AppsUninstallResult {
            request_id: params.request_id,
            app_id,
        })
    }
}

#[async_trait]
impl Handle<AppsApproveVersion> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsApproveVersionParams,
    ) -> Result<AppsApproveVersionResult, Refused<AppsApproveVersionError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let app = named(&params.app_id)?;
        if !is_digest(&params.digest) {
            return Err(malformed());
        }
        let apps = self.apps()?;
        let change = match (params.approved, params.package, params.transfer) {
            (false, None, None) => ApprovalChange::Withdraw,
            (true, package, transfer) => {
                ApprovalChange::Approve(self.package(caller.connection(), package, transfer)?)
            }
            (false, _, _) => return Err(malformed()),
        };
        let changed = apps
            .approve_version(
                caller_of(caller.session()),
                params.request_id.clone(),
                app,
                params.digest,
                change,
            )
            .await
            .map_err(unchanged)?;
        Ok(AppsApproveVersionResult {
            request_id: params.request_id,
            changed,
        })
    }
}

#[async_trait]
impl Handle<AppsBlockSource> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsBlockSourceParams,
    ) -> Result<AppsBlockSourceResult, Refused<AppsBlockSourceError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let source = AppSource::new(params.source).map_err(|_| malformed())?;
        let ended = self
            .apps()?
            .block_source(
                caller_of(caller.session()),
                self.conversations(),
                params.request_id.clone(),
                source,
                params.blocked,
            )
            .await
            .map_err(blocked)?;
        Ok(AppsBlockSourceResult {
            request_id: params.request_id,
            ended,
        })
    }
}

fn blocked(error: AppsError) -> Refused<AppsBlockSourceError> {
    match error {
        AppsError::RequestConflict | AppsError::TeamRulesFull => unchanged(error),
        _ => half_done(error),
    }
}
