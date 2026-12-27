use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tauri::Url;

pub const SCHEME: &str = "nessa-status";
pub const HTTP_HOST: &str = "nessa-status.localhost";
pub const FAILURE_PATH: &str = "/load-failure";

struct Page {
    app_started: bool,
    last_started: Url,
}

#[derive(Clone)]
pub struct Loads(Arc<Mutex<HashMap<String, Page>>>);

impl Loads {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(HashMap::new())))
    }

    pub fn observe(&self, label: &str, url: &str) {
        let Ok(url) = Url::parse(url) else {
            return;
        };
        if let Ok(mut pages) = self.0.lock() {
            let app_started =
                is_app_page(&url) || pages.get(label).is_some_and(|page| page.app_started);
            pages.insert(
                label.to_owned(),
                Page {
                    app_started,
                    last_started: url,
                },
            );
        }
    }

    pub fn unserved_page(&self, label: &str, configured_page: &str) -> Option<String> {
        if let Ok(pages) = self.0.lock() {
            if let Some(page) = pages.get(label) {
                if page.app_started || is_load_failure_page(&page.last_started, true) {
                    return None;
                }
                if page.last_started.as_str() != "about:blank" {
                    return Some(page.last_started.to_string());
                }
            }
        }
        Some(configured_page.to_owned())
    }
}

fn is_app_page(url: &Url) -> bool {
    matches!(
        (url.scheme(), url.host_str(), url.port()),
        ("tauri", Some("localhost"), None)
            | ("http", Some("tauri.localhost"), None)
            | (
                "http",
                Some("localhost" | "127.0.0.1" | "[::1]"),
                Some(1420)
            )
    )
}

pub fn is_load_failure_page(url: &Url, dev_server: bool) -> bool {
    if !dev_server || url.path() != FAILURE_PATH || url.port().is_some() {
        return false;
    }
    (url.scheme() == SCHEME && url.host_str() == Some("localhost"))
        || (url.scheme() == "http" && url.host_str() == Some(HTTP_HOST))
}
