//! The named-file nudge's input: the one Nessa turn the gateway queues when
//! an owner-started turn ended with a reply that names a file in the chat's
//! folder that it did not show. The gateway writes it
//! (`nessa-conversation` `named_file_nudge.rs`), the projection shows its
//! text while hiding every other gateway input, and the desktop reads its
//! first line (`src/desktop/workspace/model/named-file-nudge.ts`). The
//! gateway and the projection call this module; the desktop keeps its own
//! reader, held to this one by the shared fixture
//! `nessa-conversation/tests/fixtures/named-file-nudge.json`, which tests on
//! both sides read.
//!
//! A nudge's execution id is `nudge-{settled execution}`: the settled chain's
//! last invocation. A second nudge for the same chain is the same input, so
//! the saved input is the receipt.

pub const NUDGE_EXECUTION_PREFIX: &str = "nudge-";
/// Names one nudge asks about.
pub const MAX_NUDGE_NAMES: usize = 4;

const HEADING_START: &str = "[Named files] Your reply names ";
const HEADING_END: &str = " but did not show them.";
const ASK: &str = "Show each with publish_file, then refer to it by its name. \
Do not repeat the rest of your reply.";

/// The nudge input's execution id for the chain that settled as `settled`.
pub fn nudge_execution(settled: &str) -> String {
    format!("{NUDGE_EXECUTION_PREFIX}{settled}")
}

/// The settled execution a nudge input's id names; `None` for any other id.
pub fn settled_execution(execution: &str) -> Option<&str> {
    execution
        .strip_prefix(NUDGE_EXECUTION_PREFIX)
        .filter(|settled| !settled.is_empty())
}

/// Whether `name` can stand in a nudge: one line, no backtick, not blank.
pub fn quotable(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains(['`', '\n', '\r'])
}

/// The nudge's text for `names`, in order; `None` for no names, more than
/// [`MAX_NUDGE_NAMES`], or a name [`quotable`] refuses.
pub fn nudge_text(names: &[String]) -> Option<String> {
    if names.is_empty() || names.len() > MAX_NUDGE_NAMES || !names.iter().all(|n| quotable(n)) {
        return None;
    }
    let listed = names
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!("{HEADING_START}{listed}{HEADING_END}\n{ASK}"))
}

/// The names a nudge's text asks about, read from its first line; `None`
/// for text that is not a nudge.
pub fn nudge_names(text: &str) -> Option<Vec<String>> {
    let first = text.split('\n').next()?;
    let listed = first
        .strip_prefix(HEADING_START)?
        .strip_suffix(HEADING_END)?;
    let inner = listed.strip_prefix('`')?.strip_suffix('`')?;
    let names: Vec<String> = inner.split("`, `").map(str::to_owned).collect();
    (names.len() <= MAX_NUDGE_NAMES && names.iter().all(|name| quotable(name))).then_some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nudge_reads_back_the_names_it_was_written_with() {
        let names = vec!["report.md".to_owned(), "out/plan v2.md".to_owned()];
        let text = nudge_text(&names).unwrap();
        assert_eq!(nudge_names(&text), Some(names));
        assert_eq!(nudge_names("report.md"), None);
        assert_eq!(nudge_text(&[]), None);
        assert_eq!(nudge_text(&["a`b".to_owned()]), None);
        assert_eq!(nudge_text(&vec!["a".to_owned(); MAX_NUDGE_NAMES + 1]), None);
    }

    #[test]
    fn a_nudge_id_names_the_chain_it_is_for() {
        assert_eq!(nudge_execution("turn-1"), "nudge-turn-1");
        assert_eq!(settled_execution("nudge-turn-1"), Some("turn-1"));
        assert_eq!(settled_execution("nudge-"), None);
        assert_eq!(settled_execution("background-1"), None);
    }
}
