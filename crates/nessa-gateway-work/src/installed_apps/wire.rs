use nessa_app_package::{
    AppCommand, AppSetup, AppView, CommandSubject, DesktopRequest, InlineAsset, InlinePackage,
    ServerRuntime, ViewOpens, ViewPlace,
};
use nessa_contract_work::shapes::{
    InstalledPlugin, PluginCatalogueEntry, PluginCatalogueTrust, PluginCommand as WireAppCommand,
    PluginDesktopRequest, PluginPackage, PluginPackageAsset, PluginReview, PluginServer,
    PluginServerRuntime, PluginSetupView, PluginTool, PluginTrust, PluginView as WireAppView,
    PluginViewOpens, PluginViewPlace, PluginsIssueCredentialParams, PluginsIssueCredentialResult,
    PluginsListCatalogResult, PluginsListResult,
};
use nessa_installed_apps::application::{
    admits_use, step_name, AppActivity, CatalogueEntry, Installed, IssuedAppCredential, Review,
};
use nessa_installed_apps::setup::SetupStep;
use nessa_installed_apps::update::VersionTrust;
use nessa_product_values::shapes::ReferenceKind;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_types::app_rights::PluginRight;
use serde::Serialize;

pub(super) fn issued_result(
    params: PluginsIssueCredentialParams,
    issued: IssuedAppCredential,
) -> PluginsIssueCredentialResult {
    PluginsIssueCredentialResult {
        request_id: params.request_id,
        plugin_id: params.plugin_id,
        credential_id: issued.credential_id,
        credential: issued.secret,
        expires_at_seconds: issued.expires_at,
        capabilities: issued.rights.into_iter().map(Into::into).collect(),
    }
}

pub(super) fn inline(package: PluginPackage) -> InlinePackage {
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

pub(super) fn wire_package(package: InlinePackage) -> PluginPackage {
    PluginPackage {
        manifest: package.manifest_base64,
        assets: package
            .assets
            .into_iter()
            .map(|asset| PluginPackageAsset {
                path: asset.path,
                bytes: asset.bytes_base64,
            })
            .collect(),
    }
}

pub(super) fn wire_review(review: Review) -> PluginReview {
    PluginReview {
        plugin_id: review.app_id,
        package_version: review.package_version,
        entrypoint: review.entrypoint,
        asset_count: review.asset_count as u64,
        digest: review.digest,
        requested_capabilities: review
            .requested_capabilities
            .into_iter()
            .map(Into::into)
            .collect(),
        server: review.server.map(|(entry, runtime)| PluginServer {
            entry,
            runtime: match runtime {
                ServerRuntime::Node => PluginServerRuntime::Node,
                ServerRuntime::Bun => PluginServerRuntime::Bun,
            },
        }),
        desktop: review.desktop.into_iter().map(wire_desktop).collect(),
        views: review.views.iter().map(wire_view).collect(),
        tools: review
            .views
            .iter()
            .flat_map(AppView::tools)
            .map(|tool| (tool, false))
            .chain(review.tools.iter().map(|tool| (tool, true)))
            .map(|(tool, everywhere)| PluginTool {
                name: tool.name().to_owned(),
                description: tool.description().to_owned(),
                everywhere,
            })
            .collect(),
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
                ViewPlace::Sidebar => PluginViewPlace::Sidebar,
                ViewPlace::Pane => PluginViewPlace::Pane,
                ViewPlace::NewTab => PluginViewPlace::NewTab,
                ViewPlace::Focus => PluginViewPlace::Focus,
            })
            .collect(),
        opens: match view.opens() {
            ViewOpens::Here => PluginViewOpens::Here,
            ViewOpens::Beside => PluginViewOpens::Beside,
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
                CommandSubject::Session => ReferenceKind::Session,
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
) -> InstalledPlugin {
    let admitted = admits_use(setup.as_ref(), setup_runs);
    InstalledPlugin {
        plugin_id: app.app_id,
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
        sessions: activity.map(|activity| activity.conversations),
        running: activity.map(|activity| activity.running),
        keeps_sessions: app.keeps_sessions.then_some(true),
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
        .map(|app| InstalledPlugin {
            keeps_sessions: Some(true),
            mounted_sidebar: Some(true),
            setup: Some(PluginSetupView {
                step: step_name(SetupStep::Project).to_owned(),
                project_id: Some(format!("ch_{}", "a".repeat(10))),
                trust: PluginTrust::Blocked,
            }),
            ..wire_app(app, most, None, false)
        })
        .collect();
    fits_one_frame(&PluginsListResult { items: apps })
}

pub(super) fn wire_entry(entry: CatalogueEntry) -> Option<PluginCatalogueEntry> {
    let trust = match entry.trust {
        VersionTrust::MadeByNessa => PluginCatalogueTrust::Nessa,
        VersionTrust::ApprovedByTeam => PluginCatalogueTrust::Team,
        VersionTrust::Local | VersionTrust::Blocked => return None,
    };
    Some(PluginCatalogueEntry {
        plugin_id: entry.app_id,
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

fn wire_desktop(request: DesktopRequest) -> PluginDesktopRequest {
    match request {
        DesktopRequest::LocalCode => PluginDesktopRequest::LocalCode,
        DesktopRequest::Notifications => PluginDesktopRequest::Notifications,
        DesktopRequest::Tray => PluginDesktopRequest::Tray,
    }
}

pub fn catalogue_fits(entries: &[CatalogueEntry]) -> bool {
    let entries = entries
        .iter()
        .cloned()
        .filter_map(|entry| {
            wire_entry(CatalogueEntry {
                trust: VersionTrust::MadeByNessa,
                requested_capabilities: PluginRight::ALL.to_vec(),
                desktop: DesktopRequest::ALL.to_vec(),
                ..entry
            })
        })
        .collect();
    fits_one_frame(&PluginsListCatalogResult { items: entries })
}

fn wire_setup(setup: AppSetup, setup_runs: bool) -> PluginSetupView {
    let step = match admits_use(Some(&setup), setup_runs) {
        true => SetupStep::Live,
        false => setup.step,
    };
    PluginSetupView {
        step: step_name(step).to_owned(),
        project_id: setup.project_id,
        trust: wire_trust(setup.trust),
    }
}

fn wire_trust(trust: VersionTrust) -> PluginTrust {
    match trust {
        VersionTrust::MadeByNessa => PluginTrust::Nessa,
        VersionTrust::ApprovedByTeam => PluginTrust::Team,
        VersionTrust::Local => PluginTrust::Local,
        VersionTrust::Blocked => PluginTrust::Blocked,
    }
}

fn fits_one_frame<T: Serialize>(answer: &T) -> bool {
    let longest_id = "\u{1}".repeat(256);
    ResponseFrame::success(&longest_id, answer)
        .map(OutgoingMessage::Response)
        .and_then(|message| message.to_wire_text())
        .is_ok_and(|text| text.len() <= MAX_PAYLOAD_BYTES as usize)
}
