use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use nessa_browser_contracts::everyday::{
    missed, trail, DownloadHandoff, DownloadId, DownloadRecord, DownloadRegistry, History,
    HistoryStore, PermissionAnswer, Recorded, SavedDownload, SiteOrigin, SitePermissionStore,
    SitePrompt, TrailPage,
};
use nessa_browser_contracts::identity::TabId;
use nessa_browser_contracts::page::PageUrl;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::journal::{Found, Journal, Listed};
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

struct Heading {
    to: usize,
    url: String,
}

enum StackMove {
    Same,
    Moved,
    Pushed,
}

pub(in crate::preview_pane) struct EverydayStores {
    path: Option<PathBuf>,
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
    headings: BTreeMap<(bool, TabId), Heading>,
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

pub(in crate::preview_pane) enum SettleOrAsk {
    Settle(Settle),
    Ask,
    Held,
}

impl EverydayStores {
    pub(in crate::preview_pane) fn new() -> Self {
        Self {
            path: None,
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
            headings: BTreeMap::new(),
        }
    }

    pub(in crate::preview_pane) fn use_path(&mut self, path: PathBuf) {
        if self.path.as_ref() == Some(&path) {
            return;
        }
        let private_views = self.private_views;
        *self = Self::new();
        self.private_views = private_views;
        self.load(&path);
        self.path = Some(path);
    }

    pub(in crate::preview_pane) fn wipe(&mut self) {
        if let Some(path) = &self.path {
            let _ = fs::remove_file(path);
        }
        let path = self.path.clone();
        let tabs = present_pages(&self.tabs);
        *self = Self::new();
        self.path = path;
        self.tabs = tabs;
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
        match self
            .permission_map(private)
            .get(&(origin.clone(), prompt))
            .copied()
        {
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

    pub(in crate::preview_pane) fn clear_history(&mut self) {
        self.journal.clear();
        self.tabs = present_pages(&self.tabs);
        self.save();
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
        !ahead(&self.bound_for(tab, private), travel).is_empty()
    }

    pub(in crate::preview_pane) fn travel(
        &mut self,
        tab: Option<TabId>,
        private: bool,
        travel: Travel,
    ) -> Option<String> {
        let tab = tab?;
        let page = step(self.tab_mut(tab, private), travel)?;
        if !private {
            self.save();
        }
        Some(page.as_str().to_owned())
    }

    pub(in crate::preview_pane) fn trail(
        &self,
        tab: Option<TabId>,
        private: bool,
        travel: Travel,
        view: Vec<(usize, PageUrl, String)>,
    ) -> Vec<TrailPage> {
        let kept = tab.map(|tab| ahead(&self.bound_for(tab, private), travel));
        let mut pages = trail(view, kept.as_deref());
        for page in &mut pages {
            if page.title.is_empty() {
                page.title = self
                    .journal_ref(private)
                    .title(page.url.as_str())
                    .unwrap_or_default()
                    .to_owned();
            }
        }
        pages
    }

    pub(in crate::preview_pane) fn head_for(
        &mut self,
        tab: Option<TabId>,
        private: bool,
        travel: Travel,
        steps: usize,
    ) {
        let Some(tab) = tab else {
            return;
        };
        let mut bound = self.bound_for(tab, private);
        for _ in 0..steps {
            step(&mut bound, travel);
        }
        let stack = bound.stack();
        let (Some(to), Some(page)) = (stack.index(), current(&bound)) else {
            return;
        };
        let to = to as usize;
        let history = self.tab_mut(tab, private);
        if current(history).as_ref() == Some(&page) {
            walk(history, to);
            self.headings.remove(&(private, tab));
            if !private {
                self.save();
            }
        } else {
            let url = page.as_str().to_owned();
            self.headings.insert((private, tab), Heading { to, url });
        }
    }

    pub(in crate::preview_pane) fn stop_heading(&mut self, tab: Option<TabId>, private: bool) {
        if let Some(tab) = tab {
            self.headings.remove(&(private, tab));
        }
    }

    fn bound_for(&self, tab: TabId, private: bool) -> History {
        let mut history = self.tab_ref(tab, private).cloned().unwrap_or_default();
        if let Some(heading) = self.headings.get(&(private, tab)) {
            walk(&mut history, heading.to);
        }
        history
    }

    pub(in crate::preview_pane) fn catch_up(
        &mut self,
        tab: Option<TabId>,
        private: bool,
        url: &str,
        back: impl FnOnce() -> Vec<PageUrl>,
    ) {
        let (Some(tab), Ok(page)) = (tab, PageUrl::parse(url)) else {
            return;
        };
        if self.headings.contains_key(&(private, tab)) {
            return;
        }
        let history = self.tab_mut(tab, private);
        let known = [Travel::Back, Travel::Forward]
            .into_iter()
            .filter_map(|travel| ahead(history, travel).into_iter().next())
            .chain(current(history))
            .any(|near| near == page);
        let Some(last) = current(history).filter(|_| !known) else {
            return;
        };
        for page in missed(back(), &last) {
            history.push(page);
        }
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

    pub(in crate::preview_pane) fn take_armed(&mut self, id: &str) -> Option<Armed> {
        self.armed.remove(id)
    }

    fn sync_tab(&mut self, tab: TabId, page: PageUrl, private: bool) -> StackMove {
        let heading = self.headings.remove(&(private, tab));
        let history = self.tab_mut(tab, private);
        let stack = history.stack();
        if let Some(index) = stack.index() {
            let entries = stack.entries();
            let at = index as usize;
            if entries.get(at).map(PageUrl::as_str) == Some(page.as_str()) {
                if let Some(heading) = heading {
                    self.headings.insert((private, tab), heading);
                }
                return StackMove::Same;
            }
            if let Some(heading) = heading.filter(|heading| heading.url == page.as_str()) {
                walk(history, heading.to);
                return StackMove::Moved;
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

    fn load(&mut self, path: &Path) {
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            return;
        };
        let Some(root) = value.as_object() else {
            return;
        };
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
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                return;
            }
        }
        let Ok(body) = serde_json::to_vec_pretty(&self.export()) else {
            return;
        };
        let temporary = path.with_extension("json.tmp");
        if fs::write(&temporary, body).is_ok() {
            let _ = fs::rename(&temporary, path);
        }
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

fn step(history: &mut History, travel: Travel) -> Option<PageUrl> {
    match travel {
        Travel::Back => history.back(),
        Travel::Forward => history.forward(),
    }
}

fn walk(history: &mut History, to: usize) {
    while let Some(at) = history.stack().index().map(|index| index as usize) {
        let travel = match at.cmp(&to) {
            std::cmp::Ordering::Equal => return,
            std::cmp::Ordering::Greater => Travel::Back,
            std::cmp::Ordering::Less => Travel::Forward,
        };
        if step(history, travel).is_none() {
            return;
        }
    }
}

fn current(history: &History) -> Option<PageUrl> {
    let stack = history.stack();
    stack.entries().get(stack.index()? as usize).cloned()
}

fn ahead(history: &History, travel: Travel) -> Vec<PageUrl> {
    let stack = history.stack();
    let Some(at) = stack.index().map(|index| index as usize) else {
        return Vec::new();
    };
    match travel {
        Travel::Back => stack.entries()[..at].iter().rev().cloned().collect(),
        Travel::Forward => stack.entries()[at + 1..].to_vec(),
    }
}

fn present_pages(tabs: &BTreeMap<TabId, History>) -> BTreeMap<TabId, History> {
    tabs.iter()
        .map(|(tab, history)| {
            let kept = match current(history) {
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
