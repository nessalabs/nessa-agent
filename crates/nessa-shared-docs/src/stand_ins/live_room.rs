use nessa_cloud_contract::{
    ChangePart, EndReason, Held, KeyRef, LiveContent, LiveHost, LiveLimits, LiveMessage, LivePage,
    LivePerson, LiveRefusal, Mode, PageRole, Person, SavedContent, UploadedContent,
};
use std::collections::HashMap;
use tokio::sync::mpsc;

pub(super) const LIMITS: LiveLimits = LiveLimits {
    change_bytes: 262_144,
    signal_bytes: 4_096,
    signals_per_second: 30,
};

pub(super) struct Kept {
    order: u64,
    request: String,
    by: Person,
    part: ChangePart,
    content: LiveContent,
}

pub(super) struct Line {
    pub(super) connection: String,
    pub(super) person: Person,
    pub(super) role: PageRole,
    pub(super) out: mpsc::Sender<LiveMessage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeavesOut {
    AndSaysSo,
    Silently,
}

pub(super) struct Room {
    pub(super) id: String,
    pub(super) mode: Mode,
    pub(super) key: Option<KeyRef>,
    pub(super) generation: u64,
    pub(super) head: u64,
    pub(super) begins: u64,
    pub(super) changes: Vec<Kept>,
    pub(super) saved: Option<SavedContent>,
    pub(super) contents: HashMap<String, Vec<u8>>,
    pub(super) placed: HashMap<(String, String), u64>,
    pub(super) lines: Vec<Line>,
    pub(super) term: u64,
    pub(super) is_old: bool,
    pub(super) leaves_out: Option<LeavesOut>,
}

pub(super) struct Sent {
    pub(super) request: String,
    pub(super) part: ChangePart,
    pub(super) content: LiveContent,
}

fn may_edit(role: PageRole) -> bool {
    matches!(role, PageRole::Edit | PageRole::Build | PageRole::Owner)
}

pub(super) fn name(person: &Person) -> String {
    match person {
        Person::Account { account } => account.clone(),
        Person::Guest { guest } => guest.clone(),
    }
}

impl Room {
    pub(super) fn new(id: String, mode: Mode) -> Self {
        Self {
            id,
            mode,
            key: None,
            generation: 1,
            head: 0,
            begins: 0,
            changes: Vec::new(),
            saved: None,
            contents: HashMap::new(),
            placed: HashMap::new(),
            lines: Vec::new(),
            term: 0,
            is_old: false,
            leaves_out: None,
        }
    }

    pub(super) fn host(&self) -> Option<LiveHost> {
        let first = self.lines.iter().find(|line| may_edit(line.role))?;
        Some(LiveHost {
            connection: first.connection.clone(),
            term: self.term,
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.saved.is_none() && self.changes.is_empty()
    }

    fn people(&self) -> Vec<LivePerson> {
        let people = self.lines.iter().map(|line| LivePerson {
            connection: line.connection.clone(),
            who: line.person.clone(),
            name: name(&line.person),
            agent: None,
            role: line.role,
        });
        people.collect()
    }

    pub(super) fn tell_others(&mut self, but: &str, message: &LiveMessage) {
        self.lines
            .retain(|line| line.connection == but || line.out.try_send(message.clone()).is_ok());
    }

    pub(super) fn join(&mut self, line: Line, held: Option<Held>, page: LivePage) {
        let host = self.host();
        let me = line.connection.clone();
        let out = line.out.clone();
        let role = line.role;
        self.lines.push(line);
        if self.host() != host {
            self.term += 1;
        }
        let here = held.filter(|held| held.room == self.id && held.generation == self.generation);
        let start_over = here.is_none();
        let order = here.map_or(0, |held| held.order).max(self.begins);
        let through = self.saved.as_ref().map_or(0, |saved| saved.through);
        let saved = self.saved.clone().filter(|_| order < through);
        let left_out = self.leaves_out;
        let said = u64::from(left_out == Some(LeavesOut::AndSaysSo));
        let after = if saved.is_some() { through } else { order } + said;
        let people = self.people();
        let _gone = out.try_send(LiveMessage::Joined {
            you: me.clone(),
            page,
            role,
            saved,
            start_over,
            after,
            head: self.head,
            people: people.clone(),
            host: self.host(),
            limits: LIMITS,
        });
        let first = after + u64::from(left_out == Some(LeavesOut::Silently));
        for change in self.changes.iter().filter(|change| change.order > first) {
            let _gone = out.try_send(LiveMessage::Change {
                order: change.order,
                at_ms: 1,
                request_id: change.request.clone(),
                by: change.by.clone(),
                agent: None,
                part: change.part,
                content: change.content.clone(),
            });
        }
        if let Some(person) = people.into_iter().find(|one| one.connection == me) {
            self.tell_others(&me, &LiveMessage::PersonHere { person });
        }
    }

    pub(super) fn change(&mut self, connection: &str, sent: Sent) -> Result<u64, LiveRefusal> {
        let message = String::new();
        let line = self.lines.iter().find(|line| line.connection == connection);
        let Some(by) = line.filter(|line| may_edit(line.role) && !self.is_old) else {
            return Err(LiveRefusal::Forbidden { message });
        };
        let by = by.person.clone();
        let id = (name(&by), sent.request.clone());
        if let Some(order) = self.placed.get(&id) {
            return Ok(*order);
        }
        match (&sent.content, &self.key, self.mode) {
            (LiveContent::Open { .. }, _, Mode::Public) => {}
            (LiveContent::Locked { key, .. }, Some(newest), Mode::Private) if key == newest => {}
            (LiveContent::Locked { .. }, Some(newest), Mode::Private) => {
                return Err(LiveRefusal::KeyReplaced {
                    message,
                    newest: newest.version,
                });
            }
            _ => {
                return Err(LiveRefusal::InvalidRequest {
                    message,
                    field: None,
                });
            }
        }
        self.head += 1;
        self.placed.insert(id, self.head);
        let told = LiveMessage::Change {
            order: self.head,
            at_ms: 1,
            request_id: sent.request.clone(),
            by: by.clone(),
            agent: None,
            part: sent.part,
            content: sent.content.clone(),
        };
        self.changes.push(Kept {
            order: self.head,
            request: sent.request,
            by,
            part: sent.part,
            content: sent.content,
        });
        self.tell_others(connection, &told);
        Ok(self.head)
    }

    pub(super) fn everything_stored(&self) -> Vec<Vec<u8>> {
        let changes = self.changes.iter();
        changes
            .map(|change| super::live::stored(&change.content))
            .chain(self.contents.values().cloned())
            .collect()
    }

    pub(super) fn has(&self, content: &UploadedContent) -> bool {
        self.contents.contains_key(&content.digest)
    }

    pub(super) fn save(
        &mut self,
        connection: &str,
        as_host: u64,
        saved: SavedContent,
    ) -> Result<(), LiveRefusal> {
        let message = String::new();
        let is_host = self
            .host()
            .is_some_and(|host| host.connection == connection && host.term == as_host);
        if !is_host {
            return Err(LiveRefusal::HostChanged { message });
        }
        if !self.has(&saved.content) {
            return Err(LiveRefusal::ContentMissing { message });
        }
        if saved.key != self.key || saved.through > self.head {
            return Err(LiveRefusal::InvalidRequest {
                message,
                field: None,
            });
        }
        self.changes.retain(|change| change.order > saved.through);
        self.saved = Some(saved);
        Ok(())
    }

    pub(super) fn put_back_unsaved(&mut self) {
        self.generation += 1;
        self.begins = self.head + 1;
        self.head = self.begins;
        for change in &mut self.changes {
            self.head += 1;
            change.order = self.head;
        }
        self.end(EndReason::Replaced);
    }

    pub(super) fn end(&mut self, reason: EndReason) {
        for line in std::mem::take(&mut self.lines) {
            let _gone = line.out.try_send(LiveMessage::Ended { reason });
        }
    }

    pub(super) fn leave(&mut self, connection: &str) {
        let host = self.host();
        let before = self.lines.len();
        self.lines.retain(|line| line.connection != connection);
        if self.lines.len() == before {
            return;
        }
        if self.host() != host {
            self.term += 1;
            let host = self.host();
            self.tell_others("", &LiveMessage::Host { host });
        }
        let connection = connection.to_owned();
        self.tell_others("", &LiveMessage::PersonGone { connection });
    }
}
