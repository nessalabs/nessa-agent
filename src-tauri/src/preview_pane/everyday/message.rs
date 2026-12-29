use std::sync::atomic::{AtomicU64, Ordering};

use nessa_browser_contracts::everyday::SitePrompt;
use nessa_browser_contracts::page::PageUrl;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const MAX_BODY: usize = 2_048;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) enum PageEvent {
    Permission {
        request: String,
        prompt: SitePrompt,
    },
    Context {
        link: Option<PageUrl>,
        image: Option<PageUrl>,
    },
    OpenTab(PageUrl),
    OpenPreview(PageUrl),
    Pressed,
    Painted,
    Repainted,
    Key(PageKey),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::preview_pane) struct PageKey {
    pub code: PageKeyCode,
    pub meta_key: bool,
    pub ctrl_key: bool,
    pub shift_key: bool,
    pub alt_key: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(in crate::preview_pane) enum PageKeyCode {
    Escape,
    Enter,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) enum Settle {
    Allow,
    Deny,
}

pub(in crate::preview_pane) fn page_secret() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mixed = NEXT.fetch_add(1, Ordering::Relaxed) ^ u64::from(std::process::id());
        bytes[..8].copy_from_slice(&mixed.to_le_bytes());
    }
    hex(&bytes)
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

pub(in crate::preview_pane) fn page_script(channel: &str, settling: &str) -> String {
    let literal = |text: &str| serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned());
    include_str!("../../browser-page.js")
        .replace("__NESSA_CHANNEL__", &literal(channel))
        .replace("__NESSA_SETTLING__", &literal(settling))
        .replace("__NESSA_LONGEST__", &MAX_BODY.to_string())
}

pub(in crate::preview_pane) fn parse_page_message(
    page: &str,
    body: &str,
    channel: &str,
) -> Option<PageEvent> {
    if body.len() > MAX_BODY || channel.is_empty() || PageUrl::parse(page).is_err() {
        return None;
    }
    let value: Value = serde_json::from_str(body).ok()?;
    if value.get("channel")?.as_str()? != channel {
        return None;
    }
    let kind = value.get("kind")?.as_str()?;
    match kind {
        "permission" => {
            let request = request_id(value.get("request")?.as_str()?)?;
            let prompt = prompt_name(value.get("prompt")?.as_str()?)?;
            Some(PageEvent::Permission { request, prompt })
        }
        "context" => Some(PageEvent::Context {
            link: http_field(&value, "href"),
            image: http_field(&value, "image"),
        }),
        "openTab" => http_field(&value, "href").map(PageEvent::OpenTab),
        "openPreview" => http_field(&value, "href").map(PageEvent::OpenPreview),
        "pressed" => Some(PageEvent::Pressed),
        "painted" => Some(PageEvent::Painted),
        "repainted" => Some(PageEvent::Repainted),
        "key" => PageKey::deserialize(&value).ok().map(PageEvent::Key),
        _ => None,
    }
}

pub(in crate::preview_pane) fn settle_script(
    settling: &str,
    request: &str,
    settle: Settle,
) -> Option<String> {
    let request = request_id(request)?;
    let allow = matches!(settle, Settle::Allow);
    Some(format!(
        "window.nessaBrowserSettle?.({},{},{})",
        serde_json::to_string(settling).ok()?,
        serde_json::to_string(&request).ok()?,
        allow,
    ))
}

pub(in crate::preview_pane) fn save_image_script(url: &PageUrl) -> String {
    let literal = serde_json::to_string(url.as_str()).unwrap_or_else(|_| "\"\"".to_owned());
    format!(
        "(()=>{{const a=document.createElement('a');a.href={literal};a.download='';document.documentElement.append(a);a.click();a.remove()}})()"
    )
}

fn request_id(text: &str) -> Option<String> {
    if text.is_empty()
        || text.len() > 6
        || !text.bytes().all(|byte| byte.is_ascii_digit())
        || (text.len() > 1 && text.starts_with('0'))
    {
        return None;
    }
    Some(text.to_owned())
}

fn prompt_name(name: &str) -> Option<SitePrompt> {
    Some(match name {
        "camera" => SitePrompt::Camera,
        "microphone" => SitePrompt::Microphone,
        "location" => SitePrompt::Location,
        "notifications" => SitePrompt::Notifications,
        "clipboard" => SitePrompt::Clipboard,
        _ => return None,
    })
}

fn http_field(value: &Value, key: &str) -> Option<PageUrl> {
    let text = value.get(key)?.as_str()?;
    if text.is_empty() {
        return None;
    }
    PageUrl::parse(text).ok()
}
