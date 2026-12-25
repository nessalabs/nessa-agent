use nessa_browser_contracts::everyday::ViewHistory;
use wry::WebView;

use super::store::Travel;

pub(in crate::preview_pane) const LISTS: bool = cfg!(target_os = "macos");

#[cfg(target_os = "macos")]
type Item = objc2::rc::Retained<objc2_web_kit::WKBackForwardListItem>;

#[derive(Default)]
pub(in crate::preview_pane) struct Seen {
    #[cfg(target_os = "macos")]
    items: Vec<(u64, Item)>,
    #[cfg(target_os = "macos")]
    last: u64,
}

#[cfg(target_os = "macos")]
impl Seen {
    fn number(&mut self, item: Item) -> u64 {
        let known = self.items.iter().find(|(_, seen)| *seen == item);
        if let Some((id, _)) = known {
            return *id;
        }
        self.last += 1;
        self.items.push((self.last, item));
        self.last
    }
}

#[cfg(target_os = "macos")]
pub(super) fn look(view: &WebView, seen: &mut Seen) -> ViewHistory {
    use nessa_browser_contracts::everyday::ViewEntry;
    use nessa_browser_contracts::page::PageUrl;
    use objc2_foundation::NSURL;
    use wry::WebViewExtMacOS;
    let web = view.webview();
    let list = unsafe { web.backForwardList() };
    let item = |at: isize| unsafe { list.itemAtIndex(at) };
    let page = |url: &NSURL| PageUrl::parse(&url.absoluteString()?.to_string()).ok();
    let mut items: Vec<Item> = (1..).map_while(|steps: isize| item(-steps)).collect();
    items.reverse();
    let at = items.len();
    items.extend((0..).map_while(item));
    let entries: Vec<ViewEntry> = items
        .into_iter()
        .map(|item| {
            let (url, asked, title) = unsafe { (item.URL(), item.initialURL(), item.title()) };
            ViewEntry {
                url: page(&url),
                asked: page(&asked),
                title: title.map(|title| title.to_string()).unwrap_or_default(),
                id: seen.number(item),
            }
        })
        .collect();
    seen.items
        .retain(|(id, _)| entries.iter().any(|entry| entry.id == *id));
    ViewHistory {
        entries,
        at,
        loading: unsafe { web.isLoading() },
    }
}

#[cfg(target_os = "macos")]
pub(super) fn go(view: &WebView, seen: &Seen, id: u64) {
    use wry::WebViewExtMacOS;
    if let Some((_, item)) = seen.items.iter().find(|(seen, _)| *seen == id) {
        unsafe { view.webview().goToBackForwardListItem(item) };
    }
}

#[cfg(target_os = "macos")]
pub(super) fn step(view: &WebView, travel: Travel) {
    use wry::WebViewExtMacOS;
    let web = view.webview();
    let _ = match travel {
        Travel::Back => unsafe { web.goBack() },
        Travel::Forward => unsafe { web.goForward() },
    };
}

#[cfg(not(target_os = "macos"))]
pub(super) fn look(_: &WebView, _: &mut Seen) -> ViewHistory {
    ViewHistory::default()
}

#[cfg(not(target_os = "macos"))]
pub(super) fn go(_: &WebView, _: &Seen, _: u64) {}

#[cfg(not(target_os = "macos"))]
pub(super) fn step(_: &WebView, _: Travel) {}
