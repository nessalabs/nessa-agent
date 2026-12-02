use super::Page;
use nessa_auth::application::ports::PortFuture;
use std::collections::HashSet;

/// Reads one of the bundle's assets by a name the bundle listed when it was
/// opened.
pub trait AssetFiles: Send + Sync {
    fn read<'a>(&'a self, name: &'a str) -> PortFuture<'a, Vec<u8>>;
}

/// The bundle the gateway serves: its page and the names of its assets, fixed
/// when the gateway started. A name not listed then is never read.
pub struct WebApp {
    page: Page,
    assets: HashSet<String>,
    files: Box<dyn AssetFiles>,
}

impl WebApp {
    pub fn new(page: Page, assets: HashSet<String>, files: Box<dyn AssetFiles>) -> Self {
        Self {
            page,
            assets,
            files,
        }
    }

    pub fn page(&self) -> &Page {
        &self.page
    }

    pub async fn asset(&self, name: &str) -> Option<Vec<u8>> {
        if !self.assets.contains(name) {
            return None;
        }
        self.files.read(name).await.ok()
    }
}
