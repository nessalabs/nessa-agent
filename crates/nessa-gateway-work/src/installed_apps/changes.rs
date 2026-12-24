use async_trait::async_trait;
use nessa_contract_work::methods::{
    PluginsGetPermissions, PluginsGetPermissionsError, PluginsIssueCredential,
    PluginsIssueCredentialError, PluginsRevokeCredentials, PluginsRevokeCredentialsError,
    PluginsSetPermission, PluginsSetPermissionError, PluginsSetPinned, PluginsSetPinnedError,
    PluginsStopSessions, PluginsStopSessionsError,
};
use nessa_contract_work::shapes::{
    PluginsGetPermissionsParams, PluginsGetPermissionsResult, PluginsIssueCredentialParams,
    PluginsIssueCredentialResult, PluginsRevokeCredentialsParams, PluginsRevokeCredentialsResult,
    PluginsSetPermissionParams, PluginsSetPermissionResult, PluginsSetPinnedParams,
    PluginsSetPinnedResult, PluginsStopSessionsParams, PluginsStopSessionsResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_installed_apps::application::caller_of;

use super::installs::{setup_of, wire_rights};
use super::refusals::{unchanged, unread};
use super::wire::{issued_result, wire_app};
use super::{asked, named, InstalledAppsArea, LONGEST_CREDENTIAL_REQUEST, LONGEST_REQUEST};

#[async_trait]
impl Handle<PluginsSetPinned> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PluginsSetPinnedParams,
    ) -> Result<PluginsSetPinnedResult, Refused<PluginsSetPinnedError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let app = named(&params.plugin_id)?;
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
        Ok(PluginsSetPinnedResult {
            request_id: params.request_id,
            plugin: wire_app(updated, None, setup, self.sets_up()),
        })
    }
}

#[async_trait]
impl Handle<PluginsGetPermissions> for InstalledAppsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: PluginsGetPermissionsParams,
    ) -> Result<PluginsGetPermissionsResult, Refused<PluginsGetPermissionsError>> {
        let app = named(&params.plugin_id)?;
        let held = self.apps()?.permissions(app).await.map_err(unread)?;
        Ok(PluginsGetPermissionsResult {
            requested: wire_rights(held.requested),
            turned_off: wire_rights(held.turned_off),
        })
    }
}

#[async_trait]
impl Handle<PluginsSetPermission> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PluginsSetPermissionParams,
    ) -> Result<PluginsSetPermissionResult, Refused<PluginsSetPermissionError>> {
        asked(&params.request_id, LONGEST_REQUEST)?;
        let app = named(&params.plugin_id)?;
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
        Ok(PluginsSetPermissionResult {
            request_id: params.request_id,
            turned_off: wire_rights(held.turned_off),
        })
    }
}

#[async_trait]
impl Handle<PluginsIssueCredential> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PluginsIssueCredentialParams,
    ) -> Result<PluginsIssueCredentialResult, Refused<PluginsIssueCredentialError>> {
        asked(&params.request_id, LONGEST_CREDENTIAL_REQUEST)?;
        let app = named(&params.plugin_id)?;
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
impl Handle<PluginsRevokeCredentials> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PluginsRevokeCredentialsParams,
    ) -> Result<PluginsRevokeCredentialsResult, Refused<PluginsRevokeCredentialsError>> {
        asked(&params.request_id, LONGEST_CREDENTIAL_REQUEST)?;
        let app = named(&params.plugin_id)?;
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
        Ok(PluginsRevokeCredentialsResult {
            request_id: params.request_id,
            plugin_id: params.plugin_id,
            revoked: revoked as u64,
        })
    }
}

#[async_trait]
impl Handle<PluginsStopSessions> for InstalledAppsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PluginsStopSessionsParams,
    ) -> Result<PluginsStopSessionsResult, Refused<PluginsStopSessionsError>> {
        asked(&params.request_id, LONGEST_CREDENTIAL_REQUEST)?;
        let app = named(&params.plugin_id)?;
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
        Ok(PluginsStopSessionsResult {
            request_id: params.request_id,
            plugin_id: params.plugin_id,
            stopped,
        })
    }
}
