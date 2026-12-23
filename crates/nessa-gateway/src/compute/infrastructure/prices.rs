use std::{io::Write, path::PathBuf, time::Duration};

use async_trait::async_trait;
use nessa_compute::{
    domain::PriceList,
    infrastructure::{read_prices, MOST_PRICE_BYTES},
};
use nessa_https_archives::infrastructure::https_archives::install_tls_backend;
use nessa_local_storage::{create_directory, PrivateTempFile};
use nessa_timer::clock::{self, Instant};
use tokio::sync::Mutex;

use crate::compute::application::Prices;

pub const PUBLISHED_PRICES: &str =
    "https://raw.githubusercontent.com/nessalabs/nessa-agent/main/crates/nessa-compute/prices.json";
pub const GOOD_FOR: Duration = Duration::from_secs(24 * 60 * 60);
pub const TRY_AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);
const CALL_TIME: Duration = Duration::from_secs(8);

#[derive(Default)]
struct Held {
    list: Option<PriceList>,
    next: Option<Instant>,
}

pub struct DownloadedPrices {
    url: String,
    file: PathBuf,
    held: Mutex<Held>,
}

impl DownloadedPrices {
    pub fn new(url: String, file: PathBuf) -> Self {
        Self {
            url,
            file,
            held: Mutex::default(),
        }
    }

    async fn download(&self) -> Result<PriceList, String> {
        install_tls_backend();
        let client = reqwest::Client::builder()
            .timeout(CALL_TIME)
            .user_agent("Nessa")
            .build()
            .map_err(|error| error.to_string())?;
        let answer = client.get(&self.url).send().await;
        let mut answer = answer
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        while let Some(chunk) = answer.chunk().await.map_err(|error| error.to_string())? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MOST_PRICE_BYTES {
                return Err("the price list is too large".to_owned());
            }
        }
        let list = read_prices(&bytes).ok_or("the price list cannot be read")?;
        if let Err(error) = self.keep(bytes).await {
            tracing::warn!(%error, "the price list was not kept for later");
        }
        Ok(list)
    }

    async fn keep(&self, bytes: Vec<u8>) -> Result<(), String> {
        let file = self.file.clone();
        tokio::task::spawn_blocking(move || {
            let folder = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
            create_directory(folder)?;
            let mut kept = PrivateTempFile::new_in(folder)?;
            kept.as_file_mut().write_all(&bytes)?;
            kept.persist(&file)
        })
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
    }

    async fn kept(&self) -> Option<PriceList> {
        let file = self.file.clone();
        let read = tokio::task::spawn_blocking(move || std::fs::read(file)).await;
        read_prices(&read.ok()?.ok()?)
    }
}

#[async_trait]
impl Prices for DownloadedPrices {
    async fn read(&self) -> Option<PriceList> {
        let mut held = self.held.lock().await;
        if held.next.is_some_and(|next| clock::now() < next) {
            return held.list.clone();
        }
        let good_for = match self.download().await {
            Ok(list) => {
                held.list = Some(list);
                GOOD_FOR
            }
            Err(error) => {
                tracing::warn!(%error, "machine prices were not downloaded");
                if held.list.is_none() {
                    held.list = self.kept().await;
                }
                TRY_AGAIN_AFTER
            }
        };
        held.next = Some(clock::now() + good_for);
        held.list.clone()
    }
}
