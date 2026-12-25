use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use nessa_cloud_contract::PageReach;
use url::Url;

use super::Page;

pub fn link(page: &Page, title: Option<&str>) -> String {
    match (page.reach, title, Url::parse(&page.url)) {
        (PageReach::Private, Some(title), Ok(mut url)) if !title.trim().is_empty() => {
            let words: Vec<&str> = title.split_whitespace().collect();
            url.set_fragment(Some(&words.join("-").replace('\\', "%5C")));
            url.into()
        }
        _ => page.url.clone(),
    }
}

pub fn whole_link(url: &str, key: &[u8]) -> Option<String> {
    let mut url = Url::parse(url).ok()?;
    url.set_fragment(Some(&format!("key={}", URL_SAFE_NO_PAD.encode(key))));
    Some(url.into())
}

pub fn public_address(service: &Url, name: &str, username: &str) -> Option<String> {
    let mut url = service.clone();
    let host = format!("{name}-{username}.{}", url.host_str()?);
    url.set_host(Some(&host)).ok()?;
    url.set_path("/");
    Some(url.into())
}

pub fn is_named(address: &str, name: &str, username: Option<&str>) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    let Some((held, _)) = url.host_str().and_then(|host| host.split_once('.')) else {
        return false;
    };
    let ending = username.map(|username| format!("-{username}"));
    match ending.and_then(|ending| held.strip_suffix(&ending)) {
        Some(held) => held == name,
        None => held
            .strip_prefix(name)
            .is_some_and(|rest| rest.len() > 1 && rest.starts_with('-')),
    }
}

pub fn is_made_as(address: &str, name: &str, username: Option<&str>) -> bool {
    let host = Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    username
        .zip(host)
        .is_some_and(|(username, host)| host.starts_with(&format!("{name}-{username}.")))
}

pub fn same_address(one: &str, other: &str) -> bool {
    match (Url::parse(one), Url::parse(other)) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}
