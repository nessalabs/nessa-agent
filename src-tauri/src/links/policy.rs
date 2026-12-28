use tauri::Url;

use crate::app_sandbox;

const DEV_SERVER_PORT: u16 = 1420;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Serving {
    Packaged,
    DevServer,
}

pub(super) fn serving() -> Serving {
    if cfg!(dev) {
        Serving::DevServer
    } else {
        Serving::Packaged
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Navigation {
    Allow,
    HandToBrowser,
    Refuse,
}

fn own_page(url: &Url, serving: Serving) -> bool {
    match (url.scheme(), url.host_str()) {
        ("tauri", Some("localhost")) => true,
        ("http", Some("tauri.localhost")) => url.port().is_none(),
        ("http", Some("localhost" | "127.0.0.1" | "[::1]")) => {
            serving == Serving::DevServer && url.port() == Some(DEV_SERVER_PORT)
        }
        _ => false,
    }
}

fn app_frame(url: &Url) -> bool {
    match (url.scheme(), url.host_str()) {
        (scheme, Some("localhost")) if scheme == app_sandbox::SCHEME => url.port().is_none(),
        ("http", Some(host)) if host == app_sandbox::HTTP_HOST => url.port().is_none(),
        ("about", None) => url.path() == "srcdoc",
        _ => false,
    }
}

pub fn decide(url: &Url, serving: Serving) -> Navigation {
    if own_page(url, serving)
        || app_frame(url)
        || crate::page_load::is_load_failure_page(url, serving == Serving::DevServer)
    {
        return Navigation::Allow;
    }
    match url.scheme() {
        "http" | "https" | "mailto" => Navigation::HandToBrowser,
        _ => Navigation::Refuse,
    }
}
