use crate::web_app::application::{AssetFiles, Page, WebApp, WINDOW_PAGE};
use nessa_auth::application::ports::{AccessError, PortFuture};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const ASSETS: &str = "assets";

#[derive(Debug)]
pub enum OpenWebAppError {
    Read(std::io::Error),
    Page(String),
}

impl std::fmt::Display for OpenWebAppError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(formatter, "the web bundle could not be read: {error}"),
            Self::Page(name) => write!(
                formatter,
                "the web bundle's {name} is missing or not a page it can serve"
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

/// Open the bundle at `root` (`<runtime>/web`): every `.html` page directly
/// in it, which must include the desktop window, and the plain files directly
/// under `assets/`, resolved once so a later swap of the directory a symlink
/// names does not change what this gateway serves.
pub fn open_web_app(root: &Path) -> Result<WebApp, OpenWebAppError> {
    let root = root.canonicalize().map_err(OpenWebAppError::Read)?;
    let mut pages = HashMap::new();
    for name in plain_files(&root)? {
        if name.ends_with(".html") {
            let page = Page::new(std::fs::read(root.join(&name)).map_err(OpenWebAppError::Read)?)
                .ok_or_else(|| OpenWebAppError::Page(name.clone()))?;
            pages.insert(name, page);
        }
    }
    let directory = root.join(ASSETS);
    let assets = plain_files(&directory)?.into_iter().collect::<HashSet<_>>();
    WebApp::new(pages, assets, Box::new(AssetDirectory(directory)))
        .ok_or_else(|| OpenWebAppError::Page(WINDOW_PAGE.to_owned()))
}

fn plain_files(directory: &Path) -> Result<Vec<String>, OpenWebAppError> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(directory).map_err(OpenWebAppError::Read)? {
        let entry = entry.map_err(OpenWebAppError::Read)?;
        if !entry.file_type().map_err(OpenWebAppError::Read)?.is_file() {
            continue;
        }
        if let Ok(name) = entry.file_name().into_string() {
            names.push(name);
        }
    }
    Ok(names)
}
