use nessa_app_package::{
    AppCommand, AppSetup, AppView, CommandSubject, DesktopRequest, InlineAsset, InlinePackage,
    ServerRuntime, ViewOpens, ViewPlace,
};
use nessa_contract_work::shapes::{
    AppCatalogueEntry, AppCatalogueTrust, AppCommand as WireAppCommand, AppDesktopRequest,
    AppPackage, AppPackageAsset, AppReview, AppServer, AppServerRuntime, AppSetupView, AppTrust,
    AppView as WireAppView, AppViewOpens, AppViewPlace, AppsCatalogueResult, AppsInstalledResult,
    AppsIssueCredentialParams, AppsIssueCredentialResult, InstalledApp,
};
use nessa_installed_apps::application::{
    admits_use, step_name, AppActivity, CatalogueEntry, Installed, IssuedAppCredential, Review,
};
use nessa_installed_apps::setup::SetupStep;
use nessa_installed_apps::update::VersionTrust;
use nessa_product_values::shapes::ReferenceKind;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_types::app_rights::AppRight;
use serde::Serialize;

pub(super) fn issued_result(
    params: AppsIssueCredentialParams,
    issued: IssuedAppCredential,
) -> AppsIssueCredentialResult {
    AppsIssueCredentialResult {
        request_id: params.request_id,
        app_id: params.app_id,
        credential_id: issued.credential_id,
        credential: issued.secret,
        expires_at: issued.expires_at,
        capabilities: issued.rights.into_iter().map(Into::into).collect(),
    }
}

pub(super) fn inline(package: AppPackage) -> InlinePackage {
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

pub(super) fn wire_package(package: InlinePackage) -> AppPackage {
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

pub(super) fn wire_review(review: Review) -> AppReview {
    AppReview {
        app_id: review.app_id,
        package_version: review.package_version,
        entrypoint: review.entrypoint,
        asset_count: review.asset_count as u64,
        digest: review.digest,
        requested_capabilities: review
            .requested_capabilities
            .into_iter()
            .map(Into::into)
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
                CommandSubject::Chat => ReferenceKind::Chat,
            })
            .collect(),
        view: command.view().to_owned(),
    }
}

pub(super) fn wire_app(
    app: Installed,
    activity: Option<AppActivity>,
    setup: Option<AppSetup>,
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
                step: step_name(SetupStep::Project).to_owned(),
                project_id: Some(format!("ch_{}", "a".repeat(10))),
                trust: AppTrust::Blocked,
            }),
            ..wire_app(app, most, None, false)
        })
        .collect();
    fits_one_frame(&AppsInstalledResult { apps })
}

pub(super) fn wire_entry(entry: CatalogueEntry) -> Option<AppCatalogueEntry> {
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
            .map(Into::into)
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
                trust: VersionTrust::MadeByNessa,
                requested_capabilities: AppRight::ALL.to_vec(),
                desktop: DesktopRequest::ALL.to_vec(),
                ..entry
            })
        })
        .collect();
    fits_one_frame(&AppsCatalogueResult { entries })
}

fn wire_setup(setup: AppSetup, setup_runs: bool) -> AppSetupView {
    let step = match admits_use(Some(&setup), setup_runs) {
        true => SetupStep::Live,
        false => setup.step,
    };
    AppSetupView {
        step: step_name(step).to_owned(),
        project_id: setup.project_id,
        trust: wire_trust(setup.trust),
    }
}

fn wire_trust(trust: VersionTrust) -> AppTrust {
    match trust {
        VersionTrust::MadeByNessa => AppTrust::Nessa,
        VersionTrust::ApprovedByTeam => AppTrust::Team,
        VersionTrust::Local => AppTrust::Local,
        VersionTrust::Blocked => AppTrust::Blocked,
    }
}

fn fits_one_frame<T: Serialize>(answer: &T) -> bool {
    let longest_id = "\u{1}".repeat(256);
    ResponseFrame::success(&longest_id, answer)
        .map(OutgoingMessage::Response)
        .and_then(|message| message.to_wire_text())
        .is_ok_and(|text| text.len() <= MAX_PAYLOAD_BYTES as usize)
}
