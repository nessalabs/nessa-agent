use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use nessa_agent_launch::spec::EgressProvider;
use nessa_timer::clock;
use ring::digest;

use super::gateway::{KeyModels, ModelGateway};
use super::keys::{ModelKeys, ProviderKey};

const LISTED_FOR: Duration = Duration::from_secs(15 * 60);
const UNKNOWN_FOR: Duration = Duration::from_secs(60);
const MAX_HELD: usize = 1024;

type Slot = (String, String, EgressProvider);

struct Held {
    key: [u8; 32],
    models: Arc<KeyModels>,
    until: clock::Instant,
}

pub struct KeyModelLists {
    keys: Arc<dyn ModelKeys>,
    providers: Vec<Arc<dyn ModelGateway>>,
    held: Mutex<HashMap<Slot, Arc<tokio::sync::Mutex<Option<Held>>>>>,
}

impl KeyModelLists {
    pub fn new(keys: Arc<dyn ModelKeys>, providers: Vec<Arc<dyn ModelGateway>>) -> Self {
        Self {
            keys,
            providers,
            held: Mutex::default(),
        }
    }

    pub async fn of(&self, org: &str, group: &str, provider: EgressProvider) -> Arc<KeyModels> {
        let unknown = || Arc::new(KeyModels::Unknown);
        let Some(gateway) = self.providers.iter().find(|at| at.provider() == provider) else {
            return unknown();
        };
        let slot = self.slot((org.to_owned(), group.to_owned(), provider));
        let mut held = slot.lock().await;
        let key = match self.keys.key(org, group, provider).await {
            Ok(Some(key)) => key,
            Ok(None) => return unknown(),
            Err(error) => {
                tracing::warn!(%error, ?provider, "a model key could not be read to list its models");
                return unknown();
            }
        };
        let fingerprint = fingerprint(&key);
        if let Some(kept) = held
            .as_ref()
            .filter(|kept| kept.key == fingerprint && clock::now() < kept.until)
        {
            return Arc::clone(&kept.models);
        }
        let models = Arc::new(gateway.models(&key).await);
        let kept_for = match models.as_ref() {
            KeyModels::Listed(_) => LISTED_FOR,
            KeyModels::Unknown => UNKNOWN_FOR,
        };
        *held = Some(Held {
            key: fingerprint,
            models: Arc::clone(&models),
            until: clock::now() + kept_for,
        });
        models
    }

    fn slot(&self, at: Slot) -> Arc<tokio::sync::Mutex<Option<Held>>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.len() >= MAX_HELD && !held.contains_key(&at) {
            held.retain(|_, slot| Arc::strong_count(slot) > 1);
        }
        Arc::clone(held.entry(at).or_default())
    }
}

fn fingerprint(key: &ProviderKey) -> [u8; 32] {
    digest::digest(&digest::SHA256, key.expose().as_bytes())
        .as_ref()
        .try_into()
        .expect("SHA-256 is 32 bytes")
}

pub fn same_model(listed: &str, model: &str) -> bool {
    undated(listed) == undated(model)
        && (listed == model || undated(listed) == listed || undated(model) == model)
}

fn undated(model: &str) -> &str {
    let digits = |part: &str, length: usize| {
        part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if let Some((name, date)) = model.rsplit_once('-') {
        if digits(date, 8) {
            return name;
        }
    }
    let mut parts = model.rsplitn(4, '-');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(day), Some(month), Some(year), Some(name))
            if digits(day, 2) && digits(month, 2) && digits(year, 4) =>
        {
            name
        }
        _ => model,
    }
}
