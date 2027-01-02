use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use nessa_browser_contracts::caps::MAX_HISTORY_ENTRIES;
use nessa_browser_contracts::everyday::{
    DownloadHandoff, DownloadId, DownloadRecord, DownloadRegistry, Found, History, HistoryStack,
    HistoryStore, Journal, Listed, PermissionAnswer, Recorded, SavedDownload, SiteOrigin,
    SitePermissionStore, SitePrompt,
};
use nessa_browser_contracts::identity::TabId;
use nessa_browser_contracts::page::PageUrl;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::menu::{Armed, MenuLine};
use super::message::Settle;

const MAX_TITLE: usize = 300;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Saving,
    Saved,
    Failed,
    Canceled,
}

struct DownloadRow {
    id: DownloadId,
    phase: Phase,
    name: String,
    destination: Option<String>,
    source: Option<String>,
    private: bool,
}

struct PendingAsk {
    request: String,
    origin: SiteOrigin,
    prompt: SitePrompt,
    private: bool,
}

enum StackMove {
    Same,
    Moved,
    Pushed,
}

pub(in crate::preview_pane) struct EverydayStores {
    path: Option<PathBuf>,
    held: bool,
    next_id: u64,
    downloads: Vec<DownloadRow>,
    permissions: BTreeMap<(SiteOrigin, SitePrompt), PermissionAnswer>,
    private_permissions: BTreeMap<(SiteOrigin, SitePrompt), PermissionAnswer>,
    tabs: BTreeMap<TabId, History>,
    private_tabs: BTreeMap<TabId, History>,
    journal: Journal,
    private_journal: Journal,
    private_views: usize,
    pending: BTreeMap<String, PendingAsk>,
    armed: BTreeMap<String, Armed>,
    menu_nonce: u64,
    menu_open: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadWire {
    pub id: String,
    pub name: String,
    pub state: String,
    pub can_open: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionWire {
    pub prompt: String,
    pub answer: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Travel {
    Back,
    Forward,
}

enum Unread {
    Damaged,
    Refused(std::io::Error),
}

fn aside(path: &Path) -> PathBuf {
    path.with_extension("unread.json")
}

fn unfinished(path: &Path) -> PathBuf {
    path.with_extension("json.tmp")
}

fn set_aside(path: &Path, reason: Unread) -> bool {
    let kept = aside(path);
    let moved = match reason {
        Unread::Damaged => fs::rename(path, &kept),
        Unread::Refused(error) => Err(error),
    };
    match moved {
        Ok(()) => {
            tracing::error!(
                target: "nessa.browser",
                kept = %kept.display(),
                "the browser's history file was damaged; it was kept aside and a new one was started"
            );
            true
        }
        Err(error) => {
            tracing::error!(
                target: "nessa.browser",
                file = %path.display(),
                %error,
                "the browser's history file could not be read; it is left alone and nothing is saved until Nessa reopens"
            );
            false
        }
    }
}

fn remove(path: &Path) -> bool {
    match fs::remove_file(path) {
        Ok(()) => true,
        Err(error) => error.kind() == ErrorKind::NotFound,
    }
}

pub(in crate::preview_pane) enum SettleOrAsk {
    Settle(Settle),
    Ask,
    Held,
}

impl EverydayStores {
    pub(in crate::preview_pane) fn new() -> Self {
        Self {
            path: None,
            held: false,
            next_id: 1,
            downloads: Vec::new(),
            permissions: BTreeMap::new(),
            private_permissions: BTreeMap::new(),
            tabs: BTreeMap::new(),
            private_tabs: BTreeMap::new(),
            journal: Journal::default(),
            private_journal: Journal::default(),
            private_views: 0,
            pending: BTreeMap::new(),
            armed: BTreeMap::new(),
            menu_nonce: 1,
            menu_open: false,
        }
    }

    pub(in crate::preview_pane) fn use_path(&mut self, path: PathBuf) {
        if self.path.as_ref() == Some(&path) {
            return;
        }
        let private_views = self.private_views;
        *self = Self::new();
        self.private_views = private_views;
        let read = self.load(&path);
        self.path = Some(path.clone());
        if let Err(reason) = read {
            self.held = !set_aside(&path, reason);
            self.save();
        }
    }

    #[must_use]
    pub(in crate::preview_pane) fn wipe(&mut self) -> bool {
        let removed = self.path.as_deref().is_none_or(remove);
        let forgotten = self.forget_unread() && removed;
        let path = self.path.clone();
        let held = self.held;
        let tabs = present_pages(&self.tabs);
        *self = Self::new();
        self.path = path;
        self.held = held;
        self.tabs = tabs;
        forgotten
    }

    pub(in crate::preview_pane) fn private_opened(&mut self) {
        self.private_views = self.private_views.saturating_add(1);
    }

    pub(in crate::preview_pane) fn private_closed(&mut self) {
        self.private_views = self.private_views.saturating_sub(1);
        if self.private_views == 0 {
            self.private_permissions.clear();
            self.private_tabs.clear();
            self.private_journal = Journal::default();
            self.downloads.retain(|row| !row.private);
            self.pending.retain(|_, ask| !ask.private);
        }
    }

    pub(in crate::preview_pane) fn start_download(
        &mut self,
        source: &str,
        name: &str,
        destination: Option<&str>,
        private: bool,
        canceled: bool,
    ) -> DownloadWire {
        let row = DownloadRow {
            id: self.mint_id(),
            phase: if canceled {
                Phase::Canceled
            } else {
                Phase::Saving
            },
            name: clean_name(name),
            destination: destination
                .filter(|path| !path.is_empty() && !path.contains('\0'))
                .map(str::to_owned),
            source: Some(source.to_owned()),
            private,
        };
        let wire = wire_of(&row);
        self.downloads.push(row);
        if !private {
            self.save();
        }
        wire
    }

    pub(in crate::preview_pane) fn finish_download(
        &mut self,
        source: &str,
        success: bool,
    ) -> Option<(DownloadWire, bool)> {
        let index = self
            .downloads
            .iter()
            .rposition(|row| row.phase == Phase::Saving && row.source.as_deref() == Some(source))?;
        let private = self.downloads[index].private;
        let id = self.downloads[index].id.clone();
        let destination = self.downloads[index].destination.clone();
        let name = self.downloads[index].name.clone();
        let status = if success {
            match destination
                .as_deref()
                .and_then(|path| DownloadHandoff::new(&name, path).ok())
            {
                Some(handoff) => DownloadRecord::Saved(handoff),
                None => DownloadRecord::Failed,
            }
        } else {
            DownloadRecord::Failed
        };
        self.record(id, status);
        if !private {
            self.save();
        }
        self.downloads
            .iter()
            .rfind(|row| row.source.as_deref() == Some(source))
            .map(|row| (wire_of(row), row.private))
    }

    pub(in crate::preview_pane) fn downloads(&self, private: bool) -> Vec<DownloadWire> {
        self.downloads
            .iter()
            .filter(|row| row.private == private)
            .map(wire_of)
            .collect()
    }

    pub(in crate::preview_pane) fn clear_download(
        &mut self,
        id: Option<&str>,
        private: bool,
    ) -> bool {
        let before = self.downloads.len();
        self.downloads.retain(|row| {
            if row.private != private {
                return true;
            }
            match id {
                Some(id) => row.id.as_str() != id,
                None => false,
            }
        });
        let changed = self.downloads.len() != before;
        if changed && !private {
            self.save();
        }
        changed
    }

    pub(in crate::preview_pane) fn saved_path(&self, id: &str, private: bool) -> Option<PathBuf> {
        let row = self.downloads.iter().find(|row| {
            row.private == private && row.id.as_str() == id && row.phase == Phase::Saved
        })?;
        let path = PathBuf::from(row.destination.as_deref()?);
        path.is_absolute().then_some(path)
    }

    pub(in crate::preview_pane) fn permission_rows(
        &self,
        origin: &str,
        private: bool,
    ) -> Vec<PermissionWire> {
        let Ok(origin) = SiteOrigin::parse(origin) else {
            return Vec::new();
        };
        self.permission_map(private)
            .iter()
            .filter(|((site, _), _)| site == &origin)
            .map(|((_, prompt), answer)| PermissionWire {
                prompt: prompt_name(*prompt).to_owned(),
                answer: answer_name(*answer).to_owned(),
            })
            .collect()
    }

    pub(in crate::preview_pane) fn decide(
        &mut self,
        key: &str,
        request: String,
        origin: SiteOrigin,
        prompt: SitePrompt,
        private: bool,
    ) -> SettleOrAsk {
        if self
            .pending
            .get(key)
            .is_some_and(|ask| ask.request == request)
        {
            return SettleOrAsk::Held;
        }
        match self.remembered(&origin, prompt, private) {
            Some(PermissionAnswer::Allow) => SettleOrAsk::Settle(Settle::Allow),
            Some(PermissionAnswer::Deny) => SettleOrAsk::Settle(Settle::Deny),
            None => {
                self.pending.insert(
                    key.to_owned(),
                    PendingAsk {
                        request,
                        origin,
                        prompt,
                        private,
                    },
                );
                SettleOrAsk::Ask
            }
        }
    }

    pub(in crate::preview_pane) fn remembered(
        &self,
        origin: &SiteOrigin,
        prompt: SitePrompt,
        private: bool,
    ) -> Option<PermissionAnswer> {
        self.permission_map(private)
            .get(&(origin.clone(), prompt))
            .copied()
    }

    pub(in crate::preview_pane) fn pending_request(&self, key: &str) -> Option<String> {
        self.pending.get(key).map(|ask| ask.request.clone())
    }

    pub(in crate::preview_pane) fn resolve(
        &mut self,
        key: &str,
        request: &str,
        answer: &str,
        current: Option<&str>,
    ) -> Option<(String, Settle)> {
        let pending = self.pending.get(key)?;
        if pending.request != request {
            return None;
        }
        let same = current
            .and_then(|text| SiteOrigin::parse(text).ok())
            .as_ref()
            == Some(&pending.origin);
        if !same {
            self.pending.remove(key);
            return None;
        }
        let settle = match answer {
            "allow" => Settle::Allow,
            "deny" => Settle::Deny,
            _ => return None,
        };
        let pending = self.pending.remove(key)?;
        let stored = match settle {
            Settle::Allow => PermissionAnswer::Allow,
            Settle::Deny => PermissionAnswer::Deny,
        };
        let private = pending.private;
        self.permission_map_mut(private)
            .insert((pending.origin, pending.prompt), stored);
        if !private {
            self.save();
        }
        Some((pending.request, settle))
    }

    pub(in crate::preview_pane) fn reset(&mut self, origin: &str, private: bool) -> bool {
        let Ok(origin) = SiteOrigin::parse(origin) else {
            return false;
        };
        let before = self.permission_map(private).len();
        self.permission_map_mut(private)
            .retain(|(site, _), _| site != &origin);
        let changed = self.permission_map(private).len() != before;
        if changed && !private {
            self.save();
        }
        changed
    }

    pub(in crate::preview_pane) fn note(
        &mut self,
        tab: Option<TabId>,
        url: &str,
        title: &str,
        private: bool,
        at: u64,
    ) -> bool {
        let Ok(page) = PageUrl::parse(url) else {
            return false;
        };
        let movement = match tab {
            Some(tab) => self.sync_tab(tab, page.clone(), private),
            None => StackMove::Pushed,
        };
        let title = clean_title(title);
        let changed = match movement {
            StackMove::Pushed => {
                self.journal_mut(private).visit(page.as_str(), &title, at);
                true
            }
            StackMove::Moved | StackMove::Same => {
                self.journal_mut(private).retitle(page.as_str(), &title)
            }
        };
        if !private && (changed || matches!(movement, StackMove::Moved)) {
            self.save();
        }
        changed
    }

    pub(in crate::preview_pane) fn search(&self, query: &str, private: bool) -> Found {
        self.journal_ref(private).search(query, 8)
    }

    pub(in crate::preview_pane) fn history(&self, query: &str, before: Option<u64>) -> Listed {
        self.journal.list(query, before)
    }

    pub(in crate::preview_pane) fn forget_visit(&mut self, id: u64) -> bool {
        let forgotten = self.journal.forget(id);
        if forgotten {
            self.save();
        }
        forgotten
    }

    #[must_use]
    pub(in crate::preview_pane) fn clear_history(&mut self) -> bool {
        self.journal.clear();
        self.tabs = present_pages(&self.tabs);
        let forgotten = self.forget_unread();
        self.save() && forgotten
    }

    fn forget_unread(&mut self) -> bool {
        let Some(path) = &self.path else {
            return true;
        };
        let forgotten = remove(&aside(path)) & remove(&unfinished(path));
        if self.held {
            self.held = !remove(path);
        }
        forgotten && !self.held
    }

    pub(in crate::preview_pane) fn can_travel(
        &self,
        tab: Option<TabId>,
        private: bool,
        travel: Travel,
    ) -> bool {
        let Some(tab) = tab else {
            return false;
        };
        let Some(history) = self.tab_ref(tab, private) else {
            return false;
        };
        let stack = history.stack();
        let Some(index) = stack.index() else {
            return false;
        };
        match travel {
            Travel::Back => index > 0,
            Travel::Forward => (index as usize) + 1 < stack.entries().len(),
        }
    }

    pub(in crate::preview_pane) fn travel(
        &mut self,
        tab: Option<TabId>,
        private: bool,
        travel: Travel,
    ) -> Option<String> {
        let tab = tab?;
        let page = {
            let history = self.tab_mut(tab, private);
            match travel {
                Travel::Back => history.back(),
                Travel::Forward => history.forward(),
            }
        }?;
        if !private {
            self.save();
        }
        Some(page.as_str().to_owned())
    }

    pub(in crate::preview_pane) fn kept(&self, tab: Option<TabId>, private: bool) -> HistoryStack {
        tab.and_then(|tab| self.tab_ref(tab, private))
            .cloned()
            .unwrap_or_default()
            .stack()
    }

    pub(in crate::preview_pane) fn title(&self, url: &PageUrl, private: bool) -> String {
        self.journal_ref(private)
            .title(url.as_str())
            .unwrap_or_default()
            .to_owned()
    }

    pub(in crate::preview_pane) fn arrived(
        &mut self,
        tab: Option<TabId>,
        private: bool,
        (mut pages, mut shown): (Vec<PageUrl>, usize),
        title: &str,
        visit: Option<u64>,
    ) -> bool {
        let Some(page) = pages.get(shown).cloned() else {
            return false;
        };
        let title = clean_title(title);
        let journal = self.journal_mut(private);
        let changed = if let Some(at) = visit {
            journal.visit(page.as_str(), &title, at);
            true
        } else {
            journal.retitle(page.as_str(), &title)
        };
        let moved = tab.is_some_and(|tab| {
            let was = self.kept(Some(tab), private);
            let left_out = shown.min(pages.len().saturating_sub(MAX_HISTORY_ENTRIES));
            pages.drain(..left_out);
            pages.truncate(MAX_HISTORY_ENTRIES);
            shown -= left_out;
            let now = History::restore(pages, Some(shown), was.omitted().max(left_out));
            let moved = now.stack() != was;
            *self.tab_mut(tab, private) = now;
            moved
        });
        if !private && (changed || moved) {
            self.save();
        }
        changed
    }

    pub(in crate::preview_pane) fn arm(
        &mut self,
        key: &str,
        lines: &[MenuLine],
    ) -> Vec<(String, MenuLine)> {
        self.armed.clear();
        self.menu_nonce = self.menu_nonce.wrapping_add(1);
        let nonce = self.menu_nonce;
        lines
            .iter()
            .cloned()
            .map(|line| {
                let id = format!("browser-menu-{nonce}-{}", line.id);
                self.armed.insert(
                    id.clone(),
                    Armed {
                        key: key.to_owned(),
                        command: line.command.clone(),
                    },
                );
                (id, line)
            })
            .collect()
    }

    pub(in crate::preview_pane) fn menu_is_open(&self) -> bool {
        self.menu_open
    }

    pub(in crate::preview_pane) fn open_menu(&mut self, lines: &[(String, MenuLine)]) -> bool {
        self.menu_open = lines.iter().all(|(id, _)| self.armed.contains_key(id));
        self.menu_open
    }

    pub(in crate::preview_pane) fn close_menu(&mut self) {
        self.menu_open = false;
    }

    pub(in crate::preview_pane) fn take_armed(&mut self, id: &str) -> Option<Armed> {
        self.armed.remove(id)
    }

    fn sync_tab(&mut self, tab: TabId, page: PageUrl, private: bool) -> StackMove {
        let history = self.tab_mut(tab, private);
        let stack = history.stack();
        if let Some(index) = stack.index() {
            let entries = stack.entries();
            let at = index as usize;
            if entries.get(at).map(PageUrl::as_str) == Some(page.as_str()) {
                return StackMove::Same;
            }
            if at > 0 && entries[at - 1].as_str() == page.as_str() {
                history.back();
                return StackMove::Moved;
            }
            if entries.get(at + 1).map(PageUrl::as_str) == Some(page.as_str()) {
                history.forward();
                return StackMove::Moved;
            }
        }
        history.push(page);
        StackMove::Pushed
    }

    fn mint_id(&mut self) -> DownloadId {
        loop {
            let text = format!("d{}", self.next_id);
            self.next_id = self.next_id.saturating_add(1);
            if let Ok(id) = DownloadId::parse(&text) {
                return id;
            }
        }
    }

    fn permission_map(
        &self,
        private: bool,
    ) -> &BTreeMap<(SiteOrigin, SitePrompt), PermissionAnswer> {
        if private {
            &self.private_permissions
        } else {
            &self.permissions
        }
    }

    fn permission_map_mut(
        &mut self,
        private: bool,
    ) -> &mut BTreeMap<(SiteOrigin, SitePrompt), PermissionAnswer> {
        if private {
            &mut self.private_permissions
        } else {
            &mut self.permissions
        }
    }

    fn journal_ref(&self, private: bool) -> &Journal {
        if private {
            &self.private_journal
        } else {
            &self.journal
        }
    }

    fn journal_mut(&mut self, private: bool) -> &mut Journal {
        if private {
            &mut self.private_journal
        } else {
            &mut self.journal
        }
    }

    fn tab_ref(&self, tab: TabId, private: bool) -> Option<&History> {
        let map = if private {
            &self.private_tabs
        } else {
            &self.tabs
        };
        map.get(&tab)
    }

    fn tab_mut(&mut self, tab: TabId, private: bool) -> &mut History {
        let map = if private {
            &mut self.private_tabs
        } else {
            &mut self.tabs
        };
        map.entry(tab).or_default()
    }

    fn load(&mut self, path: &Path) -> Result<(), Unread> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) if error.kind() == ErrorKind::InvalidData => return Err(Unread::Damaged),
            Err(error) => return Err(Unread::Refused(error)),
        };
        let value = serde_json::from_str::<Value>(&text).map_err(|_| Unread::Damaged)?;
        let root = value.as_object().ok_or(Unread::Damaged)?;
        if let Some(rows) = root.get("downloads").and_then(Value::as_array) {
            for row in rows {
                let Some(row) = parse_download(row) else {
                    continue;
                };
                if self.downloads.iter().any(|existing| existing.id == row.id) {
                    continue;
                }
                self.downloads.push(row);
            }
        }
        if let Some(rows) = root.get("permissions").and_then(Value::as_array) {
            for row in rows {
                if let Some((origin, prompt, answer)) = parse_permission(row) {
                    self.permissions.insert((origin, prompt), answer);
                }
            }
        }
        if let Some(rows) = root.get("tabs").and_then(Value::as_array) {
            for row in rows {
                if let Some((tab, history)) = parse_tab(row) {
                    self.tabs.insert(tab, history);
                }
            }
        }
        if let Some(journal) = root.get("journal") {
            self.journal =
                Journal::restore(journal, |url| PageUrl::parse(url).is_ok(), clean_title);
        }
        self.next_id = self
            .downloads
            .iter()
            .filter_map(|row| {
                row.id
                    .as_str()
                    .strip_prefix('d')
                    .and_then(|rest| rest.parse::<u64>().ok())
            })
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let whole = ["downloads", "permissions", "tabs"]
            .iter()
            .all(|section| root.get(*section).is_none_or(Value::is_array))
            && root
                .get("journal")
                .is_none_or(|journal| journal.get("visits").is_some_and(Value::is_array));
        whole.then_some(()).ok_or(Unread::Damaged)
    }

    fn save(&self) -> bool {
        if self.held {
            return false;
        }
        let Some(path) = &self.path else {
            return true;
        };
        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        let Ok(body) = serde_json::to_vec_pretty(&self.export()) else {
            return false;
        };
        let temporary = unfinished(path);
        let saved = fs::write(&temporary, body).is_ok() && fs::rename(&temporary, path).is_ok();
        if !saved {
            remove(&temporary);
        }
        saved
    }

    fn export(&self) -> Value {
        json!({
            "downloads": self.downloads.iter().filter(|row| !row.private).filter_map(export_download).collect::<Vec<_>>(),
            "permissions": self.permissions.iter().map(|((origin, prompt), answer)| json!({
                "origin": origin.as_str(),
                "prompt": prompt_name(*prompt),
                "answer": answer_name(*answer),
            })).collect::<Vec<_>>(),
            "tabs": self.tabs.iter().map(|(tab, history)| export_tab(*tab, history)).collect::<Vec<_>>(),
            "journal": self.journal.export(),
        })
    }
}

impl DownloadRegistry for EverydayStores {
    fn record(&mut self, id: DownloadId, status: DownloadRecord) -> Recorded {
        if let Some(row) = self.downloads.iter_mut().find(|row| row.id == id) {
            if row.phase != Phase::Saving {
                return Recorded::AlreadyStored;
            }
            match status {
                DownloadRecord::Saved(handoff) => {
                    row.phase = Phase::Saved;
                    row.name = handoff.suggested_name().to_owned();
                    row.destination = Some(handoff.destination().to_owned());
                }
                DownloadRecord::Failed => row.phase = Phase::Failed,
            }
            return Recorded::Stored;
        }
        let (phase, name, destination) = match status {
            DownloadRecord::Saved(handoff) => (
                Phase::Saved,
                handoff.suggested_name().to_owned(),
                Some(handoff.destination().to_owned()),
            ),
            DownloadRecord::Failed => (Phase::Failed, "download".to_owned(), None),
        };
        self.downloads.push(DownloadRow {
            id,
            phase,
            name,
            destination,
            source: None,
            private: false,
        });
        Recorded::Stored
    }

    fn saved(&self) -> Vec<SavedDownload> {
        self.downloads
            .iter()
            .filter(|row| !row.private && row.phase == Phase::Saved)
            .filter_map(|row| {
                let destination = row.destination.as_deref()?;
                let handoff = DownloadHandoff::new(&row.name, destination).ok()?;
                Some(SavedDownload::new(row.id.clone(), handoff))
            })
            .collect()
    }
}

impl HistoryStore for EverydayStores {
    fn push(&mut self, tab: TabId, page: PageUrl) {
        if !matches!(self.sync_tab(tab, page, false), StackMove::Same) {
            self.save();
        }
    }

    fn back(&mut self, tab: TabId) -> Option<PageUrl> {
        let url = self.travel(Some(tab), false, Travel::Back)?;
        PageUrl::parse(&url).ok()
    }

    fn forward(&mut self, tab: TabId) -> Option<PageUrl> {
        let url = self.travel(Some(tab), false, Travel::Forward)?;
        PageUrl::parse(&url).ok()
    }

    fn stack(&self, tab: TabId) -> nessa_browser_contracts::everyday::HistoryStack {
        self.tabs
            .get(&tab)
            .map(History::stack)
            .unwrap_or_else(|| History::default().stack())
    }
}

impl SitePermissionStore for EverydayStores {
    fn remember(&mut self, origin: SiteOrigin, prompt: SitePrompt, answer: PermissionAnswer) {
        self.permissions.insert((origin, prompt), answer);
        self.save();
    }

    fn answer(&self, origin: &SiteOrigin, prompt: SitePrompt) -> Option<PermissionAnswer> {
        self.permissions.get(&(origin.clone(), prompt)).copied()
    }
}

fn wire_of(row: &DownloadRow) -> DownloadWire {
    DownloadWire {
        id: row.id.as_str().to_owned(),
        name: row.name.clone(),
        state: match row.phase {
            Phase::Saving => "saving",
            Phase::Saved => "saved",
            Phase::Failed => "failed",
            Phase::Canceled => "canceled",
        }
        .to_owned(),
        can_open: row.phase == Phase::Saved
            && row
                .destination
                .as_deref()
                .is_some_and(|path| Path::new(path).is_absolute()),
    }
}

fn clean_name(name: &str) -> String {
    let trimmed = name
        .trim()
        .trim_matches(|character| character == '/' || character == '\\');
    let name = if trimmed.is_empty() {
        "download"
    } else {
        trimmed
    };
    name.chars().take(200).collect()
}

fn clean_title(title: &str) -> String {
    title
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_TITLE)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn prompt_name(prompt: SitePrompt) -> &'static str {
    super::menu::prompt_label(prompt)
}

fn answer_name(answer: PermissionAnswer) -> &'static str {
    match answer {
        PermissionAnswer::Allow => "allow",
        PermissionAnswer::Deny => "deny",
    }
}

fn parse_prompt(name: &str) -> Option<SitePrompt> {
    Some(match name {
        "camera" => SitePrompt::Camera,
        "microphone" => SitePrompt::Microphone,
        "location" => SitePrompt::Location,
        "notifications" => SitePrompt::Notifications,
        "clipboard" => SitePrompt::Clipboard,
        _ => return None,
    })
}

fn parse_answer(name: &str) -> Option<PermissionAnswer> {
    match name {
        "allow" => Some(PermissionAnswer::Allow),
        "deny" => Some(PermissionAnswer::Deny),
        _ => None,
    }
}

fn parse_download(value: &Value) -> Option<DownloadRow> {
    let id = DownloadId::parse(value.get("id")?.as_str()?).ok()?;
    let phase = match value.get("state")?.as_str()? {
        "saved" => Phase::Saved,
        "failed" => Phase::Failed,
        "canceled" => Phase::Canceled,
        _ => return None,
    };
    let name = clean_name(value.get("name")?.as_str()?);
    let destination = value
        .get("destination")
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty() && !path.contains('\0'))
        .map(str::to_owned);
    if phase == Phase::Saved {
        DownloadHandoff::new(&name, destination.as_deref()?).ok()?;
    }
    Some(DownloadRow {
        id,
        phase,
        name,
        destination,
        source: None,
        private: false,
    })
}

fn export_download(row: &DownloadRow) -> Option<Value> {
    if matches!(row.phase, Phase::Saving) {
        return None;
    }
    Some(json!({
        "id": row.id.as_str(),
        "state": match row.phase {
            Phase::Saved => "saved",
            Phase::Failed => "failed",
            Phase::Canceled => "canceled",
            Phase::Saving => return None,
        },
        "name": row.name,
        "destination": row.destination,
    }))
}

fn parse_permission(value: &Value) -> Option<(SiteOrigin, SitePrompt, PermissionAnswer)> {
    let origin = SiteOrigin::parse(value.get("origin")?.as_str()?).ok()?;
    let prompt = parse_prompt(value.get("prompt")?.as_str()?)?;
    let answer = parse_answer(value.get("answer")?.as_str()?)?;
    Some((origin, prompt, answer))
}

fn parse_tab(value: &Value) -> Option<(TabId, History)> {
    let tab = TabId::parse(value.get("id")?.as_str()?).ok()?;
    Some((
        tab,
        history_from(
            value.get("entries")?,
            value.get("index").and_then(Value::as_u64),
            value.get("omitted").and_then(Value::as_u64).unwrap_or(0),
        ),
    ))
}

fn present_pages(tabs: &BTreeMap<TabId, History>) -> BTreeMap<TabId, History> {
    tabs.iter()
        .map(|(tab, history)| {
            let stack = history.stack();
            let current = stack
                .index()
                .and_then(|index| stack.entries().get(index as usize).cloned());
            let kept = match current {
                Some(page) => History::restore(vec![page], Some(0), 0),
                None => History::default(),
            };
            (*tab, kept)
        })
        .collect()
}

fn history_from(entries: &Value, index: Option<u64>, omitted: u64) -> History {
    let mut pages = Vec::new();
    if let Some(entries) = entries.as_array() {
        for entry in entries {
            let Some(text) = entry.as_str() else {
                continue;
            };
            if let Ok(page) = PageUrl::parse(text) {
                pages.push(page);
            }
        }
    }
    let index = index.and_then(|index| usize::try_from(index).ok());
    History::restore(pages, index, usize::try_from(omitted).unwrap_or(usize::MAX))
}

fn export_tab(tab: TabId, history: &History) -> Value {
    let stack = history.stack();
    json!({
        "id": format!("web:{}", tab.number()),
        "entries": stack.entries().iter().map(|entry| entry.as_str()).collect::<Vec<_>>(),
        "index": stack.index(),
        "omitted": stack.omitted(),
    })
}
