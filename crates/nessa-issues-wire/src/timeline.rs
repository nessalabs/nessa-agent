use nessa_issues::domain::{Entry, EntryKind, IssueEvent, OpenedValues};

use super::shown::{
    bytes, millis, names, wire_actor, wire_external, wire_intent, wire_priority, wire_status,
};

pub const PREVIEW_BYTES: usize = 512;

fn preview(text: &str) -> &str {
    if text.len() <= PREVIEW_BYTES {
        return text;
    }
    let mut end = PREVIEW_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn shown(text: &str, cut: bool) -> (String, Option<u64>, Option<bool>) {
    if cut && text.len() > PREVIEW_BYTES {
        (preview(text).to_owned(), Some(bytes(text)), Some(true))
    } else {
        (text.to_owned(), None, None)
    }
}

fn wire_opened(values: &OpenedValues, cut: bool) -> nessa_contract_work::shapes::IssueOpenedValues {
    let (description, _, description_cut) = shown(values.description.as_str(), cut);
    nessa_contract_work::shapes::IssueOpenedValues {
        title: values.title.as_str().to_owned(),
        description,
        description_bytes: bytes(values.description.as_str()),
        description_cut,
        status: wire_status(values.status),
        priority: wire_priority(values.priority),
        labels: names(&values.labels),
        parent_id: values.parent.as_ref().map(|id| id.as_str().to_owned()),
        external: values.external.iter().map(wire_external).collect(),
        lead_session_id: values.lead.as_ref().map(|lead| lead.as_str().to_owned()),
    }
}

fn wire_event(event: &IssueEvent, cut: bool) -> nessa_contract_work::shapes::IssueEvent {
    let mut out = nessa_contract_work::shapes::IssueEvent {
        change: String::new(),
        from: None,
        to: None,
        from_bytes: None,
        to_bytes: None,
        from_cut: None,
        to_cut: None,
        from_labels: None,
        to_labels: None,
        session_id: None,
        source: None,
        reference: None,
        child_id: None,
        child_number: None,
        opened: None,
    };
    let change = match event {
        IssueEvent::Opened(values) => {
            out.opened = Some(wire_opened(values, cut));
            "opened"
        }
        IssueEvent::StatusChanged { from, to } => {
            out.from = Some(from.as_str().to_owned());
            out.to = Some(to.as_str().to_owned());
            "statusChanged"
        }
        IssueEvent::PriorityChanged { from, to } => {
            out.from = Some(from.as_str().to_owned());
            out.to = Some(to.as_str().to_owned());
            "priorityChanged"
        }
        IssueEvent::TitleChanged { from, to } => {
            out.from = Some(from.as_str().to_owned());
            out.to = Some(to.as_str().to_owned());
            "titleChanged"
        }
        IssueEvent::DescriptionChanged { from, to } => {
            let (from, from_bytes, from_cut) = shown(from.as_str(), cut);
            let (to, to_bytes, to_cut) = shown(to.as_str(), cut);
            out.from = Some(from);
            out.to = Some(to);
            out.from_bytes = from_bytes;
            out.to_bytes = to_bytes;
            out.from_cut = from_cut;
            out.to_cut = to_cut;
            "descriptionChanged"
        }
        IssueEvent::LabelsChanged { from, to } => {
            out.from_labels = Some(names(from));
            out.to_labels = Some(names(to));
            "labelsChanged"
        }
        IssueEvent::ParentChanged { from, to } => {
            out.from = from.as_ref().map(|id| id.as_str().to_owned());
            out.to = to.as_ref().map(|id| id.as_str().to_owned());
            "parentChanged"
        }
        IssueEvent::HandedTo { thread, from } => {
            out.session_id = Some(thread.as_str().to_owned());
            out.from = from.as_ref().map(|from| from.as_str().to_owned());
            "handedTo"
        }
        IssueEvent::LeadRemoved { thread } => {
            out.session_id = Some(thread.as_str().to_owned());
            "leadRemoved"
        }
        IssueEvent::HelperAdded { thread } => {
            out.session_id = Some(thread.as_str().to_owned());
            "helperAdded"
        }
        IssueEvent::HelperRemoved { thread } => {
            out.session_id = Some(thread.as_str().to_owned());
            "helperRemoved"
        }
        IssueEvent::Linked { external } => {
            out.source = Some(external.source().as_str().to_owned());
            out.reference = Some(external.reference());
            "linked"
        }
        IssueEvent::Unlinked { external } => {
            out.source = Some(external.source().as_str().to_owned());
            out.reference = Some(external.reference());
            "unlinked"
        }
        IssueEvent::SubIssueOpened { child, number } => {
            out.child_id = Some(child.as_str().to_owned());
            out.child_number = Some(u64::from(number.get()));
            "subIssueOpened"
        }
    };
    out.change = change.to_owned();
    out
}

pub fn wire_entry(entry: &Entry) -> nessa_contract_work::shapes::IssueEntry {
    shaped_entry(entry, false)
}

pub fn entry_preview(entry: &Entry) -> nessa_contract_work::shapes::IssueEntry {
    shaped_entry(entry, true)
}

pub(super) fn shaped_entry(entry: &Entry, cut: bool) -> nessa_contract_work::shapes::IssueEntry {
    let mut out = nessa_contract_work::shapes::IssueEntry {
        entry_id: entry.id.as_str().to_owned(),
        at_ms: millis(entry.at),
        author: wire_actor(&entry.author),
        kind: String::new(),
        body: None,
        body_bytes: None,
        body_cut: None,
        intent: None,
        decision: None,
        event: None,
    };
    match &entry.kind {
        EntryKind::Comment {
            body,
            intent,
            decision,
        } => {
            let (body, body_bytes, body_cut) = shown(body.as_str(), cut);
            out.kind = "comment".to_owned();
            out.body = Some(body);
            out.body_bytes = body_bytes;
            out.body_cut = body_cut;
            out.intent = Some(wire_intent(*intent));
            out.decision =
                decision
                    .as_ref()
                    .map(|decision| nessa_contract_work::shapes::IssueDecision {
                        session_id: decision.thread.as_str().to_owned(),
                        decision_id: decision.decision.clone(),
                    });
        }
        EntryKind::Event(event) => {
            out.kind = "event".to_owned();
            out.event = Some(wire_event(event, cut));
        }
    }
    out
}
