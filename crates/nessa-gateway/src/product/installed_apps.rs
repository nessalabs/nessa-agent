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
//! ```
//!
//! An app's own conversations (counted in `apps.installed`, stopped,
//! deleted at uninstall) are reached as the app's principal through
//! [`super::app_conversations`], never as the owner's.
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::installed_apps::application::{
    caller_of, AppActivity, AppConversations, AppsError, Checked, Installed, IssuedAppCredential,
    Review,
};
use base64::Engine as _;
use nessa_app_package::{InlineAsset, InlinePackage, ServerRuntime};
use nessa_auth::application::app_credential::AppCapability as GrantedCapability;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    AppCapability, AppPackage, AppPackageAsset, AppReview, AppServer, AppServerRuntime,
    AppsErrorCode, AppsInstallParams, AppsInstallResult, AppsInstalledResult,
    AppsIssueCredentialParams, AppsIssueCredentialResult, AppsPackageResult, AppsReadParams,
    AppsReviewParams, AppsRevokeCredentialsParams, AppsRevokeCredentialsResult, AppsStarterParams,
    AppsStopParams, AppsStopResult, AppsUninstallParams, AppsUninstallResult, InstalledApp,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_types::app_identity::ExtensionAppId;
use serde::de::DeserializeOwned;
use serde_json::json;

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
    match frame.method.as_str() {
        "apps.starter" => {
            let Some(params) = decode::<AppsStarterParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            let server = params.server.map(|runtime| match runtime {
                AppServerRuntime::Node => ServerRuntime::Node,
                AppServerRuntime::Bun => ServerRuntime::Bun,
            });
            let checked = match (params.page, server) {
                (None, server) => apps.starter(params.app_id, params.package_version, server),
                (Some(page), None) => {
                    let Ok(page) = base64::engine::general_purpose::STANDARD.decode(page) else {
                        return failure(&id, "invalid_request");
                    };
                    apps.page_starter(params.app_id, params.package_version, &page)
                }
                (Some(_), Some(_)) => return failure(&id, "invalid_request"),
            };
            match checked {
                Ok(checked) => success(&id, &package_result(checked)),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.review" => {
            let Some(params) = decode::<AppsReviewParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            match apps.review(&inline(params.package)) {
                Ok(review) => success(&id, &wire_review(review)),
                Err(error) => failure(&id, code(error).as_str()),
            }
        }
        "apps.install" => {
            let Some(params) = decode::<AppsInstallParams>(&frame) else {
                return failure(&id, "invalid_request");
            };
            let package = inline(params.package);
            match apps
                .install(
                    caller_of(session),
                    params.request_id.clone(),
                    &package,
                    &params.reviewed_digest,
                )
                .await
            {
                Ok(app) => success(
                    &id,
                    &AppsInstallResult {
                        request_id: params.request_id,
                        app: wire_app(app, None),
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
                    success(
                        &id,
                        &AppsInstalledResult {
                            apps: listed
                                .into_iter()
                                .zip(activity)
                                .map(|(app, activity)| wire_app(app, activity))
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
                Ok(checked) => success(&id, &package_result(checked)),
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
        _ => failure(&id, "unknown_method"),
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
    }
}

fn package_result(checked: Checked) -> AppsPackageResult {
    AppsPackageResult {
        package: wire_package(checked.package),
        review: wire_review(checked.review),
    }
}

fn wire_app(app: Installed, activity: Option<AppActivity>) -> InstalledApp {
    InstalledApp {
        app_id: app.app_id,
        package_version: app.package_version,
        conversations: activity.map(|activity| activity.conversations),
        running: activity.map(|activity| activity.running),
    }
}

fn code(error: AppsError) -> AppsErrorCode {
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
    }
}
