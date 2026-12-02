use crate::web_app::application::{AssetFiles, Page, WebApp};
use nessa_auth::application::ports::{AccessError, PortFuture};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const PAGE: &str = "desktop.html";
const ASSETS: &str = "assets";

#[derive(Debug)]
pub enum OpenWebAppError {
    Read(std::io::Error),
    Page,
}

impl std::fmt::Display for OpenWebAppError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(formatter, "the web bundle could not be read: {error}"),
            Self::Page => write!(
                formatter,
                "the web bundle's {PAGE} is not a page it can serve"
            ),
        }
    }
}

impl std::error::Error for OpenWebAppError {}

struct AssetDirectory(PathBuf);

impl AssetFiles for AssetDirectory {
    fn read<'a>(&'a self, name: &'a str) -> PortFuture<'a, Vec<u8>> {
        Box::pin(async move {
            tokio::fs::read(self.0.join(name))
                .await
                .map_err(|_| AccessError::Unavailable)
        })
    }
}

/// Open the bundle at `root` (`<runtime>/web`): its page, and the plain files
/// directly under `assets/`, resolved once so a later swap of the directory
/// a symlink names does not change what this gateway serves.
pub fn open_web_app(root: &Path) -> Result<WebApp, OpenWebAppError> {
    let root = root.canonicalize().map_err(OpenWebAppError::Read)?;
    let page = Page::new(std::fs::read(root.join(PAGE)).map_err(OpenWebAppError::Read)?)
        .ok_or(OpenWebAppError::Page)?;
    let directory = root.join(ASSETS);
    let mut assets = HashSet::new();
    for entry in std::fs::read_dir(&directory).map_err(OpenWebAppError::Read)? {
        let entry = entry.map_err(OpenWebAppError::Read)?;
        if !entry.file_type().map_err(OpenWebAppError::Read)?.is_file() {
            continue;
        }
        if let Ok(name) = entry.file_name().into_string() {
            assets.insert(name);
        }
    }
    Ok(WebApp::new(
        page,
        assets,
        Box::new(AssetDirectory(directory)),
    ))
}
