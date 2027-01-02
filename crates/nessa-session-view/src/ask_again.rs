use crate::view::ConversationView;
use sha2::{Digest, Sha256};

const EXECUTION_PREFIX: &str = "ask-again-";
const MAX_LISTED: usize = 8;
const MAX_INPUT_CHARS: usize = 300;

const HEADING: &str = "[Missed questions] The person did not see these permission questions \
before their time ran out, and wants to answer them now:";
const ASK: &str = "If the work still needs them, make the same calls again, in full, so that each \
question is asked again. Do not write about the missed questions first.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissedQuestion {
    pub tool_name: String,
    pub input: String,
}

pub fn ask_again_execution(turn: &str) -> String {
    format!("{EXECUTION_PREFIX}{:x}", Sha256::digest(turn.as_bytes()))
}

pub fn missed_questions(view: &ConversationView, turn: &str) -> Vec<MissedQuestion> {
    let spoke_at = view
        .messages
        .iter()
        .filter(|message| message.steering_target.as_deref() == Some(turn))
        .filter_map(|message| message.steering_offset)
        .max()
        .unwrap_or(0);
    let mut missed = Vec::new();
    for asked in view
        .messages
        .iter()
        .filter(|message| message.execution_id == turn)
        .flat_map(|message| &message.parts)
        .filter(|part| part.offset >= spoke_at)
        .filter_map(|part| part.skipped.as_ref())
    {
        let input = view
            .tools
            .iter()
            .find(|tool| tool.execution_id == turn && tool.tool_id == asked.tool_id)
            .map(|tool| one_line(&tool.input))
            .unwrap_or_default();
        let question = MissedQuestion {
            tool_name: one_line(&asked.tool_name),
            input,
        };
        if !missed.contains(&question) {
            missed.push(question);
        }
    }
    missed
}

pub fn ask_again_text(missed: &[MissedQuestion]) -> Option<String> {
    if missed.is_empty() {
        return None;
    }
    let mut lines = vec![HEADING.to_owned()];
    lines.extend(missed.iter().take(MAX_LISTED).map(|question| {
        if question.input.is_empty() {
            format!("- {}", question.tool_name)
        } else {
            format!("- {}: {}", question.tool_name, question.input)
        }
    }));
    if missed.len() > MAX_LISTED {
        lines.push(format!("- and {} more", missed.len() - MAX_LISTED));
    }
    lines.push(ASK.to_owned());
    Some(lines.join("\n"))
}

fn one_line(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= MAX_INPUT_CHARS {
        return words;
    }
    words
        .chars()
        .take(MAX_INPUT_CHARS - 1)
        .chain(['…'])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(input: &str) -> MissedQuestion {
        MissedQuestion {
            tool_name: "Bash".into(),
            input: one_line(input),
        }
    }

    #[test]
    fn spec_panelask_020_the_agent_is_told_which_questions_in_bounded_words() {
        assert_eq!(ask_again_text(&[]), None);
        let told = ask_again_text(&[question("{\"command\":\"npm\n test\"}")]).unwrap();
        assert!(told.contains("\n- Bash: {\"command\":\"npm test\"}\n"));
        let many: Vec<_> = (0..40).map(|_| question(&"é".repeat(90_000))).collect();
        let told = ask_again_text(&many).unwrap();
        assert!(told.contains("\n- and 32 more\n"));
        assert!(told.len() < 8_192, "{}", told.len());
    }

    #[test]
    fn spec_panelask_020_one_turn_has_one_id() {
        let longest = "t".repeat(256);
        assert_eq!(ask_again_execution("a"), ask_again_execution("a"));
        assert_ne!(ask_again_execution("a"), ask_again_execution("b"));
        assert!(ask_again_execution(&ask_again_execution(&longest)).len() < 256);
    }
}
