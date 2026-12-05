use super::Page;
use crate::core::served_origin::ServedOrigin;
use nessa_auth::application::ports::PortFuture;
use std::collections::{HashMap, HashSet};

/// Reads one of the bundle's assets by a name the bundle listed when it was
/// opened.
pub trait AssetFiles: Send + Sync {
    fn read<'a>(&'a self, name: &'a str) -> PortFuture<'a, Vec<u8>>;
}

/// The page the gateway's own address opens: the desktop window.
pub const WINDOW_PAGE: &str = "desktop.html";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Brotli,
    Gzip,
}

impl Encoding {
    pub const PREFERRED: [Encoding; 2] = [Encoding::Brotli, Encoding::Gzip];

    pub fn token(self) -> &'static str {
        match self {
            Encoding::Brotli => "br",
            Encoding::Gzip => "gzip",
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Encoding::Brotli => ".br",
            Encoding::Gzip => ".gz",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Asset {
    pub bytes: Vec<u8>,
    pub encoding: Option<Encoding>,
}

/// The bundle the gateway serves: every page the build made, by file name,
/// and the names of its assets, fixed when the gateway started. A name not
/// listed then is never read. It always holds the desktop window. A listed
/// name that is another listed name plus an `Encoding` suffix is that asset's
/// precompressed copy (`scripts/web/precompress.mjs`), sent only in place of
/// its asset and never by its own name.
pub struct WebApp {
    pages: HashMap<String, Page>,
    assets: HashMap<String, Vec<Encoding>>,
    files: Box<dyn AssetFiles>,
    providers: Vec<String>,
    served: ServedOrigin,
}

impl WebApp {
    pub fn with_served(mut self, served: ServedOrigin) -> Self {
        self.served = served;
        self
    }

    pub fn served(&self) -> &ServedOrigin {
        &self.served
    }

    /// Let the page call a hosted gateway's identity provider at `origin`.
    pub fn with_identity_provider(mut self, origin: String) -> Self {
        self.providers.push(origin);
        self
    }

    /// Origins of the identity providers the page may call.
    pub fn providers(&self) -> &[String] {
        &self.providers
    }

    pub fn new(
        pages: HashMap<String, Page>,
        listed: HashSet<String>,
        files: Box<dyn AssetFiles>,
    ) -> Option<Self> {
        let copy_of = |name: &str| {
            Encoding::PREFERRED.into_iter().find_map(|encoding| {
                name.strip_suffix(encoding.suffix())
                    .filter(|base| listed.contains(*base))
                    .map(|base| (base.to_owned(), encoding))
            })
        };
        let mut assets: HashMap<String, Vec<Encoding>> = listed
            .iter()
            .filter(|name| copy_of(name).is_none())
            .map(|name| (name.clone(), Vec::new()))
            .collect();
        for (base, encoding) in listed.iter().filter_map(|name| copy_of(name)) {
            if let Some(held) = assets.get_mut(&base) {
                held.push(encoding);
            }
        }
        pages.contains_key(WINDOW_PAGE).then(|| Self {
            pages,
            assets,
            files,
            providers: Vec::new(),
            served: ServedOrigin::Loopback,
        })
    }

    pub fn window(&self) -> &Page {
        &self.pages[WINDOW_PAGE]
    }

    pub fn page(&self, name: &str) -> Option<&Page> {
        self.pages.get(name)
    }

    /// The asset in the first `Encoding::PREFERRED` coding that the browser
    /// accepts and the bundle holds a readable copy in, else the plain file.
    pub async fn asset(&self, name: &str, accepted: &[Encoding]) -> Option<Asset> {
        let held = self.assets.get(name)?;
        for encoding in Encoding::PREFERRED {
            if !held.contains(&encoding) || !accepted.contains(&encoding) {
                continue;
            }
            let copy = format!("{name}{}", encoding.suffix());
            if let Ok(bytes) = self.files.read(&copy).await {
                return Some(Asset {
                    bytes,
                    encoding: Some(encoding),
                });
            }
        }
        let bytes = self.files.read(name).await.ok()?;
        Some(Asset {
            bytes,
            encoding: None,
        })
    }
}
