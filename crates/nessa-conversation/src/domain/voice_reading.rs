use nessa_changes::domain::is_binary;
use nessa_session_view::view::{ConversationTool, ConversationView};

pub const MAX_ANSWER_BYTES: usize = 16 * 1024;
pub const MAX_DIFF_SIDE_BYTES: u64 = 256 * 1024;
pub const MAX_SEARCHED_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_LISTED: usize = 200;
pub const MAX_HITS: usize = 50;
pub const MAX_SEARCHED_FILES: usize = 2_000;
pub const MAX_SEARCH_DEPTH: usize = 8;
pub const TURNS_PER_PAGE: usize = 6;
pub const MAX_BRIEF_CHAT_BYTES: usize = 12 * 1024;

const SECRET_STEMS: [&str; 8] = [
    "credentials",
    "secret",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    "service-account",
    "service_account",
];
const SECRET_SUFFIXES: [&str; 11] = [
    ".pem",
    ".key",
    ".p12",
    ".pfx",
    ".keystore",
    ".jks",
    ".kdbx",
    ".tfstate",
    ".tfstate.backup",
    ".tfvars",
    ".ovpn",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathRefusal {
    Outside,
    Secret,
}

impl PathRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::Outside => "outside_folder",
            Self::Secret => "secret_path",
        }
    }
}

pub fn folder_path(path: &str) -> Result<Vec<&str>, PathRefusal> {
    if path.starts_with('/') || path.starts_with('\\') || path.contains(':') {
        return Err(PathRefusal::Outside);
    }
    let parts: Vec<&str> = path
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(PathRefusal::Outside);
    }
    if parts.iter().any(|part| secret(part)) {
        return Err(PathRefusal::Secret);
    }
    Ok(parts)
}

pub fn secret(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with('.')
        || SECRET_STEMS.iter().any(|stem| lower.starts_with(stem))
        || SECRET_SUFFIXES.iter().any(|suffix| lower.ends_with(suffix))
}

pub fn text(bytes: &[u8]) -> Option<&str> {
    if is_binary(bytes) {
        return None;
    }
    std::str::from_utf8(bytes).ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub text: String,
    pub next: Option<usize>,
}

pub fn clip(text: &str, offset: usize) -> Page {
    let mut start = offset.min(text.len());
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (start + MAX_ANSWER_BYTES).min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Page {
        text: text[start..end].to_owned(),
        next: (end < text.len()).then_some(end),
    }
}

pub fn turn_cut(turn: &str) -> String {
    let note = "\n(This turn is longer than one answer; the rest is not shown.)";
    let mut end = MAX_ANSWER_BYTES - note.len();
    while !turn.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{note}", &turn[..end])
}

pub fn chat_page(view: &ConversationView, skip: usize) -> Page {
    let mut kept: Vec<String> = Vec::new();
    let mut size = 0;
    for message in view.messages.iter().rev().skip(skip).take(TURNS_PER_PAGE) {
        let turn = turn_text(message, &view.tools);
        if kept.is_empty() && turn.len() > MAX_ANSWER_BYTES {
            kept.push(turn_cut(&turn));
            break;
        }
        if size + turn.len() + 2 > MAX_ANSWER_BYTES {
            break;
        }
        size += turn.len() + 2;
        kept.push(turn);
    }
    let shown = skip + kept.len();
    Page {
        text: kept.join("\n\n"),
        next: (view.messages.len() > shown).then_some(shown),
    }
}

pub fn chat_brief(view: &ConversationView) -> String {
    let mut kept: Vec<String> = Vec::new();
    let mut size = 0;
    for message in view.messages.iter().rev() {
        let turn = turn_text(message, &view.tools);
        if kept.is_empty() && turn.len() > MAX_BRIEF_CHAT_BYTES {
            kept.push(one_line_cut(&turn, MAX_BRIEF_CHAT_BYTES));
            break;
        }
        if size + turn.len() > MAX_BRIEF_CHAT_BYTES {
            break;
        }
        size += turn.len() + 2;
        kept.push(turn);
    }
    kept.reverse();
    kept.join("\n\n")
}

fn one_line_cut(text: &str, max: usize) -> String {
    let mut end = max.saturating_sub('…'.len_utf8()).min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", text[..end].trim_end())
}

fn turn_text(
    message: &nessa_session_view::view::ConversationMessage,
    tools: &[ConversationTool],
) -> String {
    let mut lines = Vec::new();
    if !message.user_text.is_empty() {
        lines.push(format!("Person: {}", one_line(&message.user_text, 2_000)));
    }
    for part in &message.parts {
        match part.kind.as_str() {
            "text" if !part.text.trim().is_empty() => {
                lines.push(format!("Agent: {}", one_line(&part.text, 4_000)));
            }
            "tool" => {
                if let Some(tool) = tools.iter().find(|tool| tool.tool_id == part.tool_id) {
                    lines.push(format!("Tool: {}", one_line(&tool.title, 200)));
                }
            }
            _ => {}
        }
    }
    lines.join("\n")
}

fn one_line(text: &str, max: usize) -> String {
    let whole = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if whole.len() <= max {
        return whole;
    }
    let mut end = max;
    while !whole.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &whole[..end])
}

pub const MAX_DIFF_LINES: usize = 600;

pub fn line_diff(old: &str, new: &str) -> Option<String> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    if old.len() > MAX_DIFF_LINES || new.len() > MAX_DIFF_LINES {
        return None;
    }
    let mut common = vec![vec![0u16; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i] == new[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out: Vec<String> = Vec::new();
    let mut skipped = false;
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            if !skipped {
                out.push("…".to_owned());
                skipped = true;
            }
            i += 1;
            j += 1;
        } else if i < old.len() && (j == new.len() || common[i + 1][j] >= common[i][j + 1]) {
            out.push(format!("-{}", old[i]));
            skipped = false;
            i += 1;
        } else {
            out.push(format!("+{}", new[j]));
            skipped = false;
            j += 1;
        }
    }
    Some(out.join("\n"))
}

#[cfg(test)]
#[path = "../../tests/conversation/voice_reading.rs"]
mod tests;
