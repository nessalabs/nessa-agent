use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use nessa_browser_contracts::everyday::{SwipeWay, TrailPlace, ViewHistory};
use nessa_browser_contracts::page::PageUrl;
use tauri::menu::{Menu, MenuItem};
use tauri::{Emitter, Manager, WebviewWindow, Wry};
use tauri_plugin_clipboard_manager::ClipboardExt;

use super::command::{EverydayAnswer, EverydayQuery, TrailRowWire};
use super::menu::{menu_lines, prompt_label, MenuCommand, MenuLine, MenuTarget};
use super::message::{
    parse_page_message, save_image_script, settle_script, PageEvent, PageKey, Settle,
};
use super::store::{EverydayStores, SettleOrAsk, Travel};
use super::view_trail;
use crate::host::{
    BROWSER_DOWNLOADS, BROWSER_HISTORY, BROWSER_INPUT, BROWSER_OPEN_TAB, BROWSER_PERMISSION,
    BROWSER_REPAINTED,
};
use crate::preview_pane::{download, snapshot, website, Action, BrowserChild};

pub(in crate::preview_pane) fn begin_download(
    stores: &Rc<RefCell<EverydayStores>>,
    window: &WebviewWindow,
    private: bool,
    url: String,
    destination: &mut PathBuf,
) -> bool {
    if website(&url).is_err() {
        return false;
    }
    let name = download::suggested_download_name(&url);
    let Some(path) = download::choose_save_path(&name) else {
        stores
            .borrow_mut()
            .start_download(&url, &name, None, private, true);
        publish_downloads(window, stores, private);
        return false;
    };
    match download::decide_download(&url, Some(path)) {
        download::DownloadDecision::Save(path) => {
            let text = path.to_string_lossy().into_owned();
            stores
                .borrow_mut()
                .start_download(&url, &name, Some(&text), private, false);
            publish_downloads(window, stores, private);
            *destination = path;
            true
        }
        download::DownloadDecision::Cancel => false,
    }
}

pub(in crate::preview_pane) fn end_download(
    stores: &Rc<RefCell<EverydayStores>>,
    window: &WebviewWindow,
    url: &str,
    success: bool,
) {
    let private = {
        let mut stores = stores.borrow_mut();
        let Some((_, private)) = stores.finish_download(url, success) else {
            return;
        };
        private
    };
    publish_downloads(window, stores, private);
}

fn publish_downloads(window: &WebviewWindow, stores: &Rc<RefCell<EverydayStores>>, private: bool) {
    let rows = stores.borrow().downloads(private);
    let _ = window.emit(
        BROWSER_DOWNLOADS,
        serde_json::json!({ "private": private, "rows": rows }),
    );
}

impl BrowserChild {
    fn travel_flags(&self) -> (bool, bool) {
        let stores = self.everyday.borrow();
        (
            stores.can_travel(self.tab, self.private, Travel::Back),
            stores.can_travel(self.tab, self.private, Travel::Forward),
        )
    }

    pub(in crate::preview_pane) fn on_page(&self, page: &str, body: &str) {
        let Some(event) = parse_page_message(page, body, &self.channel) else {
            return;
        };
        match event {
            PageEvent::Permission { request, prompt } => self.ask_permission(page, request, prompt),
            PageEvent::Context { link, image } => self.show_menu(page, link, image),
            PageEvent::OpenTab(link) => self.open_page(link.as_str(), false),
            PageEvent::OpenPreview(link) => self.open_page(link.as_str(), true),
            PageEvent::Pressed => self.emit_input(None),
            PageEvent::Painted => self.page_painted(),
            PageEvent::Repainted => {
                let _ = self.window.emit(
                    BROWSER_REPAINTED,
                    serde_json::json!({ "key": self.child_key() }),
                );
            }
            PageEvent::Key(key) => self.emit_input(Some(key)),
        }
    }

    pub(in crate::preview_pane) fn note_visit(&self, url: &str, title: &str) {
        let at = nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
        let changed = if view_trail::LISTS {
            let view = self.look();
            let shown = view
                .entries
                .get(view.at)
                .and_then(|entry| entry.url.as_ref());
            let title = if shown.is_some_and(|shown| shown.as_str() == url) {
                title
            } else {
                ""
            };
            let mut trail = self.trail.borrow_mut();
            let visit = trail.visited(&view).then_some(at);
            let Some(whole) = trail.whole(&view) else {
                return;
            };
            self.everyday
                .borrow_mut()
                .arrived(self.tab, self.private, whole, title, visit)
        } else {
            self.everyday
                .borrow_mut()
                .note(self.tab, url, title, self.private, at)
        };
        if changed && !self.private {
            let _ = self.window.emit(BROWSER_HISTORY, ());
        }
    }

    fn look(&self) -> ViewHistory {
        let view = view_trail::look(&self.view, &mut self.seen.borrow_mut());
        self.trail.borrow_mut().settle(&view);
        view
    }

    pub(in crate::preview_pane) fn ways(&self) -> (bool, bool) {
        if view_trail::LISTS {
            let view = self.look();
            let trail = self.trail.borrow();
            let some = |way| !trail.pages(&view, way).is_empty();
            return (some(SwipeWay::Back), some(SwipeWay::Forward));
        }
        let view = crate::preview_pane::history(&self.view, &Action::Read);
        let kept = self.travel_flags();
        (view.0 || kept.0, view.1 || kept.1)
    }

    pub(in crate::preview_pane) fn page_came(&self) {
        self.look();
    }

    pub(in crate::preview_pane) fn page_painted(&self) {
        if !self.painted.replace(true) {
            snapshot::opaque(&self.view, true);
        }
    }

    pub(in crate::preview_pane) fn picture(
        &self,
        full: bool,
    ) -> Option<tokio::sync::mpsc::Receiver<String>> {
        (self.painted.get() || !snapshot::SEES_THROUGH)
            .then(|| snapshot::take(&self.view, full))
            .flatten()
    }

    pub(in crate::preview_pane) fn forget_trail(&self) {
        let view = self.look();
        self.trail.borrow_mut().clear(&view);
    }

    pub(in crate::preview_pane) fn answer(&self, query: EverydayQuery) -> EverydayAnswer {
        match query {
            EverydayQuery::Downloads { .. } => EverydayAnswer::Downloads {
                rows: self.everyday.borrow().downloads(self.private),
            },
            EverydayQuery::OpenDownload { id, .. } => self.open_saved(&id, false),
            EverydayQuery::RevealDownload { id, .. } => self.open_saved(&id, true),
            EverydayQuery::ClearDownload { id, .. } => {
                self.everyday
                    .borrow_mut()
                    .clear_download(id.as_deref(), self.private);
                publish_downloads(&self.window, &self.everyday, self.private);
                EverydayAnswer::Ok
            }
            EverydayQuery::Permissions { origin, .. } => {
                let _ = origin;
                EverydayAnswer::Permissions {
                    rows: self
                        .everyday
                        .borrow()
                        .permission_rows(&self.current_origin(), self.private),
                }
            }
            EverydayQuery::Answer {
                request, answer, ..
            } => self.settle_permission(&request, &answer),
            EverydayQuery::Reset { origin, .. } => {
                let _ = origin;
                self.everyday
                    .borrow_mut()
                    .reset(&self.current_origin(), self.private);
                EverydayAnswer::Ok
            }
            EverydayQuery::Search { query, .. } => {
                let found = self.everyday.borrow().search(&query, self.private);
                EverydayAnswer::History {
                    visits: found.visits,
                    omitted: found.omitted,
                }
            }
            EverydayQuery::Travel { direction, .. } => loads(self.step(direction)),
            EverydayQuery::Trail { direction, .. } => EverydayAnswer::Trail {
                rows: self.pages(direction),
            },
            EverydayQuery::Leap {
                direction,
                steps,
                url,
                ..
            } => self.leap(direction, steps, &url),
            EverydayQuery::HoldSwipes { hold, .. } => {
                self.swipes.hold(&self.key, hold.map(Into::into));
                EverydayAnswer::Ok
            }
            EverydayQuery::Tap { tap, .. } => {
                self.host.tap_trackpad(tap);
                EverydayAnswer::Ok
            }
            EverydayQuery::ShowMenu { .. } => {
                self.show_menu(&self.page_address(), None, None);
                EverydayAnswer::Ok
            }
            EverydayQuery::HistoryList { .. }
            | EverydayQuery::ForgetVisit { .. }
            | EverydayQuery::ClearHistory => super::answer_history(&self.everyday, query),
        }
    }

    fn child_key(&self) -> String {
        self.key.clone()
    }

    fn ask_permission(
        &self,
        page: &str,
        request: String,
        prompt: nessa_browser_contracts::everyday::SitePrompt,
    ) {
        let Ok(origin) = nessa_browser_contracts::everyday::SiteOrigin::parse(page) else {
            return;
        };
        let previous = self.everyday.borrow().pending_request(&self.child_key());
        let decision = self.everyday.borrow_mut().decide(
            &self.child_key(),
            request.clone(),
            origin.clone(),
            prompt,
            self.private,
        );
        if let Some(previous) = previous {
            if previous != request {
                self.settle(&previous, Settle::Deny);
            }
        }
        match decision {
            SettleOrAsk::Held => {}
            SettleOrAsk::Settle(settle) => self.settle(&request, settle),
            SettleOrAsk::Ask => {
                let _ = self.window.emit(
                    BROWSER_PERMISSION,
                    serde_json::json!({
                        "key": self.child_key(),
                        "origin": origin.as_str(),
                        "prompt": prompt_label(prompt),
                        "request": request,
                    }),
                );
            }
        }
    }

    fn settle_permission(&self, request: &str, answer: &str) -> EverydayAnswer {
        let page = self.page_address();
        let Some((request, settle)) = self.everyday.borrow_mut().resolve(
            &self.child_key(),
            request,
            answer,
            Some(page.as_str()),
        ) else {
            return EverydayAnswer::refused("That permission is no longer waiting");
        };
        self.settle(&request, settle);
        EverydayAnswer::Ok
    }

    fn settle(&self, request: &str, settle: Settle) {
        let Some(script) = settle_script(&self.settling, request, settle) else {
            return;
        };
        let _ = self.view.evaluate_script(&script);
    }

    fn show_menu(&self, page: &str, link: Option<PageUrl>, image: Option<PageUrl>) {
        if self.everyday.borrow().menu_is_open() {
            return;
        }
        let page = PageUrl::parse(page).ok();
        let (can_back, can_forward) = self.ways();
        let lines = menu_lines(&MenuTarget {
            can_back,
            can_forward,
            can_reload: page.is_some(),
            link,
            image,
            page,
        });
        let armed = self.everyday.borrow_mut().arm(&self.child_key(), &lines);
        let window = self.window.clone();
        let everyday = self.everyday.clone();
        self.host.after_this_event(Box::new(move || {
            if !everyday.borrow_mut().open_menu(&armed) {
                return;
            }
            if let Err(error) = popup_menu(&window, armed) {
                tracing::warn!(target: "nessa.browser", %error, "the page's menu did not open");
            }
            everyday.borrow_mut().close_menu();
        }));
    }

    pub(in crate::preview_pane) fn run(&self, command: MenuCommand) -> Option<String> {
        match command {
            MenuCommand::Back => return self.step(Travel::Back),
            MenuCommand::Forward => return self.step(Travel::Forward),
            MenuCommand::Reload => {
                let _ = self.view.reload();
            }
            MenuCommand::Copy(text) => {
                let _ = self.window.app_handle().clipboard().write_text(text);
            }
            MenuCommand::OpenTab(url) => self.open_page(&url, false),
            MenuCommand::OpenExternal(url) => {
                if let Ok(url) = website(&url) {
                    let _ = self.host.open_externally(url.as_str());
                }
            }
            MenuCommand::SaveImage(url) => {
                if let Ok(url) = PageUrl::parse(&url) {
                    let _ = self.view.evaluate_script(&save_image_script(&url));
                }
            }
        }
        None
    }

    fn open_page(&self, url: &str, preview: bool) {
        if website(url).is_err() {
            return;
        }
        let _ = self.window.emit(
            BROWSER_OPEN_TAB,
            serde_json::json!({
                "key": self.child_key(),
                "url": url,
                "private": self.private,
                "preview": preview,
            }),
        );
    }

    fn emit_input(&self, key: Option<PageKey>) {
        let _ = self.window.emit(
            BROWSER_INPUT,
            serde_json::json!({ "key": self.child_key(), "press": key }),
        );
    }

    fn step(&self, travel: Travel) -> Option<String> {
        if view_trail::LISTS {
            return self.go(travel, 1, None).flatten();
        }
        let (web_back, web_forward) = crate::preview_pane::history(&self.view, &Action::Read);
        let (webview, action) = match travel {
            Travel::Back => (web_back, Action::Back),
            Travel::Forward => (web_forward, Action::Forward),
        };
        if webview {
            crate::preview_pane::history(&self.view, &action);
            return None;
        }
        self.everyday
            .borrow_mut()
            .travel(self.tab, self.private, travel)
    }

    fn go(&self, travel: Travel, steps: usize, url: Option<&str>) -> Option<Option<String>> {
        let view = self.look();
        let mut trail = self.trail.borrow_mut();
        let there = trail
            .pages(&view, way_of(travel))
            .into_iter()
            .nth(steps.checked_sub(1)?)?;
        if url.is_some_and(|url| url != there.url.as_str()) {
            return None;
        }
        let views = url.is_none() && trail.is_views_step(&view, way_of(travel));
        let page = trail.step(&view, way_of(travel), steps)?;
        Some(match page.place {
            TrailPlace::View(_) if views => {
                view_trail::step(&self.view, travel);
                None
            }
            TrailPlace::View(id) => {
                view_trail::go(&self.view, &self.seen.borrow(), id);
                None
            }
            TrailPlace::Kept => Some(page.url.as_str().to_owned()),
        })
    }

    fn pages(&self, travel: Travel) -> Vec<TrailRowWire> {
        let view = self.look();
        let everyday = self.everyday.borrow();
        self.trail
            .borrow()
            .pages(&view, way_of(travel))
            .into_iter()
            .map(|page| TrailRowWire {
                url: page.url.as_str().to_owned(),
                title: if page.title.is_empty() {
                    everyday.title(&page.url, self.private)
                } else {
                    page.title
                },
            })
            .collect()
    }

    fn leap(&self, travel: Travel, steps: usize, url: &str) -> EverydayAnswer {
        self.go(travel, steps, Some(url)).map_or_else(
            || EverydayAnswer::refused("The tab has moved to another page"),
            loads,
        )
    }

    fn open_saved(&self, id: &str, reveal: bool) -> EverydayAnswer {
        let Some(path) = self.everyday.borrow().saved_path(id, self.private) else {
            return EverydayAnswer::refused("That download is not on disk");
        };
        let result = if reveal {
            self.host.reveal_download(&path)
        } else {
            self.host.open_download(&path)
        };
        match result {
            Ok(()) => EverydayAnswer::Ok,
            Err(message) => EverydayAnswer::refused(message),
        }
    }

    fn page_address(&self) -> String {
        crate::preview_pane::current_url(&self.view).unwrap_or_default()
    }

    fn current_origin(&self) -> String {
        self.page_address()
    }
}

fn way_of(travel: Travel) -> SwipeWay {
    match travel {
        Travel::Back => SwipeWay::Back,
        Travel::Forward => SwipeWay::Forward,
    }
}

fn loads(url: Option<String>) -> EverydayAnswer {
    url.map_or(EverydayAnswer::Ok, |url| EverydayAnswer::Load { url })
}

fn popup_menu(window: &WebviewWindow, lines: Vec<(String, MenuLine)>) -> Result<(), String> {
    let app = window.app_handle();
    let menu = Menu::<Wry>::new(app).map_err(|error| error.to_string())?;
    let mut items = Vec::with_capacity(lines.len());
    for (id, line) in lines {
        items.push(
            MenuItem::with_id(app, id, line.label, line.enabled, None::<&str>)
                .map_err(|error| error.to_string())?,
        );
    }
    for item in &items {
        menu.append(item).map_err(|error| error.to_string())?;
    }
    window.popup_menu(&menu).map_err(|error| error.to_string())
}
