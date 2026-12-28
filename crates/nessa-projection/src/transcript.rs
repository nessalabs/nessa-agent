use crate::Projection;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::sessions::{
    HandoffKind, InvocationRecord, PublishedFile, SessionSnapshot,
};
pub use nessa_contract_sessions::shapes::{
    SessionChild, SessionIdentity, SessionPersonWords, TranscriptAttachment,
    TranscriptAttachmentRange, TranscriptPage, TranscriptTool, TranscriptTurn,
};
use nessa_projection_core::pagination::{
    fit_tool_cap, next_fit_budget, resolve_transcript_end, PageStep, TranscriptPageStepper,
    TRANSCRIPT_PAGE_BYTES as PAGE_BYTES,
};
use nessa_session_view::domain::ConversationId;

pub enum PageError {
    InvalidCursor,
    Unavailable,
}

pub fn uploads(record: &InvocationRecord) -> impl Iterator<Item = (PublishedFile, Option<&str>)> {
    let message = &record.request.user_message;
    message
        .images()
        .iter()
        .filter_map(|image| {
            let media = MediaType::of_image(image.media_type());
            Some((
                PublishedFile::new(image.digest(), media, image.size()).ok()?,
                None,
            ))
        })
        .chain(message.uploads().iter().filter_map(|file| {
            Some((
                PublishedFile::new(file.digest(), file.media_type().clone(), file.size()).ok()?,
                Some(file.name()),
            ))
        }))
        .filter(|_| !crate::hidden_input(record))
}

fn projected(
    id: &str,
    record: &InvocationRecord,
    turn: u64,
    tools: bool,
) -> Option<TranscriptTurn> {
    let (message, activity) = Projection::transcript_turn(id, record)?;
    let attachments: Vec<_> = uploads(record)
        .map(|(file, name)| TranscriptAttachment {
            attachment_id: file.digest().to_string(),
            media_type: file.media_type().as_str().to_owned(),
            size: file.size(),
            name: name.map(str::to_owned),
        })
        .collect();
    let person_words: Vec<_> = message
        .person_words
        .into_iter()
        .map(|words| SessionPersonWords {
            turn_id: words.execution_id,
            text: words.text,
        })
        .collect();
    Some(TranscriptTurn {
        turn,
        turn_id: Some(message.execution_id),
        said: message.user_text,
        reply: message
            .parts
            .into_iter()
            .filter(|part| part.kind == "text")
            .map(|part| part.text)
            .collect(),
        clipped: message.starts_at.is_some(),
        person_words: (!person_words.is_empty()).then_some(person_words),
        attachments: (!attachments.is_empty()).then_some(attachments),
        tools: tools.then(|| {
            activity
                .into_iter()
                .map(|tool| TranscriptTool {
                    tool_id: tool.tool_id,
                    title: tool.title,
                    status: tool.status,
                    input: tool.input,
                    details: tool.details,
                })
                .collect()
        }),
    })
}

fn matches(turn: &TranscriptTurn, query: &str) -> bool {
    let contains = |text: &str| text.to_lowercase().contains(query);
    contains(&turn.said)
        || contains(&turn.reply)
        || (turn.person_words.iter().flatten()).any(|words| contains(&words.text))
        || turn
            .tools
            .iter()
            .flatten()
            .any(|tool| contains(&tool.title) || contains(&tool.input) || contains(&tool.details))
}

pub fn fit_within(turn: &mut TranscriptTurn, most: usize) -> Result<usize, PageError> {
    let mut budget = most;
    loop {
        if let Some(tools) = &mut turn.tools {
            if tools.len() > 100 {
                tools.truncate(100);
                turn.clipped = true;
            }
        }
        if let Some(attachments) = &mut turn.attachments {
            if attachments.len() > 100 {
                attachments.truncate(100);
                turn.clipped = true;
            }
        }
        let size = serde_json::to_vec(turn)
            .map_err(|_| PageError::Unavailable)?
            .len();
        if size <= most {
            return Ok(size);
        }
        turn.clipped = true;
        budget = next_fit_budget(budget).ok_or(PageError::Unavailable)?;
        let clip = |text: &mut String| *text = crate::clipped(text, budget);
        clip(&mut turn.said);
        clip(&mut turn.reply);
        for words in turn.person_words.iter_mut().flatten() {
            clip(&mut words.text);
        }
        if let Some(files) = &mut turn.attachments {
            for file in files {
                if let Some(name) = &mut file.name {
                    clip(name);
                }
            }
        }
        if let Some(tools) = &mut turn.tools {
            tools.truncate(fit_tool_cap(budget));
            for tool in tools {
                clip(&mut tool.input);
                clip(&mut tool.details);
                clip(&mut tool.title);
            }
        }
    }
}

pub fn lineage(
    id: &ConversationId,
    snapshot: Option<&SessionSnapshot>,
) -> (String, Option<String>) {
    let root = snapshot.map_or_else(
        || id.to_string(),
        |s| s.root_conversation().as_str().to_owned(),
    );
    let parent = snapshot
        .and_then(|s| s.handoffs.first())
        .and_then(|h| match &h.kind {
            HandoffKind::Fork { source, .. } => Some(source.as_str().to_owned()),
            _ => None,
        });
    (root, parent)
}

pub fn page(
    id: &ConversationId,
    snapshot: Option<&SessionSnapshot>,
    before: Option<u64>,
    limit: u64,
    tools: bool,
    query: Option<&str>,
) -> Result<TranscriptPage, PageError> {
    let fork = snapshot
        .and_then(|s| s.handoffs.first())
        .and_then(|h| match &h.kind {
            HandoffKind::Fork {
                source, history, ..
            } => Some((source, history)),
            _ => None,
        });
    let copied = fork.map_or(&[][..], |(_, history)| history.turns());
    let records = snapshot.map_or(&[][..], |s| s.invocations.as_slice());
    let end = resolve_transcript_end(copied.len(), records.len(), before)
        .map_err(|_| PageError::InvalidCursor)?;
    let (root_conversation_id, parent_conversation_id) = lineage(id, snapshot);
    let mut result = TranscriptPage {
        session_id: id.to_string(),
        root_session_id: root_conversation_id,
        parent_session_id: parent_conversation_id,
        omitted_turns: fork.map_or(0, |(_, history)| u64::from(history.omitted())),
        items: Vec::new(),
        next: None,
    };
    let mut stepper = TranscriptPageStepper::for_transcript(limit);
    for index in (0..end).rev() {
        if let PageStep::Stop { next } = stepper.before_visit(index) {
            result.next = Some(next);
            break;
        }
        let mut turn = if let Some(previous) = copied.get(index) {
            TranscriptTurn {
                turn: index as u64,
                turn_id: None,
                said: previous.said().unwrap_or_default().into(),
                reply: previous.reply().unwrap_or_default().into(),
                tools: None,
                attachments: None,
                person_words: None,
                clipped: false,
            }
        } else {
            let record = &records[index - copied.len()];
            let Some(turn) = projected(&result.session_id, record, index as u64, tools) else {
                continue;
            };
            turn
        };
        if query.is_some_and(|q| !matches(&turn, q)) {
            continue;
        }
        let size = fit_within(&mut turn, PAGE_BYTES)?;
        if let PageStep::Stop { next } = stepper.accept_turn(index, size) {
            result.next = Some(next);
            break;
        }
        result.items.push(turn);
    }
    Ok(result)
}
