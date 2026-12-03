use super::Page;
use nessa_auth::application::ports::PortFuture;
use std::collections::{HashMap, HashSet};

/// Reads one of the bundle's assets by a name the bundle listed when it was
/// opened.
pub trait AssetFiles: Send + Sync {
    fn read<'a>(&'a self, name: &'a str) -> PortFuture<'a, Vec<u8>>;
}

/// The page the gateway's own address opens: the desktop window.
pub const WINDOW_PAGE: &str = "desktop.html";

/// The bundle the gateway serves: every page the build made, by file name,
/// and the names of its assets, fixed when the gateway started. A name not
/// listed then is never read. It always holds the desktop window.
pub struct WebApp {
    pages: HashMap<String, Page>,
    assets: HashSet<String>,
    files: Box<dyn AssetFiles>,
}

impl WebApp {
    pub fn new(
        pages: HashMap<String, Page>,
        assets: HashSet<String>,
        files: Box<dyn AssetFiles>,
    ) -> Option<Self> {
        pages.contains_key(WINDOW_PAGE).then(|| Self {
            pages,
            assets,
            files,
        })
    }

    pub fn window(&self) -> &Page {
        &self.pages[WINDOW_PAGE]
    }

    pub fn page(&self, name: &str) -> Option<&Page> {
        self.pages.get(name)
    }

    pub async fn asset(&self, name: &str) -> Option<Vec<u8>> {
        if !self.assets.contains(name) {
            return None;
        }
        self.files.read(name).await.ok()
    }
}
