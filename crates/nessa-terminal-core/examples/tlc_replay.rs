use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

use nessa_terminal_core::record::{
    self, Ack, Ask, Effect, FileState, RecordEvent, RecordState, ResumeCause, ResumePending,
    Retention, RowState, Step,
};

#[derive(Debug)]
enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Array,
    Object(BTreeMap<String, Json>),
}

impl Json {
    fn as_object(&self) -> Result<&BTreeMap<String, Json>, String> {
        match self {
            Self::Object(map) => Ok(map),
            _ => Err("expected JSON object".to_owned()),
        }
    }

    fn as_str(&self) -> Result<&str, String> {
        match self {
            Self::Str(s) => Ok(s.as_str()),
            _ => Err("expected JSON string".to_owned()),
        }
    }

    fn as_bool(&self) -> Result<bool, String> {
        match self {
            Self::Bool(b) => Ok(*b),
            _ => Err("expected JSON boolean".to_owned()),
        }
    }

    fn as_i64(&self) -> Result<i64, String> {
        match self {
            Self::Int(n) => Ok(*n),
            _ => Err("expected JSON integer".to_owned()),
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn parse(input: &'a str) -> Result<Json, String> {
        let mut parser = Self {
            bytes: input.as_bytes(),
            pos: 0,
        };
        let value = parser.parse_value()?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err(format!("trailing bytes at offset {}", parser.pos));
        }
        Ok(value)
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        let Some(b) = self.peek() else {
            return Err("unexpected end of JSON".to_owned());
        };
        match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(Json::Str),
            b't' => self.expect_literal(b"true", Json::Bool(true)),
            b'f' => self.expect_literal(b"false", Json::Bool(false)),
            b'n' => self.expect_literal(b"null", Json::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(format!("unexpected byte {} at offset {}", b, self.pos)),
        }
    }

    fn expect_literal(&mut self, literal: &[u8], value: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(literal) {
            self.pos += literal.len();
            Ok(value)
        } else {
            Err(format!("invalid literal at offset {}", self.pos))
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected object key at offset {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at offset {}", self.pos));
            }
            self.pos += 1;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(map));
                }
                _ => return Err(format!("expected ',' or '}}' at offset {}", self.pos)),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.pos += 1;
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array);
        }
        loop {
            let _ = self.parse_value()?;
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array);
                }
                _ => return Err(format!("expected ',' or ']' at offset {}", self.pos)),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err("unterminated escape sequence".to_owned());
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let Some(hex_slice) = self.bytes.get(self.pos..self.pos + 4) else {
                            return Err("truncated unicode escape".to_owned());
                        };
                        let hex = std::str::from_utf8(hex_slice)
                            .map_err(|_| "invalid unicode escape".to_owned())?;
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| "invalid hex in unicode escape".to_owned())?;
                        let ch = char::from_u32(code)
                            .ok_or_else(|| "invalid unicode scalar".to_owned())?;
                        out.push(ch);
                        self.pos += 4;
                    }
                    _ => return Err(format!("invalid escape '\\{}'", esc as char)),
                }
            } else {
                out.push(b as char);
            }
        }
        Err("unterminated JSON string".to_owned())
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid number bytes".to_owned())?;
        let value = slice
            .parse::<i64>()
            .map_err(|_| format!("invalid integer '{slice}'"))?;
        Ok(Json::Int(value))
    }
}

fn escape_json_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn get_field<'a>(obj: &'a BTreeMap<String, Json>, key: &str) -> Result<&'a Json, String> {
    obj.get(key).ok_or_else(|| format!("missing field '{key}'"))
}

struct ReplayHarness {
    record: RecordState<String>,
    step: i64,
    bound: bool,
    audit: String,
    noted: String,
    title: String,
    person: bool,
    stop: String,
    shown: String,
    last_shown_effect: Option<String>,
    asked: bool,
    accepted: bool,
    settled_ended: bool,
    title_seq: u64,
}

impl ReplayHarness {
    fn from_json(value: &Json) -> Result<Self, String> {
        let obj = value.as_object()?;
        let step = get_field(obj, "step")?.as_i64()?;
        let bound = get_field(obj, "bound")?.as_bool()?;
        let life = get_field(obj, "life")?.as_str()?;
        let pending_str = get_field(obj, "pending")?.as_str()?;
        let audit = get_field(obj, "audit")?.as_str()?.to_owned();
        let noted = get_field(obj, "noted")?.as_str()?.to_owned();
        let title = get_field(obj, "title")?.as_str()?.to_owned();
        let person = get_field(obj, "person")?.as_bool()?;
        let file_str = get_field(obj, "file")?.as_str()?;
        let stop = get_field(obj, "stop")?.as_str()?.to_owned();
        let shown = get_field(obj, "shown")?.as_str()?.to_owned();
        let asked = get_field(obj, "asked")?.as_bool()?;
        let accepted = get_field(obj, "accepted")?.as_bool()?;
        let resume = get_field(obj, "resume")?.as_str()?;
        let saved_title = get_field(obj, "savedTitle")?.as_str()?;

        let retention = match resume {
            "on" => Retention {
                stores_saves: true,
                retained: true,
                frozen: false,
            },
            "off" => Retention::off(),
            other => return Err(format!("invalid resume value '{other}'")),
        };

        let file = match file_str {
            "kept" => Some(FileState {
                generation: 1,
                title: saved_title.to_owned(),
            }),
            "absent" => None,
            other => return Err(format!("invalid file value '{other}'")),
        };

        let row_title = if title == "owed" {
            "new".to_owned()
        } else {
            shown.clone()
        };

        let row = match life {
            "absent" => None,
            "running" => Some(RowState {
                title: row_title,
                ended: false,
                saved_memory: file.is_some(),
            }),
            "ended" => Some(RowState {
                title: row_title,
                ended: true,
                saved_memory: file.is_some(),
            }),
            other => return Err(format!("invalid life value '{other}'")),
        };

        let pending = match pending_str {
            "none" => None,
            "person" => Some(ResumePending::Forget {
                generation: file.as_ref().map(|f| f.generation).unwrap_or(0),
                cause: ResumeCause::Person,
                initiator: "person".to_owned(),
            }),
            "title" => {
                let generation = file
                    .as_ref()
                    .map(|f| f.generation)
                    .ok_or_else(|| "pending title without kept file".to_owned())?;
                Some(ResumePending::Title { generation })
            }
            other => return Err(format!("invalid pending value '{other}'")),
        };

        let record = if row.is_none() && file.is_none() && pending.is_none() {
            RecordState::empty(retention)
        } else {
            RecordState::try_new(row, file, pending, retention).map_err(|err| err.to_string())?
        };

        Ok(Self {
            record,
            step,
            bound,
            audit,
            noted,
            title,
            person,
            stop,
            shown,
            last_shown_effect: None,
            asked,
            accepted,
            settled_ended: false,
            title_seq: 0,
        })
    }

    fn fresh_new_title(&mut self) -> String {
        self.title_seq += 1;
        format!("new#{}", self.title_seq)
    }

    fn run_step(&mut self, event: &RecordEvent<String>) -> Result<Vec<Effect<String>>, String> {
        match record::step(&self.record, event) {
            Step::Next { state, effects } => {
                self.record = state;
                Ok(effects)
            }
            Step::Closing => Err("record::step returned Step::Closing".to_owned()),
        }
    }

    fn record_shown_from_core(&mut self, effects: &[Effect<String>]) {
        if let Some(title) = shown_title_effect(effects) {
            let normalized = normalize_title(title).to_owned();
            self.shown = normalized.clone();
            self.last_shown_effect = Some(normalized);
        } else if let Some(row) = self.record.row() {
            self.shown = normalize_title(&row.title).to_owned();
        }
    }

    fn sync_row_title(&mut self, desired: &str) -> Result<(), String> {
        let (mut row, file, pending, retention) = self.record.clone().into_parts();
        if let Some(existing) = row.as_mut() {
            existing.title = desired.to_owned();
        }
        self.record =
            RecordState::try_new(row, file, pending, retention).map_err(|err| err.to_string())?;
        Ok(())
    }

    fn apply(&mut self, action: &str) -> Result<(), String> {
        self.last_shown_effect = None;
        match action {
            "BeginInventory" => {
                self.step = 1;
            }
            "NoteExit" => {
                self.noted = "queued".to_owned();
            }
            "FinishInventory" => {
                let title = self.shown.clone();
                let effects = self.run_step(&RecordEvent::Open { title })?;
                self.record_shown_from_core(&effects);
                self.step = 2;
                self.bound = true;
            }
            "Open" => {
                let title = self.shown.clone();
                let effects = self.run_step(&RecordEvent::Open { title })?;
                self.record_shown_from_core(&effects);
                self.bound = true;
                self.title = "same".to_owned();
                self.settled_ended = false;
            }
            "ApplyExit" => {
                let effects = self.run_step(&RecordEvent::Exited)?;
                self.noted = "applied".to_owned();
                self.stop = "exit".to_owned();
                if self.title != "owed" {
                    let cause = audit_cause(&effects);
                    self.audit = match cause {
                        Some(ResumeCause::Person) => "person".to_owned(),
                        Some(ResumeCause::Helper | ResumeCause::Reconnect) | None => {
                            "helper".to_owned()
                        }
                    };
                }
            }
            "ApplySettledExit" => {
                let effects = self.run_step(&RecordEvent::Exited)?;
                self.apply_audit_effect(&effects);
                self.noted = "applied".to_owned();
                if self.record.row().is_none() {
                    self.settled_ended = true;
                }
            }
            "EndMissing" => {
                let was_owed = self.title == "owed";
                let effects = self.run_step(&RecordEvent::InventoryExited)?;
                self.stop = "exit".to_owned();
                self.title = "same".to_owned();
                if was_owed {
                    let shown = self.shown.clone();
                    self.sync_row_title(&shown)?;
                }
                self.audit = match audit_cause(&effects) {
                    Some(ResumeCause::Person) => "person".to_owned(),
                    Some(ResumeCause::Helper | ResumeCause::Reconnect) => "helper".to_owned(),
                    None if self.person => self.audit.clone(),
                    None => "helper".to_owned(),
                };
            }
            "WriteIntent" => {
                let effects = self.run_step(&RecordEvent::CloseRequest {
                    initiator: "person".to_owned(),
                })?;
                if has_person_pending(&effects) {
                    self.audit = "person".to_owned();
                    self.person = true;
                }
            }
            "SettleClose" => {
                let effects = self.run_step(&RecordEvent::CloseAck {
                    outcome: Ack::Ok,
                    initiator: "person".to_owned(),
                })?;
                self.apply_audit_effect(&effects);
                let (_row, file, pending, retention) = self.record.clone().into_parts();
                self.record = RecordState::try_new(None, file, pending, retention)
                    .map_err(|err| err.to_string())?;
                self.stop = "close".to_owned();
                self.settled_ended = false;
            }
            "RefuseClose" => {
                self.run_step(&RecordEvent::CloseAck {
                    outcome: Ack::Refused,
                    initiator: "person".to_owned(),
                })?;
                self.stop = "refused".to_owned();
                self.person = false;
            }
            "CloseUnknown" => {
                self.run_step(&RecordEvent::CloseAck {
                    outcome: Ack::Unknown,
                    initiator: "person".to_owned(),
                })?;
            }
            "ClearResume" => {
                self.run_step(&RecordEvent::ResumeClear)?;
            }
            "ClearResumeTitle" => {
                self.run_step(&RecordEvent::ResumeClear)?;
                self.title = "same".to_owned();
                let shown = self.shown.clone();
                self.sync_row_title(&shown)?;
            }
            "WriteTitle" => {
                let title = self.fresh_new_title();
                let effects = self.run_step(&RecordEvent::RenameRequest {
                    title,
                    initiator: "person".to_owned(),
                })?;
                if audit_cause(&effects) == Some(ResumeCause::Person) {
                    self.audit = "person".to_owned();
                    self.title = "owed".to_owned();
                }
            }
            "SettleTitle" => {
                let title = self
                    .record
                    .file()
                    .map(|f| f.title.clone())
                    .unwrap_or_default();
                self.run_step(&RecordEvent::TitleReconciled { title })?;
                self.title = "same".to_owned();
                let shown = self.shown.clone();
                self.sync_row_title(&shown)?;
            }
            "AskLive" => {
                let title = self.fresh_new_title();
                let effects = self.run_step(&RecordEvent::RenameRequest {
                    title,
                    initiator: "person".to_owned(),
                })?;
                self.record_shown_from_core(&effects);
                if effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Ask(Ask::Rename { .. })))
                {
                    self.asked = true;
                }
            }
            "AcceptLive" => {
                let title = match self.record.file() {
                    Some(file) if file.title != "old" => file.title.clone(),
                    _ => "new".to_owned(),
                };
                let effects = self.run_step(&RecordEvent::RenameAccepted {
                    title,
                    initiator: "person".to_owned(),
                })?;
                self.record_shown_from_core(&effects);
                self.apply_audit_effect(&effects);
                self.accepted = true;
                self.asked = false;
            }
            "RefuseLive" => {
                self.asked = false;
            }
            "RenameUnknown" => {
                self.run_step(&RecordEvent::Reconcile)?;
            }
            "InventoryTitle" => {
                let effects = self.run_step(&RecordEvent::InventoryRunning {
                    helper_title: "new".to_owned(),
                })?;
                self.record_shown_from_core(&effects);
                self.accepted = true;
            }
            "Adopt" => {
                self.run_step(&RecordEvent::Adopt {
                    helper_title: "helper-other".to_owned(),
                })?;
                self.title = "adopted".to_owned();
            }
            "SettleAdopted" => {
                let title = self
                    .record
                    .file()
                    .map(|f| f.title.clone())
                    .unwrap_or_default();
                self.run_step(&RecordEvent::TitleReconciled { title })?;
                self.title = "same".to_owned();
            }
            "SaveReport" => {
                self.run_step(&RecordEvent::SaveReport)?;
            }
            "ResumeOff" => {
                self.run_step(&RecordEvent::ResumeOff {
                    initiator: "person".to_owned(),
                    cause: ResumeCause::Person,
                })?;
                self.title = "same".to_owned();
                let shown = self.shown.clone();
                self.sync_row_title(&shown)?;
            }
            "ResumeOn" => {
                self.run_step(&RecordEvent::ResumeOn)?;
            }
            "Reconnect" => {
                self.run_step(&RecordEvent::Reconnect { bring_back: true })?;
                let row_title = if self.title == "owed" {
                    "new".to_owned()
                } else {
                    self.shown.clone()
                };
                let (_row, file, pending, retention) = self.record.clone().into_parts();
                let row = Some(RowState {
                    title: row_title,
                    ended: false,
                    saved_memory: file.is_some(),
                });
                self.record = RecordState::try_new(row, file, pending, retention)
                    .map_err(|err| err.to_string())?;
                self.bound = true;
                self.settled_ended = false;
            }
            "RetryClose" => {
                self.run_step(&RecordEvent::Reconcile)?;
            }
            "ReconcileEnded" => {
                let effects = self.run_step(&RecordEvent::Reconcile)?;
                self.apply_audit_effect(&effects);
                self.stop = "exit".to_owned();
            }
            "ForgetSaved" => {
                self.run_step(&RecordEvent::ForgetSaved {
                    initiator: "person".to_owned(),
                })?;
                self.title = "same".to_owned();
                let shown = self.shown.clone();
                self.sync_row_title(&shown)?;
            }
            "RestoreFailed" => {
                self.run_step(&RecordEvent::RestoreFailed)?;
            }
            "Noop" => {}
            other => return Err(format!("unknown action '{other}'")),
        }
        Ok(())
    }

    fn apply_audit_effect(&mut self, effects: &[Effect]) {
        if let Some(cause) = audit_cause(effects) {
            self.audit = match cause {
                ResumeCause::Person => "person".to_owned(),
                ResumeCause::Helper | ResumeCause::Reconnect => "helper".to_owned(),
            };
        }
    }

    fn observe_json(&self) -> String {
        let life = match self.record.row() {
            Some(row) if row.ended => "ended",
            Some(_) => "running",
            None if self.settled_ended => "ended",
            None => "absent",
        };
        let pending = match self.record.pending() {
            None | Some(ResumePending::Save { .. }) => "none",
            Some(ResumePending::Forget { .. }) => "person",
            Some(ResumePending::Title { .. }) => "title",
        };
        let (file, saved_title) = match self.record.file() {
            Some(saved) => ("kept", normalize_title(&saved.title)),
            None => ("absent", "absent"),
        };
        let retention = self.record.retention();
        let resume = if retention.stores_saves && retention.retained {
            "on"
        } else {
            "off"
        };
        let shown = if let Some(effect_title) = self.last_shown_effect.as_deref() {
            effect_title
        } else if self.title != "owed" {
            self.record
                .row()
                .map(|row| normalize_title(&row.title))
                .unwrap_or(self.shown.as_str())
        } else {
            self.shown.as_str()
        };
        format!(
            "{{\"step\":{},\"bound\":{},\"life\":{},\"pending\":{},\"audit\":{},\"noted\":{},\"title\":{},\"person\":{},\"file\":{},\"stop\":{},\"shown\":{},\"asked\":{},\"accepted\":{},\"resume\":{},\"savedTitle\":{}}}",
            self.step,
            self.bound,
            escape_json_str(life),
            escape_json_str(pending),
            escape_json_str(&self.audit),
            escape_json_str(&self.noted),
            escape_json_str(&self.title),
            self.person,
            escape_json_str(file),
            escape_json_str(&self.stop),
            escape_json_str(shown),
            self.asked,
            self.accepted,
            escape_json_str(resume),
            escape_json_str(saved_title),
        )
    }
}

fn normalize_title(title: &str) -> &'static str {
    if title == "old" {
        "old"
    } else {
        "new"
    }
}

fn shown_title_effect(effects: &[Effect<String>]) -> Option<&str> {
    effects.iter().rev().find_map(|effect| match effect {
        Effect::ShowTitle(title) => Some(title.as_str()),
        _ => None,
    })
}

fn audit_cause(effects: &[Effect<String>]) -> Option<ResumeCause> {
    effects.iter().find_map(|effect| match effect {
        Effect::Audit { cause, .. } => Some(*cause),
        _ => None,
    })
}

fn has_person_pending(effects: &[Effect<String>]) -> bool {
    effects.iter().any(|effect| {
        matches!(
            effect,
            Effect::Pending(Some(ResumePending::Forget {
                cause: ResumeCause::Person,
                ..
            }))
        )
    })
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut harness: Option<ReplayHarness> = None;

    for line in stdin.lock().lines() {
        let Ok(raw) = line else {
            break;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed = match JsonParser::parse(trimmed) {
            Ok(v) => v,
            Err(err) => {
                let _ = writeln!(out, "{{\"ok\":false,\"error\":{}}}", escape_json_str(&err));
                let _ = out.flush();
                continue;
            }
        };
        let response = handle_request(&parsed, &mut harness);
        match response {
            Ok(Some(obs)) => {
                let _ = writeln!(out, "{{\"ok\":true,\"obs\":{obs}}}");
                let _ = out.flush();
            }
            Ok(None) => {
                break;
            }
            Err(err) => {
                let _ = writeln!(out, "{{\"ok\":false,\"error\":{}}}", escape_json_str(&err));
                let _ = out.flush();
            }
        }
    }
}

fn handle_request(
    parsed: &Json,
    harness: &mut Option<ReplayHarness>,
) -> Result<Option<String>, String> {
    let obj = parsed.as_object()?;
    let op = get_field(obj, "op")?.as_str()?;
    match op {
        "init" => {
            let state = get_field(obj, "state")?;
            let instance = ReplayHarness::from_json(state)?;
            let obs = instance.observe_json();
            *harness = Some(instance);
            Ok(Some(obs))
        }
        "step" => {
            let action = get_field(obj, "action")?.as_str()?;
            let instance = harness
                .as_mut()
                .ok_or_else(|| "step called before init".to_owned())?;
            instance.apply(action)?;
            Ok(Some(instance.observe_json()))
        }
        "close" => Ok(None),
        other => Err(format!("unknown op '{other}'")),
    }
}
