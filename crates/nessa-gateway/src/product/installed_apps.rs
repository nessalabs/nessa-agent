//! The installed-app methods (Cedar has admitted `credential.manage`, so the
//! caller is the owner), translated into [`InstalledApps`]:
//!
//! ```text
//! apps.starter {appId, packageVersion} ──▶ { package, review }   nothing kept
//! apps.review {package}                ──▶ AppReview             nothing kept
//! apps.install {requestId, package, reviewedDigest}
//!     ──▶ verified again ──▶ digest == reviewedDigest ──▶ audited install ──▶ { app }
//! apps.installed                       ──▶ { apps }  (empty means none)
//! apps.read {appId}                    ──▶ { package, review }  bytes verified on load
//! apps.uninstall {requestId, appId}    ──▶ revoke its credentials ──▶ audited remove ──▶ { appId }
//! apps.issueCredential {requestId, appId}
//!     ──▶ installed? ──▶ revoke the old ──▶ issue exactly its requested capabilities
//! apps.revokeCredentials {requestId, appId} ──▶ { revoked }  then stops its running chats
//! apps.stop {requestId, appId}         ──▶ { stopped }  its running chats, nothing else
//! apps.transferBegin / transferWrite   ──▶ bytes past one frame, held for this connection
//! apps.transferRead                    ──▶ a range of a held answer
//! ```
//!
//! A package or page past one socket frame is named by its transfer in
//! place of its bytes (`transfer`, `pageTransfer`), and an answer past one
//! frame comes back as one (docs/state/services/gateway/app-package-transfer.md).
//!
//! An app's own conversations (counted in `apps.installed`, stopped,
//! deleted at uninstall) are reached as the app's principal through
//! [`super::app_conversations`], never as the owner's.
use std::sync::{Arc, Mutex};

use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::installed_apps::application::{
    admits_use, caller_of, AppActivity, AppConversations, ApprovalChange, AppsError,
    CatalogueEntry, Checked, Installed, IssuedAppCredential, Review, SetupChoice, UpdateApproval,
    UpdateOutcome,
};
use crate::installed_apps::transfer::{TransferError, Transfers};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use nessa_app_package::{
    fits_inline, AppCommand, AppView, CommandSubject, DesktopRequest, InlineAsset, InlinePackage,
    ServerRuntime, ViewOpens, ViewPlace,
};
use nessa_apps_core::source::AppSource;
use nessa_auth::application::app_credential::AppCapability as GrantedCapability;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    AppCapability, AppCatalogueEntry, AppCatalogueTrust, AppCommand as WireAppCommand,
    AppCommandSubject, AppDesktopRequest, AppPackage, AppPackageAsset, AppReview, AppServer,
    AppServerRuntime, AppSetupView, AppTransfer, AppTrust, AppView as WireAppView, AppViewOpens,
    AppViewPlace, AppsApproveVersionParams, AppsApproveVersionResult, AppsBlockSourceParams,
    AppsBlockSourceResult, AppsCatalogueReadParams, AppsCatalogueResult, AppsErrorCode,
    AppsInstallParams, AppsInstallResult, AppsInstalledResult, AppsIssueCredentialParams,
    AppsIssueCredentialResult, AppsPackageResult, AppsPermissionsParams, AppsPermissionsResult,
    AppsReadParams, AppsReviewParams, AppsRevokeCredentialsParams, AppsRevokeCredentialsResult,
    AppsSetMountedParams, AppsSetMountedResult, AppsSetPermissionParams, AppsSetPermissionResult,
    AppsStarterParams, AppsStopParams, AppsStopResult, AppsTransferBeginParams,
    AppsTransferBeginResult, AppsTransferReadParams, AppsTransferReadResult,
    AppsTransferWriteParams, AppsTransferWriteResult, AppsUninstallParams, AppsUninstallResult,
    AppsUpdateParams, AppsUpdateResult, InstalledApp,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use nessa_timer::clock;
use nessa_types::app_identity::ExtensionAppId;
use serde::de::DeserializeOwned;
use serde_json::json;

/// Give a new connection its own held transfers, which end with it.
pub(super) fn attach_transfers(state: &mut ProductRouteState) {
    state.accounts.app_transfers = state
        .accounts
        .apps
        .as_ref()
        .map(|apps| Arc::new(Mutex::new(apps.connection_transfers())));
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(apps) = state.accounts.apps.as_ref() else {
        return failure(&frame.id, AppsErrorCode::AppsNotConfigured.as_str());
    };
    let id = frame.id.clone();
    let reach = super::app_conversations::of(state);
    let conversations = reach.as_ref().map(|reach| reach as &dyn AppConversations);
    let setup_runs = conversations.is_some();
    match frame.method.as_str() {
        "apps.starter" => {
            let Some(params) = decode::<AppsStarterParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            let server = params.server.map(|runtime| match runtime {
                AppServerRuntime::Node => ServerRuntime::Node,
                AppServerRuntime::Bun => ServerRuntime::Bun,
            });
            let checked = match (params.page, params.page_transfer, server) {
                (None, None, server) => {
                    apps.starter(params.app_id, params.package_version, server)
                        .await
                }
                (Some(page), None, None) => {
                    let Ok(page) = STANDARD.decode(page) else {
                        return failure(&id, "invalid_request");
                    };
                    apps.page_starter(params.app_id, params.package_version, &page)
                        .await
                }
                (None, Some(transfer), None) => {
                    let page = match held_bytes(state, &transfer) {
                        Ok(page) => page,
                        Err(code) => return failure(&id, code),
                    };
                    apps.page_starter(params.app_id, params.package_version, &page)
                        .await
                }
                _ => return failure(&id, "invalid_request"),
            };
            match checked {
                Ok(checked) => answer_package(state, &id, checked),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.review" => {
            let Some(params) = decode::<AppsReviewParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            let package = match named_package(state, params.package, params.transfer) {
                Ok(package) => package,
                Err(code) => return failure(&id, code),
            };
            match apps.review(&package).await {
                Ok(review) => success(&id, &wire_review(review)),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.install" => {
            let Some(params) = decode::<AppsInstallParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            let package = match named_package(state, params.package, params.transfer) {
                Ok(package) => package,
                Err(code) => return failure(&id, code),
            };
            let projects = match state.conversation.service.is_some() {
                false => None,
                true => match project_defaults(state)
                    .and_then(|defaults| super::app_conversations::projects(state, defaults))
                {
                    Some(projects) => Some(projects),
                    None => {
                        return failure(&id, AppsErrorCode::AppConversationsUnavailable.as_str())
                    }
                },
            };
            let choice = SetupChoice {
                turned_off: params
                    .turned_off
                    .iter()
                    .flatten()
                    .map(granted_capability)
                    .collect(),
                sidebar: params.mounted_sidebar.unwrap_or(false),
            };
            let (installed, install_id) = match apps
                .install_new(
                    caller_of(session),
                    params.request_id.clone(),
                    &package,
                    &params.reviewed_digest,
                    choice,
                )
                .await
            {
                Ok(app) => app,
                Err(error) => return failure(&id, code(error).as_str()),
            };
            let Ok(app_id) = ExtensionAppId::new(installed.app_id.clone()) else {
                return failure(&id, AppsErrorCode::AppPackageInvalid.as_str());
            };
            let setup = match projects {
                Some(projects) => match apps
                    .set_up_install(
                        &caller_of(session),
                        &projects,
                        &app_id,
                        install_id.as_deref(),
                    )
                    .await
                {
                    Ok(setup) => Some(setup),
                    Err(error) => return failure(&id, code(error).as_str()),
                },
                None => apps.read_setup(&app_id).await.ok().filter(|setup| {
                    install_id
                        .as_deref()
                        .is_none_or(|id| id == setup.install_id)
                }),
            };
            success(
                &id,
                &AppsInstallResult {
                    request_id: params.request_id,
                    app: wire_app(installed, None, setup, setup_runs),
                },
            )
        }
        "apps.update" => {
            let Some(params) = decode::<AppsUpdateParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            let approval = match (params.reviewed_digest, params.turned_off) {
                (Some(reviewed_digest), turned_off) => Some(UpdateApproval {
                    reviewed_digest,
                    turned_off: turned_off
                        .iter()
                        .flatten()
                        .map(granted_capability)
                        .collect(),
                }),
                (None, None) => None,
                (None, Some(_)) => return failure(&id, "invalid_request"),
            };
            let package = match named_package(state, params.package, params.transfer) {
                Ok(package) => package,
                Err(code) => return failure(&id, code),
            };
            let outcome = apps
                .update(
                    caller_of(session),
                    conversations,
                    params.request_id.clone(),
                    &package,
                    approval,
                )
                .await;
            match outcome {
                Ok(UpdateOutcome::Updated { app, setup, review }) => success(
                    &id,
                    &AppsUpdateResult {
                        request_id: params.request_id,
                        review: wire_review(*review),
                        app: Some(wire_app(app, None, Some(setup), setup_runs)),
                        turned_off: None,
                        added: None,
                    },
                ),
                Ok(UpdateOutcome::Asked {
                    review,
                    turned_off,
                    added,
                }) => success(
                    &id,
                    &AppsUpdateResult {
                        request_id: params.request_id,
                        review: wire_review(review),
                        app: None,
                        turned_off: Some(turned_off.into_iter().map(wire_capability).collect()),
                        added: Some(added.into_iter().map(wire_capability).collect()),
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.installed" => {
            if !(frame.params.is_null() || frame.params == json!({})) {
                return failure(&id, "invalid_request");
            }
            match apps.installed().await {
                Ok(listed) => {
                    let activity = apps
                        .activity(&caller_of(session), conversations, &listed)
                        .await;
                    let mut setups = Vec::with_capacity(listed.len());
                    for app in &listed {
                        let setup = match ExtensionAppId::new(app.app_id.clone()) {
                            Ok(app_id) => apps.read_setup(&app_id).await.ok(),
                            Err(_) => None,
                        };
                        setups.push(setup);
                    }
                    success(
                        &id,
                        &AppsInstalledResult {
                            apps: listed
                                .into_iter()
                                .zip(activity)
                                .zip(setups)
                                .map(|((app, activity), setup)| {
                                    wire_app(app, activity, setup, setup_runs)
                                })
                                .collect(),
                        },
                    )
                }
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.read" => {
            let Some(app) =
                decode::<AppsReadParams>(&frame).and_then(|p| ExtensionAppId::new(p.app_id).ok())
            else {
                return failure(&id, "invalid_request");
            };
            match apps.read(app).await {
                Ok(checked) => answer_package(state, &id, checked),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.catalogue" => {
            if !(frame.params.is_null() || frame.params == json!({})) {
                return failure(&id, "invalid_request");
            }
            match apps.catalogue().await {
                Ok(entries) => success(
                    &id,
                    &AppsCatalogueResult {
                        entries: entries.into_iter().filter_map(wire_entry).collect(),
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.catalogueRead" => {
            let Some((app, digest)) = decode::<AppsCatalogueReadParams>(&frame).and_then(|p| {
                if !is_digest(&p.digest) {
                    return None;
                }
                Some((ExtensionAppId::new(p.app_id).ok()?, p.digest))
            }) else {
                return failure(&id, "invalid_request");
            };
            match apps.catalogue_read(app, digest).await {
                Ok(checked) => answer_package(state, &id, checked),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.uninstall" => {
            let Some((params, app)) = decode::<AppsUninstallParams>(&frame).and_then(|p| {
                let app = ExtensionAppId::new(p.app_id.clone()).ok()?;
                Some((p, app))
            }) else {
                return failure(&id, "invalid_request");
            };
            match apps
                .uninstall(
                    caller_of(session),
                    conversations,
                    params.request_id.clone(),
                    app,
                )
                .await
            {
                Ok(app_id) => success(
                    &id,
                    &AppsUninstallResult {
                        request_id: params.request_id,
                        app_id,
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.approveVersion" => {
            let Some((params, app)) = decode::<AppsApproveVersionParams>(&frame).and_then(|p| {
                if p.request_id.is_empty() || p.request_id.len() > 256 || !is_digest(&p.digest) {
                    return None;
                }
                let app = ExtensionAppId::new(p.app_id.clone()).ok()?;
                Some((p, app))
            }) else {
                return failure(&id, "invalid_request");
            };
            let change = match (params.approved, params.package, params.transfer) {
                (false, None, None) => ApprovalChange::Withdraw,
                (true, package, transfer) if package.is_some() != transfer.is_some() => {
                    match named_package(state, package, transfer) {
                        Ok(package) => ApprovalChange::Approve(package),
                        Err(code) => return failure(&id, code),
                    }
                }
                _ => return failure(&id, "invalid_request"),
            };
            match apps
                .approve_version(
                    caller_of(session),
                    params.request_id.clone(),
                    app,
                    params.digest,
                    change,
                )
                .await
            {
                Ok(changed) => success(
                    &id,
                    &AppsApproveVersionResult {
                        request_id: params.request_id,
                        changed,
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.blockSource" => {
            let Some((params, source)) = decode::<AppsBlockSourceParams>(&frame).and_then(|p| {
                if p.request_id.is_empty() || p.request_id.len() > 256 {
                    return None;
                }
                let source = AppSource::new(p.source.clone()).ok()?;
                Some((p, source))
            }) else {
                return failure(&id, "invalid_request");
            };
            match apps
                .block_source(
                    caller_of(session),
                    conversations,
                    params.request_id.clone(),
                    source,
                    params.blocked,
                )
                .await
            {
                Ok(ended) => success(
                    &id,
                    &AppsBlockSourceResult {
                        request_id: params.request_id,
                        ended,
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.setMounted" => {
            let Some((params, app)) = decode::<AppsSetMountedParams>(&frame).and_then(|p| {
                if p.request_id.is_empty() || p.request_id.len() > 256 {
                    return None;
                }
                let app = ExtensionAppId::new(p.app_id.clone()).ok()?;
                Some((p, app))
            }) else {
                return failure(&id, "invalid_request");
            };
            match apps
                .set_mounted(
                    caller_of(session),
                    params.request_id.clone(),
                    app,
                    params.sidebar,
                )
                .await
            {
                Ok(updated) => {
                    let setup = match ExtensionAppId::new(updated.app_id.clone()) {
                        Ok(app_id) => apps.read_setup(&app_id).await.ok(),
                        Err(_) => None,
                    };
                    success(
                        &id,
                        &AppsSetMountedResult {
                            request_id: params.request_id,
                            app: wire_app(updated, None, setup, setup_runs),
                        },
                    )
                }
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.permissions" => {
            let Some(app) = decode::<AppsPermissionsParams>(&frame)
                .and_then(|params| ExtensionAppId::new(params.app_id).ok())
            else {
                return failure(&id, "invalid_request");
            };
            let wire =
                |held: Vec<GrantedCapability>| held.into_iter().map(wire_capability).collect();
            match apps.permissions(app).await {
                Ok(held) => success(
                    &id,
                    &AppsPermissionsResult {
                        requested: wire(held.requested),
                        turned_off: wire(held.turned_off),
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.setPermission" => {
            let Some((params, app)) = decode::<AppsSetPermissionParams>(&frame).and_then(|p| {
                if p.request_id.is_empty() || p.request_id.len() > 256 {
                    return None;
                }
                let app = ExtensionAppId::new(p.app_id.clone()).ok()?;
                Some((p, app))
            }) else {
                return failure(&id, "invalid_request");
            };
            let permission = granted_capability(&params.permission);
            match apps
                .set_permission(
                    caller_of(session),
                    conversations,
                    params.request_id.clone(),
                    app,
                    permission,
                    params.on,
                )
                .await
            {
                Ok(held) => success(
                    &id,
                    &AppsSetPermissionResult {
                        request_id: params.request_id,
                        turned_off: held.turned_off.into_iter().map(wire_capability).collect(),
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.issueCredential" => {
            let Some((params, app)) = decode::<AppsIssueCredentialParams>(&frame).and_then(|p| {
                let app = ExtensionAppId::new(p.app_id.clone()).ok()?;
                Some((p, app))
            }) else {
                return failure(&id, "invalid_request");
            };
            match apps
                .issue_credential(
                    session,
                    caller_of(session),
                    conversations,
                    params.request_id.clone(),
                    app,
                    params.digest.as_deref(),
                )
                .await
            {
                Ok(issued) => success(&id, &issued_result(params, issued)),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.revokeCredentials" => {
            let Some((params, app)) = decode::<AppsRevokeCredentialsParams>(&frame).and_then(|p| {
                let app = ExtensionAppId::new(p.app_id.clone()).ok()?;
                Some((p, app))
            }) else {
                return failure(&id, "invalid_request");
            };
            match apps
                .revoke_credentials(
                    caller_of(session),
                    conversations,
                    params.request_id.clone(),
                    app,
                )
                .await
            {
                Ok(revoked) => success(
                    &id,
                    &AppsRevokeCredentialsResult {
                        request_id: params.request_id,
                        app_id: params.app_id,
                        revoked: revoked as u64,
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.stop" => {
            let Some((params, app)) = decode::<AppsStopParams>(&frame).and_then(|p| {
                let app = ExtensionAppId::new(p.app_id.clone()).ok()?;
                Some((p, app))
            }) else {
                return failure(&id, "invalid_request");
            };
            match apps
                .stop(
                    caller_of(session),
                    conversations,
                    params.request_id.clone(),
                    app,
                )
                .await
            {
                Ok(stopped) => success(
                    &id,
                    &AppsStopResult {
                        request_id: params.request_id,
                        app_id: params.app_id,
                        stopped,
                    },
                ),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.transferBegin" => {
            let Some(params) = decode::<AppsTransferBeginParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            match transfer_step(state, |transfers| {
                transfers.begin(params.size, &params.digest, clock::now())
            }) {
                Ok(transfer_id) => success(&id, &AppsTransferBeginResult { transfer_id }),
                Err(code) => failure(&id, code),
            }
        }
        "apps.transferWrite" => {
            let Some((params, data)) = decode::<AppsTransferWriteParams>(&frame).and_then(|p| {
                let data = STANDARD.decode(&p.data).ok()?;
                Some((p, data))
            }) else {
                return failure(&id, "invalid_request");
            };
            match transfer_step(state, |transfers| {
                transfers.write(
                    &params.transfer_id,
                    params.offset,
                    &data,
                    params.last,
                    clock::now(),
                )
            }) {
                Ok(written) => success(
                    &id,
                    &AppsTransferWriteResult {
                        received: written.received,
                        complete: written.complete,
                    },
                ),
                Err(code) => failure(&id, code),
            }
        }
        "apps.transferRead" => {
            let Some((params, max_bytes)) =
                decode::<AppsTransferReadParams>(&frame).and_then(|p| {
                    let max = usize::try_from(p.max_bytes).ok()?;
                    Some((p, max))
                })
            else {
                return failure(&id, "invalid_request");
            };
            match transfer_step(state, |transfers| {
                transfers.read(&params.transfer_id, params.offset, max_bytes, clock::now())
            }) {
                Ok(bytes) => success(
                    &id,
                    &AppsTransferReadResult {
                        offset: params.offset,
                        data: STANDARD.encode(bytes),
                    },
                ),
                Err(code) => failure(&id, code),
            }
        }
        _ => failure(&id, "unknown_method"),
    }
}

/// One step against this connection's held transfers, its refusal as the
/// wire says it. A request with no connection holds none.
fn transfer_step<T>(
    state: &ProductRouteState,
    step: impl FnOnce(&mut Transfers) -> Result<T, TransferError>,
) -> Result<T, &'static str> {
    let Some(transfers) = state.accounts.app_transfers.as_ref() else {
        return Err(transfer_code(TransferError::NotFound));
    };
    let mut transfers = transfers
        .lock()
        .map_err(|_| code(AppsError::StorageUnavailable).as_str())?;
    step(&mut transfers).map_err(transfer_code)
}

fn transfer_code(error: TransferError) -> &'static str {
    match error {
        TransferError::NotFound => AppsErrorCode::AppTransferNotFound.as_str(),
        TransferError::Mismatch => AppsErrorCode::AppTransferMismatch.as_str(),
        TransferError::Capacity => AppsErrorCode::AppTransferCapacity.as_str(),
        TransferError::TooLarge => AppsErrorCode::AppPackageTooLarge.as_str(),
        TransferError::Invalid => "invalid_request",
    }
}

/// The whole of this connection's complete transfer `transfer`, which this
/// use ends.
fn held_bytes(state: &ProductRouteState, transfer: &str) -> Result<Vec<u8>, &'static str> {
    transfer_step(state, |transfers| transfers.take(transfer, clock::now()))
}

/// The package a request names: inline, or the JSON a complete transfer
/// holds. Exactly one of the two.
fn named_package(
    state: &ProductRouteState,
    package: Option<AppPackage>,
    transfer: Option<String>,
) -> Result<InlinePackage, &'static str> {
    match (package, transfer) {
        (Some(package), None) => Ok(inline(package)),
        (None, Some(transfer)) => {
            let bytes = held_bytes(state, &transfer)?;
            serde_json::from_slice::<AppPackage>(&bytes)
                .map(inline)
                .map_err(|_| AppsErrorCode::AppPackageInvalid.as_str())
        }
        _ => Err("invalid_request"),
    }
}

/// A checked package answered inline when it fits one socket frame, and
/// otherwise held as a transfer of its JSON for the caller to read back.
fn answer_package(state: &ProductRouteState, id: &str, checked: Checked) -> OutgoingMessage {
    let review = wire_review(checked.review);
    if fits_inline(&checked.package) {
        return success(
            id,
            &AppsPackageResult {
                package: Some(wire_package(checked.package)),
                transfer: None,
                review,
            },
        );
    }
    let Ok(bytes) = serde_json::to_vec(&wire_package(checked.package)) else {
        return failure(id, AppsErrorCode::AppPackageInvalid.as_str());
    };
    match transfer_step(state, |transfers| transfers.hold(bytes, clock::now())) {
        Ok(held) => success(
            id,
            &AppsPackageResult {
                package: None,
                transfer: Some(AppTransfer {
                    transfer_id: held.transfer_id,
                    size: held.size,
                    digest: held.digest,
                }),
                review,
            },
        ),
        Err(code) => failure(id, code),
    }
}

fn issued_result(
    params: AppsIssueCredentialParams,
    issued: IssuedAppCredential,
) -> AppsIssueCredentialResult {
    AppsIssueCredentialResult {
        request_id: params.request_id,
        app_id: params.app_id,
        credential_id: issued.credential_id,
        credential: issued.secret,
        expires_at: issued.expires_at,
        capabilities: issued
            .capabilities
            .into_iter()
            .map(wire_capability)
            .collect(),
    }
}

/// A capability as the wire names it.
pub(super) fn wire_capability(capability: GrantedCapability) -> AppCapability {
    match capability {
        GrantedCapability::List => AppCapability::List,
        GrantedCapability::Read => AppCapability::Read,
        GrantedCapability::Create => AppCapability::Create,
        GrantedCapability::Subscribe => AppCapability::Subscribe,
        GrantedCapability::Stop => AppCapability::Stop,
        GrantedCapability::Send => AppCapability::Send,
        GrantedCapability::Issues => AppCapability::Issues,
        GrantedCapability::AllIssues => AppCapability::AllIssues,
        GrantedCapability::Artifacts => AppCapability::Artifacts,
        GrantedCapability::Tabs => AppCapability::Tabs,
        GrantedCapability::ReadOthers => AppCapability::ReadOthers,
        GrantedCapability::AllChats => AppCapability::AllChats,
        GrantedCapability::Github => AppCapability::Github,
        GrantedCapability::Records => AppCapability::Records,
    }
}

fn granted_capability(capability: &AppCapability) -> GrantedCapability {
    match capability {
        AppCapability::List => GrantedCapability::List,
        AppCapability::Read => GrantedCapability::Read,
        AppCapability::Create => GrantedCapability::Create,
        AppCapability::Subscribe => GrantedCapability::Subscribe,
        AppCapability::Stop => GrantedCapability::Stop,
        AppCapability::Send => GrantedCapability::Send,
        AppCapability::Issues => GrantedCapability::Issues,
        AppCapability::AllIssues => GrantedCapability::AllIssues,
        AppCapability::Artifacts => GrantedCapability::Artifacts,
        AppCapability::Tabs => GrantedCapability::Tabs,
        AppCapability::ReadOthers => GrantedCapability::ReadOthers,
        AppCapability::AllChats => GrantedCapability::AllChats,
        AppCapability::Github => GrantedCapability::Github,
        AppCapability::Records => GrantedCapability::Records,
    }
}

fn decode<T: DeserializeOwned>(frame: &RequestFrame) -> Option<T> {
    serde_json::from_value(frame.params.clone()).ok()
}

fn inline(package: AppPackage) -> InlinePackage {
    InlinePackage {
        manifest_base64: package.manifest,
        assets: package
            .assets
            .into_iter()
            .map(|asset| InlineAsset {
                path: asset.path,
                bytes_base64: asset.bytes,
            })
            .collect(),
    }
}

fn wire_package(package: InlinePackage) -> AppPackage {
    AppPackage {
        manifest: package.manifest_base64,
        assets: package
            .assets
            .into_iter()
            .map(|asset| AppPackageAsset {
                path: asset.path,
                bytes: asset.bytes_base64,
            })
            .collect(),
    }
}

fn wire_review(review: Review) -> AppReview {
    AppReview {
        app_id: review.app_id,
        package_version: review.package_version,
        entrypoint: review.entrypoint,
        asset_count: review.asset_count as u64,
        digest: review.digest,
        requested_capabilities: review
            .requested_capabilities
            .into_iter()
            .map(wire_capability)
            .collect(),
        server: review.server.map(|(entry, runtime)| AppServer {
            entry,
            runtime: match runtime {
                ServerRuntime::Node => AppServerRuntime::Node,
                ServerRuntime::Bun => AppServerRuntime::Bun,
            },
        }),
        desktop: review.desktop.into_iter().map(wire_desktop).collect(),
        views: review.views.iter().map(wire_view).collect(),
        trust: wire_trust(review.trust),
        source: review.source,
    }
}

fn wire_view(view: &AppView) -> WireAppView {
    WireAppView {
        id: view.id().to_owned(),
        title: view.title().map(str::to_owned),
        places: view
            .places()
            .iter()
            .map(|place| match place {
                ViewPlace::Sidebar => AppViewPlace::Sidebar,
                ViewPlace::Pane => AppViewPlace::Pane,
            })
            .collect(),
        opens: match view.opens() {
            ViewOpens::Here => AppViewOpens::Here,
            ViewOpens::Beside => AppViewOpens::Beside,
        },
    }
}

fn wire_command(command: &AppCommand) -> WireAppCommand {
    WireAppCommand {
        id: command.id().to_owned(),
        title: command.title().to_owned(),
        on: command
            .on()
            .iter()
            .map(|subject| match subject {
                CommandSubject::Chat => AppCommandSubject::Chat,
            })
            .collect(),
        view: command.view().to_owned(),
    }
}

fn wire_app(
    app: Installed,
    activity: Option<AppActivity>,
    setup: Option<nessa_app_package::AppSetup>,
    setup_runs: bool,
) -> InstalledApp {
    let admitted = admits_use(setup.as_ref(), setup_runs);
    InstalledApp {
        app_id: app.app_id,
        package_version: app.package_version,
        digest: app.digest,
        source: app.source,
        views: app
            .views
            .iter()
            .filter(|_| admitted)
            .map(wire_view)
            .collect(),
        commands: app
            .commands
            .iter()
            .filter(|_| admitted)
            .map(wire_command)
            .collect(),
        conversations: activity.map(|activity| activity.conversations),
        running: activity.map(|activity| activity.running),
        mounted_sidebar: (app.mounted_sidebar && admitted).then_some(true),
        setup: setup.map(|setup| wire_setup(setup, setup_runs)),
    }
}

pub fn listing_fits(listed: &[Installed]) -> bool {
    let most = Some(AppActivity {
        conversations: u64::MAX,
        running: u64::MAX,
    });
    let apps = listed
        .iter()
        .cloned()
        .map(|app| InstalledApp {
            mounted_sidebar: Some(true),
            setup: Some(AppSetupView {
                step: crate::installed_apps::application::step_name(
                    nessa_apps_core::setup::SetupStep::Project,
                )
                .to_owned(),
                project_id: Some(format!("ch_{}", "a".repeat(10))),
                trust: AppTrust::Blocked,
            }),
            ..wire_app(app, most, None, false)
        })
        .collect();
    success(&"\u{1}".repeat(256), &AppsInstalledResult { apps })
        .to_wire_text()
        .is_ok_and(|text| text.len() <= MAX_PAYLOAD_BYTES as usize)
}

fn wire_entry(entry: CatalogueEntry) -> Option<AppCatalogueEntry> {
    use nessa_apps_core::update::VersionTrust;
    let trust = match entry.trust {
        VersionTrust::MadeByNessa => AppCatalogueTrust::Nessa,
        VersionTrust::ApprovedByTeam => AppCatalogueTrust::Team,
        VersionTrust::Local | VersionTrust::Blocked => return None,
    };
    Some(AppCatalogueEntry {
        app_id: entry.app_id,
        name: entry.name,
        package_version: entry.package_version,
        digest: entry.digest,
        description: entry.description,
        trust,
        requested_capabilities: entry
            .requested_capabilities
            .into_iter()
            .map(wire_capability)
            .collect(),
        desktop: entry.desktop.into_iter().map(wire_desktop).collect(),
        replaces: entry.replaces,
    })
}

fn wire_desktop(request: DesktopRequest) -> AppDesktopRequest {
    match request {
        DesktopRequest::LocalCode => AppDesktopRequest::LocalCode,
        DesktopRequest::Notifications => AppDesktopRequest::Notifications,
        DesktopRequest::Tray => AppDesktopRequest::Tray,
    }
}

pub fn catalogue_fits(entries: &[CatalogueEntry]) -> bool {
    let entries = entries
        .iter()
        .cloned()
        .filter_map(|entry| {
            wire_entry(CatalogueEntry {
                trust: nessa_apps_core::update::VersionTrust::MadeByNessa,
                requested_capabilities: GrantedCapability::ALL.to_vec(),
                desktop: DesktopRequest::ALL.to_vec(),
                ..entry
            })
        })
        .collect();
    success(&"\u{1}".repeat(256), &AppsCatalogueResult { entries })
        .to_wire_text()
        .is_ok_and(|text| text.len() <= MAX_PAYLOAD_BYTES as usize)
}

fn wire_setup(setup: nessa_app_package::AppSetup, setup_runs: bool) -> AppSetupView {
    let step = match admits_use(Some(&setup), setup_runs) {
        true => nessa_apps_core::setup::SetupStep::Live,
        false => setup.step,
    };
    AppSetupView {
        step: crate::installed_apps::application::step_name(step).to_owned(),
        project_id: setup.project_id,
        trust: wire_trust(setup.trust),
    }
}

fn wire_trust(trust: nessa_apps_core::update::VersionTrust) -> AppTrust {
    use nessa_apps_core::update::VersionTrust;
    match trust {
        VersionTrust::MadeByNessa => AppTrust::Nessa,
        VersionTrust::ApprovedByTeam => AppTrust::Team,
        VersionTrust::Local => AppTrust::Local,
        VersionTrust::Blocked => AppTrust::Blocked,
    }
}

fn project_defaults(
    state: &ProductRouteState,
) -> Option<super::app_conversations::ProjectDefaults> {
    let listing = state.agents_listing()?;
    let agent = listing
        .agents
        .iter()
        .find(|entry| entry.agent == listing.default_agent)?;
    let model = std::iter::once(&agent.default_model)
        .chain(agent.models.iter().map(|model| &model.model_id))
        .find(|id| agent.models.iter().any(|model| &model.model_id == *id))?;
    Some(super::app_conversations::ProjectDefaults {
        agent: agent.agent.clone(),
        model: model.clone(),
    })
}

pub(super) fn code(error: AppsError) -> AppsErrorCode {
    match error {
        AppsError::PackageInvalid => AppsErrorCode::AppPackageInvalid,
        AppsError::PackageTooLarge => AppsErrorCode::AppPackageTooLarge,
        AppsError::ReviewStale => AppsErrorCode::AppReviewStale,
        AppsError::AlreadyInstalled => AppsErrorCode::AppAlreadyInstalled,
        AppsError::LimitReached => AppsErrorCode::AppsLimitReached,
        AppsError::NotInstalled => AppsErrorCode::AppNotInstalled,
        AppsError::StorageUnavailable => AppsErrorCode::AppsStorageUnavailable,
        AppsError::AuditUnavailable => AppsErrorCode::AppsAuditUnavailable,
        AppsError::RequestsNothing => AppsErrorCode::AppRequestsNothing,
        AppsError::CredentialConflict => AppsErrorCode::AppCredentialConflict,
        AppsError::CredentialsUnavailable => AppsErrorCode::AppCredentialsUnavailable,
        AppsError::ConversationsUnavailable => AppsErrorCode::AppConversationsUnavailable,
        AppsError::Blocked => AppsErrorCode::AppBlocked,
        AppsError::TeamRulesFull => AppsErrorCode::AppTeamRulesFull,
        AppsError::SourceMissing => AppsErrorCode::AppSourceMissing,
        AppsError::RequestConflict => AppsErrorCode::AppRequestConflict,
        AppsError::PermissionNotRequested => AppsErrorCode::AppPermissionNotRequested,
    }
}

fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
