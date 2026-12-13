//! The install's downloads, permission answers, and history.
//!
//! A record that does not parse is skipped. The rest of the file is kept.
//! Private history and private permission answers are not part of the file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use nessa_browser_contracts::everyday::{
    DownloadHandoff, DownloadId, DownloadRecord, DownloadRegistry, History, HistoryStore,
    PermissionAnswer, Recorded, SavedDownload, SiteOrigin, SitePermissionStore, SitePrompt,
};
use nessa_browser_contracts::identity::TabId;
use nessa_browser_contracts::page::PageUrl;
use serde::Serialize;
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

struct Visits {
    history: History,
    titles: BTreeMap<String, String>,
}

impl Visits {
    fn new() -> Self {
        Self {
            history: History::default(),
            titles: BTreeMap::new(),
        }
    }

    fn push(&mut self, page: PageUrl, title: &str) {
        let url = page.as_str().to_owned();
        self.history.push(page);
        let title = clean_title(title);
        if !title.is_empty() {
            self.titles.insert(url, title);
        }
        self.prune_titles();
    }

    fn prune_titles(&mut self) {
        let live: Vec<String> = self
            .history
            .stack()
            .entries()
            .iter()
            .map(|entry| entry.as_str().to_owned())
            .collect();
        self.titles
            .retain(|url, _| live.iter().any(|kept| kept == url));
    }
}

enum StackMove {
    Same,
    Moved,
    Pushed,
}

/// Downloads, answers, and visits for one install.
pub(in crate::preview_pane) struct EverydayStores {
    path: Option<PathBuf>,
    next_id: u64,
    downloads: Vec<DownloadRow>,
    permissions: BTreeMap<(SiteOrigin, SitePrompt), PermissionAnswer>,
    private_permissions: BTreeMap<(SiteOrigin, SitePrompt), PermissionAnswer>,
    tabs: BTreeMap<TabId, History>,
    private_tabs: BTreeMap<TabId, History>,
    visits: Visits,
    private_visits: Visits,
    private_views: usize,
    pending: BTreeMap<String, PendingAsk>,
    armed: BTreeMap<String, Armed>,
    menu_nonce: u64,
}

/// A download row the panel shows. The path stays in the store.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadWire {
    pub id: String,
    pub name: String,
    pub state: String,
    pub can_open: bool,
}

/// A remembered answer for one prompt.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionWire {
    pub prompt: String,
    pub answer: String,
}

/// One visit the address field can offer.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitWire {
    pub url: String,
    pub title: String,
}

/// Visits matching a query, and how many older visits were dropped.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryWire {
    pub visits: Vec<VisitWire>,
    pub omitted: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::preview_pane) enum Travel {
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
            visits: Visits::new(),
            private_visits: Visits::new(),
            private_views: 0,
            pending: BTreeMap::new(),
            armed: BTreeMap::new(),
            menu_nonce: 1,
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
        *self = Self::new();
        self.path = path;
    }

    pub(in crate::preview_pane) fn private_opened(&mut self) {
        self.private_views = self.private_views.saturating_add(1);
    }

    pub(in crate::preview_pane) fn private_closed(&mut self) {
        self.private_views = self.private_views.saturating_sub(1);
        if self.private_views == 0 {
            self.private_permissions.clear();
            self.private_tabs.clear();
            self.private_visits = Visits::new();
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
    ) {
        let Ok(page) = PageUrl::parse(url) else {
            return;
        };
        let movement = match tab {
            Some(tab) => self.sync_tab(tab, page.clone(), private),
            None => StackMove::Pushed,
        };
        let title = clean_title(title);
        let mut dirty = !matches!(movement, StackMove::Same);
        match movement {
            StackMove::Pushed => self.visits_mut(private).push(page, &title),
            StackMove::Same | StackMove::Moved => {
                if !title.is_empty() {
                    let visits = self.visits_mut(private);
                    if visits.titles.get(url) != Some(&title) {
                        visits.titles.insert(url.to_owned(), title);
                        dirty = true;
                    }
                }
            }
        }
        if !private && dirty {
            self.save();
        }
    }

    pub(in crate::preview_pane) fn search(&self, query: &str, private: bool) -> HistoryWire {
        let visits = self.visits_ref(private);
        let stack = visits.history.stack();
        let needle = query.trim().to_lowercase();
        let mut found = Vec::new();
        if !needle.is_empty() {
            for page in stack.entries().iter().rev() {
                let url = page.as_str();
                let title = visits.titles.get(url).map(String::as_str).unwrap_or("");
                if url.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle) {
                    found.push(VisitWire {
                        url: url.to_owned(),
                        title: title.to_owned(),
                    });
                    if found.len() == 8 {
                        break;
                    }
                }
            }
        }
        HistoryWire {
            visits: found,
            omitted: stack.omitted(),
        }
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

    fn visits_ref(&self, private: bool) -> &Visits {
        if private {
            &self.private_visits
        } else {
            &self.visits
        }
    }

    fn visits_mut(&mut self, private: bool) -> &mut Visits {
        if private {
            &mut self.private_visits
        } else {
            &mut self.visits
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
        if let Some(visits) = root.get("visits") {
            self.visits = parse_visits(visits);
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
            "visits": export_visits(&self.visits),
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
        self.note(Some(tab), page.as_str(), "", false);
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

fn parse_visits(value: &Value) -> Visits {
    let mut pages = Vec::new();
    let mut titles = BTreeMap::new();
    if let Some(entries) = value.get("entries").and_then(Value::as_array) {
        for entry in entries {
            let Some(url) = entry.get("url").and_then(Value::as_str) else {
                continue;
            };
            let Ok(page) = PageUrl::parse(url) else {
                continue;
            };
            let title = clean_title(entry.get("title").and_then(Value::as_str).unwrap_or(""));
            if !title.is_empty() {
                titles.insert(page.as_str().to_owned(), title);
            }
            pages.push(page);
        }
    }
    let omitted = value.get("omitted").and_then(Value::as_u64).unwrap_or(0);
    let mut visits = Visits {
        history: History::restore(pages, None, usize::try_from(omitted).unwrap_or(usize::MAX)),
        titles,
    };
    visits.prune_titles();
    visits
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

fn export_visits(visits: &Visits) -> Value {
    let stack = visits.history.stack();
    json!({
        "entries": stack.entries().iter().map(|entry| json!({
            "url": entry.as_str(),
            "title": visits.titles.get(entry.as_str()).cloned().unwrap_or_default(),
        })).collect::<Vec<_>>(),
        "omitted": stack.omitted(),
    })
}
