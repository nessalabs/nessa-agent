use crate::application::CatalogReader;
use crate::domain::{PriceBook, PriceDigest};
use async_trait::async_trait;
use nessa_agent_launch::protocol::TurnPrices;
use nessa_agent_launch::spec::EgressProvider;
use nessa_local_storage::{create_private_directory_tree_beneath, sync_directory, PrivateTempFile};
use nessa_model_egress::application::{PriceSource, PricesPending};
use nessa_model_egress::domain::PriceTable;
use nessa_model_egress::infrastructure::price_book;
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const HELD_PRICE_TABLES: usize = 8;
pub const MAX_PRICE_FILE_BYTES: usize = 1024 * 1024;

type HeldTables = VecDeque<(PriceDigest, Arc<PriceTable>)>;

#[derive(Clone)]
pub struct PriceFiles {
    namespace: PathBuf,
    held: Arc<Mutex<HeldTables>>,
}

impl PriceFiles {
    pub fn in_namespace(namespace: &Path) -> Self {
        Self {
            namespace: namespace.to_path_buf(),
            held: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    fn directory() -> PathBuf {
        Path::new("catalog").join("prices")
    }

    fn name(digest: PriceDigest) -> String {
        format!("{digest}.json")
    }

    fn path(&self, digest: PriceDigest) -> PathBuf {
        self.namespace
            .join(Self::directory())
            .join(Self::name(digest))
    }

    pub fn write(&self, book: &PriceBook) -> Result<(), String> {
        if read_book(&self.path(book.digest())).is_ok_and(|bytes| bytes == book.bytes()) {
            return Ok(());
        }
        let directory = Self::directory();
        create_private_directory_tree_beneath(&self.namespace, &directory)
            .map_err(|error| error.to_string())?;
        let mut file = PrivateTempFile::new_beneath(&self.namespace, &directory)
            .map_err(|error| error.to_string())?;
        file.as_file_mut()
            .write_all(book.bytes())
            .and_then(|()| file.as_file().sync_all())
            .map_err(|error| error.to_string())?;
        file.persist_beneath(&directory.join(Self::name(book.digest())))
            .map_err(|error| error.to_string())?;
        sync_directory(&self.namespace.join(directory)).map_err(|error| error.to_string())
    }

    pub fn read(&self, digest: PriceDigest) -> Result<PriceTable, String> {
        let bytes = read_book(&self.path(digest))?;
        if PriceDigest::of(&bytes) != digest {
            return Err("the price file does not hold the table its name gives".into());
        }
        let text = std::str::from_utf8(&bytes).map_err(|error| error.to_string())?;
        price_book::load(text).map_err(|error| error.to_string())
    }

    fn held(&self, digest: PriceDigest) -> Option<Arc<PriceTable>> {
        let held = self
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        held.iter()
            .find(|(named, _)| *named == digest)
            .map(|(_, table)| Arc::clone(table))
    }

    fn hold(&self, digest: PriceDigest, table: Arc<PriceTable>) {
        let mut held = self
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.iter().any(|(named, _)| *named == digest) {
            return;
        }
        if held.len() == HELD_PRICE_TABLES {
            held.pop_front();
        }
        held.push_back((digest, table));
    }
}

fn read_book(path: &Path) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|error| match error.kind() {
        ErrorKind::NotFound => "no price file has that digest".to_owned(),
        _ => error.to_string(),
    })?;
    let mut bytes = Vec::new();
    file.take(MAX_PRICE_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > MAX_PRICE_FILE_BYTES {
        return Err("the price file is larger than a price book may be".into());
    }
    Ok(bytes)
}

#[async_trait]
impl PriceSource for PriceFiles {
    async fn for_turn(&self, turn: &TurnPrices) -> Result<Arc<PriceTable>, PricesPending> {
        let Some(digest) = PriceDigest::parse_hex(&turn.digest) else {
            tracing::warn!(digest = %turn.digest, "a turn names a price digest that is not one");
            return Err(PricesPending);
        };
        if let Some(table) = self.held(digest) {
            return Ok(table);
        }
        let files = self.clone();
        let read = tokio::task::spawn_blocking(move || files.read(digest))
            .await
            .map_err(|error| {
                tracing::warn!(%digest, %error, "reading a turn's price table stopped");
                PricesPending
            })?;
        match read {
            Ok(table) => {
                let table = Arc::new(table);
                self.hold(digest, Arc::clone(&table));
                Ok(table)
            }
            Err(problem) => {
                tracing::warn!(%digest, %problem, "a turn's price table cannot be read");
                Err(PricesPending)
            }
        }
    }
}

pub struct TurnPriceStamps {
    catalog: Arc<dyn CatalogReader>,
    files: PriceFiles,
}

impl TurnPriceStamps {
    pub fn new(catalog: Arc<dyn CatalogReader>, files: PriceFiles) -> Self {
        Self { catalog, files }
    }

    pub fn stamp(&self, provider: EgressProvider, model: &str) -> Result<TurnPrices, StampRefused> {
        let snapshot = self.catalog.current();
        let book = snapshot.prices();
        if book.table().model(provider, model).is_none() {
            return Err(StampRefused::ModelUnpriced);
        }
        self.files.write(book).map_err(StampRefused::Unwritten)?;
        Ok(TurnPrices {
            digest: book.digest().hex(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StampRefused {
    ModelUnpriced,
    Unwritten(String),
}
