//! What a decision call's voice may read and how each read is told to it:
//! the path rules, the clip that bounds every answer, the chat as plain
//! text and a changed file as a line diff. No I/O here.
use nessa_changes::domain::is_binary;
use nessa_protocol::conversation::view::{ConversationTool, ConversationView};

/// The most bytes one read answers (`VoiceReadResult.text`).
pub const MAX_ANSWER_BYTES: usize = 16 * 1024;
/// The most bytes of one side of a change the diff reads.
pub const MAX_DIFF_SIDE_BYTES: u64 = 256 * 1024;
/// The most bytes one search reads, across every file it looks in.
pub const MAX_SEARCHED_BYTES: u64 = 32 * 1024 * 1024;
/// The most entries one folder read lists.
pub const MAX_LISTED: usize = 200;
/// The most lines one search answers.
pub const MAX_HITS: usize = 50;
/// The most files one search looks in.
pub const MAX_SEARCHED_FILES: usize = 2_000;
/// The most folders deep one search goes.
pub const MAX_SEARCH_DEPTH: usize = 8;
/// The most turns one chat read tells.
pub const TURNS_PER_PAGE: usize = 6;
/// The most bytes of the chat a call's brief carries.
pub const MAX_BRIEF_CHAT_BYTES: usize = 12 * 1024;

/// Names never read, wherever they are, besides every hidden file and
/// folder: keys, credentials and infrastructure state.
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

/// Why a path was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathRefusal {
    /// Absolute, `..`, or empty where a file is needed.
    Outside,
    Secret,
}

/// `path` as the components it names inside the folder, or why not. An
/// empty path is the folder itself.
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

/// Whether a file or folder of this name is never read or listed: every
/// hidden one (`.env`, `.git`, `.ssh`, `.kube`, `.git-credentials`, …),
/// and keys, credentials and infrastructure state by name.
pub fn secret(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with('.')
        || SECRET_STEMS.iter().any(|stem| lower.starts_with(stem))
        || SECRET_SUFFIXES.iter().any(|suffix| lower.ends_with(suffix))
}

/// Whether `bytes` read as text: not binary as git decides it, and UTF-8.
pub fn text(bytes: &[u8]) -> Option<&str> {
    if is_binary(bytes) {
        return None;
    }
    std::str::from_utf8(bytes).ok()
}

/// `text` from byte `offset`, at most [`MAX_ANSWER_BYTES`], cut on a
/// character boundary, and whether more follows.
pub fn clip(text: &str, offset: usize) -> (String, bool) {
    let mut start = offset.min(text.len());
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (start + MAX_ANSWER_BYTES).min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[start..end].to_owned(), end < text.len())
}

/// The chat, newest turn first from `skip`, at most [`TURNS_PER_PAGE`]
/// turns: the person's words, the agent's, and each tool call as one line.
pub fn chat_page(view: &ConversationView, skip: usize) -> (String, bool) {
    let turns: Vec<String> = view
        .messages
        .iter()
        .rev()
        .skip(skip)
        .take(TURNS_PER_PAGE)
        .map(|message| turn_text(message, &view.tools))
        .collect();
    let more = view.messages.len() > skip + turns.len();
    let (text, cut) = clip(&turns.join("\n\n"), 0);
    (text, more || cut)
}

/// The latest turns of the chat, oldest first, as many as fit
/// [`MAX_BRIEF_CHAT_BYTES`]: what a call's brief carries. The newest turn
/// is always there, cut to fit when it alone is too long.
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
    message: &nessa_protocol::conversation::view::ConversationMessage,
    tools: &[ConversationTool],
) -> String {
    let mut lines = vec![format!("Person: {}", one_line(&message.user_text, 2_000))];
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

/// The most lines on either side a diff is worked out for; past it the new
/// side is told whole.
pub const MAX_DIFF_LINES: usize = 600;

/// What changed from `old` to `new`, one line each: `-` removed, `+` added,
/// unchanged lines left out but for a `…` where they were.
pub fn line_diff(old: &str, new: &str) -> String {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    if old.len() > MAX_DIFF_LINES || new.len() > MAX_DIFF_LINES {
        return new
            .iter()
            .map(|line| format!("+{line}"))
            .collect::<Vec<_>>()
            .join("\n");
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
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_inside_the_folder() {
        assert_eq!(folder_path("").unwrap(), Vec::<&str>::new());
        assert_eq!(
            folder_path("src/./main.rs").unwrap(),
            vec!["src", "main.rs"]
        );
        assert_eq!(folder_path("/etc/passwd"), Err(PathRefusal::Outside));
        assert_eq!(folder_path("src/../../x"), Err(PathRefusal::Outside));
        assert_eq!(folder_path("C:\\x"), Err(PathRefusal::Outside));
    }

    #[test]
    fn secrets_are_never_read() {
        for path in [
            ".env",
            ".env.local",
            "a/.git/config",
            ".git-credentials",
            ".kube/config",
            ".config/gh/hosts.yml",
            "keys/id_ed25519",
            "cert.PEM",
            ".ssh/x",
            "deploy/credentials",
            "infra/terraform.tfstate",
            "infra/prod.tfvars",
            "secrets.yaml",
            "gcp/service-account.json",
        ] {
            assert_eq!(folder_path(path), Err(PathRefusal::Secret), "{path}");
        }
        assert!(folder_path("src/environment.rs").is_ok());
        assert!(folder_path("docs/keys.md").is_ok());
    }

    #[test]
    fn a_clip_is_bounded_and_cut_on_a_character() {
        let long = "é".repeat(MAX_ANSWER_BYTES);
        let (first, more) = clip(&long, 0);
        assert!(first.len() <= MAX_ANSWER_BYTES && more);
        let (rest, more) = clip(&long, 1);
        assert!(rest.starts_with('é') && more);
        assert_eq!(clip("abc", 9), (String::new(), false));
    }

    #[test]
    fn an_answer_is_bounded_as_voice_read_result_is() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
        let text = &schema["$defs"]["VoiceReadResult"]["properties"]["text"];
        assert_eq!(text["x-utf8MaxBytes"], MAX_ANSWER_BYTES);
    }

    #[test]
    fn a_turn_too_long_for_the_brief_is_cut_to_fit() {
        let cut = one_line_cut(&"é".repeat(MAX_BRIEF_CHAT_BYTES), MAX_BRIEF_CHAT_BYTES);
        assert!(cut.len() <= MAX_BRIEF_CHAT_BYTES && cut.ends_with('…'));
    }

    #[test]
    fn binary_is_not_text() {
        assert_eq!(text(b"fine"), Some("fine"));
        assert_eq!(text(b"a\0b"), None);
        let late_nul: Vec<u8> = [b'a'; 9000].into_iter().chain([0]).collect();
        assert!(text(&late_nul).is_some());
        assert_eq!(text(&[0xff, 0xfe]), None);
    }

    #[test]
    fn a_diff_says_what_was_removed_and_added() {
        assert_eq!(line_diff("a\nb\nc", "a\nB\nc"), "…\n-b\n+B\n…");
        assert_eq!(line_diff("", "x"), "+x");
        assert_eq!(line_diff("x", ""), "-x");
    }
}
