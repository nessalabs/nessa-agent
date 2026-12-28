pub const NUDGE_EXECUTION_PREFIX: &str = "nudge-";
pub const MAX_NUDGE_NAMES: usize = 4;

const HEADING_START: &str = "[Unshown files] Your turn wrote or named ";
const HEADING_END: &str = " but did not show them.";
const ASK: &str = "Show each with publish_file, then refer to it by its name. \
Do not repeat the rest of your reply.";

pub fn nudge_execution(settled: &str) -> String {
    format!("{NUDGE_EXECUTION_PREFIX}{settled}")
}

pub fn settled_execution(execution: &str) -> Option<&str> {
    execution
        .strip_prefix(NUDGE_EXECUTION_PREFIX)
        .filter(|settled| !settled.is_empty())
}

pub fn quotable(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains(['`', '\n', '\r'])
}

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
