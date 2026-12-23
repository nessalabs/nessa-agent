use async_trait::async_trait;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_installed_apps::application::caller_of;
use nessa_protocol::product::generated::{
    AppsIssueCredentialParams, AppsIssueCredentialResult, AppsPermissionsParams,
    AppsPermissionsResult, AppsRevokeCredentialsParams, AppsRevokeCredentialsResult,
    AppsSetMountedParams, AppsSetMountedResult, AppsSetPermissionParams, AppsSetPermissionResult,
    AppsStopParams, AppsStopResult,
};
use nessa_protocol::product::methods::{
    AppsIssueCredential, AppsIssueCredentialError, AppsPermissions, AppsPermissionsError,
    AppsRevokeCredentials, AppsRevokeCredentialsError, AppsSetMounted, AppsSetMountedError,
    AppsSetPermission, AppsSetPermissionError, AppsStop, AppsStopError,
};

use super::installs::{setup_of, wire_rights};
use super::refusals::{unchanged, unread};
use super::wire::{issued_result, wire_app};
use super::{asked, named, InstalledAppsArea, LONGEST_CREDENTIAL_REQUEST, LONGEST_REQUEST};

#[async_trait]
impl Handle<AppsSetMounted> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsSetMountedParams,
    ) -> Result<AppsSetMountedResult, Refused<AppsSetMountedError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let app = named(&params.app_id)?;
        let apps = self.apps()?;
        let updated = apps
            .set_mounted(
                caller_of(caller.session()),
                params.request_id.clone(),
                app,
                params.sidebar,
            )
            .await
            .map_err(unchanged)?;
        let setup = setup_of(apps, &updated.app_id).await;
        Ok(AppsSetMountedResult {
            request_id: params.request_id,
            app: wire_app(updated, None, setup, self.sets_up()),
        })
    }
}

#[async_trait]
impl Handle<AppsPermissions> for InstalledAppsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: AppsPermissionsParams,
    ) -> Result<AppsPermissionsResult, Refused<AppsPermissionsError>> {
        let app = named(&params.app_id)?;
        let held = self.apps()?.permissions(app).await.map_err(unread)?;
        Ok(AppsPermissionsResult {
            requested: wire_rights(held.requested),
            turned_off: wire_rights(held.turned_off),
        })
    }
}

#[async_trait]
impl Handle<AppsSetPermission> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsSetPermissionParams,
    ) -> Result<AppsSetPermissionResult, Refused<AppsSetPermissionError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let app = named(&params.app_id)?;
        let held = self
            .apps()?
            .set_permission(
                caller_of(caller.session()),
                self.conversations(),
                params.request_id.clone(),
                app,
                params.permission.into(),
                params.on,
            )
            .await
            .map_err(unchanged)?;
        Ok(AppsSetPermissionResult {
            request_id: params.request_id,
            turned_off: wire_rights(held.turned_off),
        })
    }
}

#[async_trait]
impl Handle<AppsIssueCredential> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsIssueCredentialParams,
    ) -> Result<AppsIssueCredentialResult, Refused<AppsIssueCredentialError>> {
        asked(&params.request_id, LONGEST_CREDENTIAL_REQUEST)?;
        let app = named(&params.app_id)?;
        let issued = self
            .apps()?
            .issue_credential(
                caller.session(),
                caller_of(caller.session()),
                self.conversations(),
                params.request_id.clone(),
                app,
                params.digest.as_deref(),
            )
            .await
            .map_err(unchanged)?;
        Ok(issued_result(params, issued))
    }
}

#[async_trait]
impl Handle<AppsRevokeCredentials> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsRevokeCredentialsParams,
    ) -> Result<AppsRevokeCredentialsResult, Refused<AppsRevokeCredentialsError>> {
        asked(&params.request_id, LONGEST_CREDENTIAL_REQUEST)?;
        let app = named(&params.app_id)?;
        let revoked = self
            .apps()?
            .revoke_credentials(
                caller_of(caller.session()),
                self.conversations(),
                params.request_id.clone(),
                app,
            )
            .await
            .map_err(unchanged)?;
        Ok(AppsRevokeCredentialsResult {
            request_id: params.request_id,
            app_id: params.app_id,
            revoked: revoked as u64,
        })
    }
}

#[async_trait]
impl Handle<AppsStop> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AppsStopParams,
    ) -> Result<AppsStopResult, Refused<AppsStopError>> {
        asked(&params.request_id, LONGEST_CREDENTIAL_REQUEST)?;
        let app = named(&params.app_id)?;
        let stopped = self
            .apps()?
            .stop(
                caller_of(caller.session()),
                self.conversations(),
                params.request_id.clone(),
                app,
            )
            .await
            .map_err(unchanged)?;
        Ok(AppsStopResult {
            request_id: params.request_id,
            app_id: params.app_id,
            stopped,
        })
    }
}
