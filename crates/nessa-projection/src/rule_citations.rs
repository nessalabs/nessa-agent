use nessa_agent_ports::agent_execution::sessions::InvocationRecord;
use nessa_conversation_core::rule_citations::{extract_rule_citations, CitedRule};
use nessa_session_view::view::ConversationMessage;
use std::{borrow::Cow, collections::HashMap};

#[derive(Clone, Debug, Default)]
pub(crate) struct AdmittedTurnRules {
    by_execution: HashMap<String, Vec<CitedRule<String>>>,
}

impl AdmittedTurnRules {
    pub(crate) fn observe_record(&mut self, record: &InvocationRecord) {
        let id = record.request.execution_id.as_str();
        let rules: Vec<CitedRule<String>> = record
            .request
            .user_message
            .project_rules()
            .iter()
            .map(|r| CitedRule::new(r.id().to_owned(), r.rev()))
            .collect();
        if rules.is_empty() {
            self.by_execution.remove(id);
        } else {
            self.by_execution.insert(id.to_owned(), rules);
        }
    }

    pub(crate) fn remove(&mut self, execution_id: &str) {
        self.by_execution.remove(execution_id);
    }

    pub(crate) fn finalize_messages(&self, messages: &mut [ConversationMessage]) {
        for message in messages {
            let admitted = self
                .by_execution
                .get(&message.execution_id)
                .map_or(&[][..], Vec::as_slice);
            strip_and_populate_message(message, admitted);
        }
    }
}

fn strip_and_populate_message(message: &mut ConversationMessage, admitted: &[CitedRule<String>]) {
    message.rule_citations.clear();
    let from = message
        .parts
        .iter()
        .rposition(|p| p.kind == "tool")
        .map_or(0, |i| i + 1);
    let tail = &message.parts[from..];
    let ends_with_bracket = tail
        .iter()
        .rev()
        .filter(|p| p.kind == "text")
        .find_map(|p| {
            let t = p.text.trim_end_matches([' ', '\t', '\r', '\n']);
            (!t.is_empty()).then_some(t.ends_with(']'))
        })
        .unwrap_or(false);
    if !ends_with_bracket {
        return;
    }
    let text: Cow<'_, str> = if tail.iter().filter(|p| p.kind == "text").count() == 1 {
        let Some(only) = tail.iter().find(|p| p.kind == "text") else {
            return;
        };
        Cow::Borrowed(&only.text)
    } else {
        Cow::Owned(
            tail.iter()
                .filter(|p| p.kind == "text")
                .map(|p| p.text.as_str())
                .collect(),
        )
    };
    let extracted = extract_rule_citations(&text, admitted);
    if !extracted.stripped_trailer {
        return;
    }
    let mut remaining = extracted.display_text.len();
    let verified = extracted
        .verified
        .into_iter()
        .map(|r| (r.id.to_owned(), r.rev))
        .collect();
    drop(text);
    for part in &mut message.parts[from..] {
        if part.kind != "text" {
            continue;
        }
        if remaining >= part.text.len() {
            remaining -= part.text.len();
        } else {
            let cut = part.text.len() - remaining;
            part.text.truncate(remaining);
            message.retained_text = message.retained_text.saturating_sub(cut);
            remaining = 0;
        }
    }
    message.rule_citations = verified;
}
