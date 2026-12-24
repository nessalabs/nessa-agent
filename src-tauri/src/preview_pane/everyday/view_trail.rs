use nessa_browser_contracts::page::PageUrl;
use wry::WebView;

use super::store::Travel;

pub(super) const LISTS: bool = cfg!(target_os = "macos");

#[cfg(target_os = "macos")]
fn item(
    view: &WebView,
    travel: Travel,
    steps: usize,
) -> Option<objc2::rc::Retained<objc2_web_kit::WKBackForwardListItem>> {
    use wry::WebViewExtMacOS;
    let steps = isize::try_from(steps).ok()?;
    let at = match travel {
        Travel::Back => -steps,
        Travel::Forward => steps,
    };
    unsafe { view.webview().backForwardList().itemAtIndex(at) }
}

#[cfg(target_os = "macos")]
pub(super) fn pages(view: &WebView, travel: Travel) -> Vec<(usize, PageUrl, String)> {
    (1..)
        .map_while(|steps| item(view, travel, steps).map(|item| (steps, item)))
        .filter_map(|(steps, item)| {
            let (url, title) = unsafe { (item.URL().absoluteString()?, item.title()) };
            let url = PageUrl::parse(&url.to_string()).ok()?;
            Some((
                steps,
                url,
                title.map(|title| title.to_string()).unwrap_or_default(),
            ))
        })
        .collect()
}

#[cfg(target_os = "macos")]
pub(super) fn go(view: &WebView, travel: Travel, steps: usize) -> bool {
    use wry::WebViewExtMacOS;
    item(view, travel, steps).is_some_and(|item| {
        unsafe { view.webview().goToBackForwardListItem(&item) };
        true
    })
}

#[cfg(target_os = "macos")]
pub(super) fn settled(view: &WebView) -> Option<String> {
    use wry::WebViewExtMacOS;
    let web = view.webview();
    unsafe {
        if web.isLoading() {
            return None;
        }
        let here = web.backForwardList().currentItem()?;
        Some(here.URL().absoluteString()?.to_string())
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn settled(_: &WebView) -> Option<String> {
    None
}

#[cfg(not(target_os = "macos"))]
pub(super) fn pages(_: &WebView, _: Travel) -> Vec<(usize, PageUrl, String)> {
    Vec::new()
}

#[cfg(not(target_os = "macos"))]
pub(super) fn go(_: &WebView, _: Travel, _: usize) -> bool {
    false
}
