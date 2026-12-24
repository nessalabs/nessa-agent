use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use nessa_browser_contracts::everyday::{TrailPage, TrailPlace};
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
};
use crate::preview_pane::{download, website, Action, BrowserChild};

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
    pub(in crate::preview_pane) fn travel_flags(&self) -> (bool, bool) {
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
            PageEvent::OpenTab(link) => self.run(MenuCommand::OpenTab(link.as_str().to_owned())),
            PageEvent::OpenPreview(link) => self.open_page(link.as_str(), true),
            PageEvent::Pressed => self.emit_input(None),
            PageEvent::Key(key) => self.emit_input(Some(key)),
        }
    }

    pub(in crate::preview_pane) fn note_visit(&self, url: &str, title: &str) {
        let at = nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
        let changed = self
            .everyday
            .borrow_mut()
            .note(self.tab, url, title, self.private, at);
        if changed && !self.private {
            let _ = self.window.emit(BROWSER_HISTORY, ());
        }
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
            EverydayQuery::Travel { direction, .. } => self.travel_to(&direction),
            EverydayQuery::Trail { direction, .. } => match direction_of(&direction) {
                None => EverydayAnswer::refused("Unknown direction"),
                Some(travel) => EverydayAnswer::Trail {
                    rows: self
                        .trail(travel)
                        .into_iter()
                        .map(|page| TrailRowWire {
                            url: page.url.as_str().to_owned(),
                            title: page.title,
                        })
                        .collect(),
                },
            },
            EverydayQuery::Leap {
                direction,
                steps,
                url,
                ..
            } => self.leap(&direction, steps, &url),
            EverydayQuery::HoldSwipes { held, .. } => {
                self.swipes.hold(&self.key, held);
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
        let Some(script) = settle_script(request, settle) else {
            return;
        };
        let _ = self.view.evaluate_script(&script);
    }

    fn show_menu(&self, page: &str, link: Option<PageUrl>, image: Option<PageUrl>) {
        let page = PageUrl::parse(page).ok();
        let (web_back, web_forward) = crate::preview_pane::history(&self.view, &Action::Read);
        let (store_back, store_forward) = self.travel_flags();
        let lines = menu_lines(&MenuTarget {
            can_back: web_back || store_back,
            can_forward: web_forward || store_forward,
            can_reload: page.is_some(),
            link,
            image,
            page,
        });
        let armed = self.everyday.borrow_mut().arm(&self.child_key(), &lines);
        let _ = popup_menu(&self.window, armed);
    }

    pub(in crate::preview_pane) fn run(&self, command: MenuCommand) {
        match command {
            MenuCommand::Back => self.go(Travel::Back),
            MenuCommand::Forward => self.go(Travel::Forward),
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

    fn go(&self, travel: Travel) {
        let (web_back, web_forward) = crate::preview_pane::history(&self.view, &Action::Read);
        let webview = match travel {
            Travel::Back => web_back,
            Travel::Forward => web_forward,
        };
        if webview {
            let action = match travel {
                Travel::Back => Action::Back,
                Travel::Forward => Action::Forward,
            };
            let _ = crate::preview_pane::history(&self.view, &action);
            return;
        }
        let Some(url) = self
            .everyday
            .borrow_mut()
            .travel(self.tab, self.private, travel)
        else {
            return;
        };
        let _ = self.view.load_url(&url);
    }

    fn travel_to(&self, direction: &str) -> EverydayAnswer {
        let Some(travel) = direction_of(direction) else {
            return EverydayAnswer::refused("Unknown direction");
        };
        let (web_back, web_forward) = crate::preview_pane::history(&self.view, &Action::Read);
        let webview = match travel {
            Travel::Back => web_back,
            Travel::Forward => web_forward,
        };
        if webview {
            return EverydayAnswer::Travel { url: None };
        }
        EverydayAnswer::Travel {
            url: self
                .everyday
                .borrow_mut()
                .travel(self.tab, self.private, travel),
        }
    }

    fn trail(&self, travel: Travel) -> Vec<TrailPage> {
        self.everyday.borrow().trail(
            self.tab,
            self.private,
            travel,
            view_trail::pages(&self.view, travel),
        )
    }

    fn leap(&self, direction: &str, steps: usize, url: &str) -> EverydayAnswer {
        let Some(travel) = direction_of(direction) else {
            return EverydayAnswer::refused("Unknown direction");
        };
        let page = steps
            .checked_sub(1)
            .and_then(|at| self.trail(travel).into_iter().nth(at))
            .filter(|page| page.url.as_str() == url);
        let Some(page) = page else {
            return EverydayAnswer::refused("The tab has moved to another page");
        };
        let loads = match page.place {
            TrailPlace::View(steps) => {
                if !view_trail::go(&self.view, travel, steps) {
                    return EverydayAnswer::refused("The tab has moved to another page");
                }
                None
            }
            TrailPlace::Kept => Some(page.url.as_str().to_owned()),
        };
        self.everyday
            .borrow_mut()
            .head_for(self.tab, self.private, travel, &page.url);
        EverydayAnswer::Travel { url: loads }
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

fn direction_of(text: &str) -> Option<Travel> {
    match text {
        "back" => Some(Travel::Back),
        "forward" => Some(Travel::Forward),
        _ => None,
    }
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
