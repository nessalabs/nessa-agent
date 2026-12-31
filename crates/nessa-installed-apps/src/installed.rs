use nessa_app_package::{AppCommand, AppView, LentTool, PackageManifest};

use super::application::Review;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub app_id: String,
    pub package_version: String,
    pub digest: String,
    pub source: Option<String>,
    pub views: Vec<AppView>,
    pub commands: Vec<AppCommand>,
    pub tools: Vec<LentTool>,
    pub keeps_sessions: bool,
    pub mounted_sidebar: bool,
}

impl Installed {
    pub(super) fn of(review: &Review, manifest: &PackageManifest, mounted_sidebar: bool) -> Self {
        Self {
            app_id: review.app_id.clone(),
            package_version: review.package_version.clone(),
            digest: review.digest.clone(),
            source: review.source.clone(),
            views: review.views.clone(),
            commands: review.commands.clone(),
            tools: review.tools.clone(),
            keeps_sessions: manifest.keeps_sessions(),
            mounted_sidebar,
        }
    }
}
