use nessa_apps_core::source::AppSource;
use nessa_types::app_identity::ExtensionAppId;

use crate::{AppCommand, AppView, LentTool, PackageManifest};

#[derive(Debug, Eq, PartialEq)]
pub struct InstalledApp {
    app_id: ExtensionAppId,
    package_version: String,
    digest: String,
    source: Option<AppSource>,
    views: Vec<AppView>,
    commands: Vec<AppCommand>,
    tools: Vec<LentTool>,
    keeps_sessions: bool,
    mounted_sidebar: bool,
}

impl InstalledApp {
    pub fn app_id(&self) -> &ExtensionAppId {
        &self.app_id
    }

    pub fn package_version(&self) -> &str {
        &self.package_version
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn source(&self) -> Option<&AppSource> {
        self.source.as_ref()
    }

    pub fn views(&self) -> &[AppView] {
        &self.views
    }

    pub fn commands(&self) -> &[AppCommand] {
        &self.commands
    }

    pub fn tools(&self) -> &[LentTool] {
        &self.tools
    }

    pub fn keeps_sessions(&self) -> bool {
        self.keeps_sessions
    }

    pub fn mounted_sidebar(&self) -> bool {
        self.mounted_sidebar
    }

    pub(super) fn of(manifest: &PackageManifest, mounted_sidebar: bool) -> Self {
        Self {
            app_id: manifest.app_id().clone(),
            package_version: manifest.package_version().to_owned(),
            digest: manifest.digest(),
            source: manifest.source().cloned(),
            views: manifest.views().to_vec(),
            commands: manifest.commands().to_vec(),
            tools: manifest.tools().to_vec(),
            keeps_sessions: manifest.keeps_sessions(),
            mounted_sidebar,
        }
    }
}
