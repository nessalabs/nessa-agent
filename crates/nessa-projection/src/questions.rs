use crate::projection::encoded_len;
use crate::{clipped, MAX_VIEW_BYTES};
use nessa_agent_domain::agent_execution::permissions::PendingQuestion;
use nessa_agent_domain::agent_execution::questions::{AgentQuestion, AnswerShape, QuestionChoice};
use nessa_session_view::view::{
    ConversationAnswerChoice, ConversationAnswerOption, ConversationAnsweredAsk, ConversationAsked,
    ConversationPart, ConversationQuestion,
};

const QUESTION_NOTICE: &str = "question";
const MAX_ANSWER_TEXT_BYTES: usize = 4096;
const MAX_ANSWERED_PART_BYTES: usize = MAX_VIEW_BYTES * 4 / 5;

pub fn agent_question(pending: &PendingQuestion) -> ConversationQuestion {
    let question = &pending.question;
    ConversationQuestion {
        question: pending.key(),
        execution_id: pending.execution_id.as_str().to_owned(),
        question_id: pending.id.as_str().to_owned(),
        message: question.message().to_owned(),
        questions: asked_fields(question),
    }
}

fn asked_fields(question: &AgentQuestion) -> Vec<ConversationAsked> {
    question
        .questions()
        .iter()
        .map(|asked| ConversationAsked {
            key: asked.key().to_owned(),
            prompt: asked.prompt().to_owned(),
            header: asked.header().map(str::to_owned),
            multi_select: asked.shape() == AnswerShape::Many,
            free_text: asked.free_text(),
            required: asked.required(),
            options: asked
                .options()
                .iter()
                .map(|option| ConversationAnswerOption {
                    value: option.value().to_owned(),
                    label: option.label().to_owned(),
                    description: option.description().map(str::to_owned),
                })
                .collect(),
        })
        .collect()
}

pub(crate) fn answered_ask(
    question: &AgentQuestion,
    choices: Option<&[QuestionChoice]>,
) -> ConversationAnsweredAsk {
    let mut questions = asked_fields(question);
    let choices = choices
        .unwrap_or_default()
        .iter()
        .filter_map(|choice| {
            let at = questions
                .iter()
                .position(|asked| asked.key == choice.key())?;
            let options = &questions[at].options;
            Some(ConversationAnswerChoice {
                key: at.to_string(),
                values: choice
                    .values()
                    .filter_map(|value| options.iter().position(|option| option.value == value))
                    .map(|option| option.to_string())
                    .collect(),
                own_words: choice.own_words().map(str::to_owned),
            })
        })
        .collect();
    for (at, asked) in questions.iter_mut().enumerate() {
        asked.key = at.to_string();
        asked.header = None;
        for (at, option) in asked.options.iter_mut().enumerate() {
            option.value = at.to_string();
            option.description = None;
        }
    }
    ConversationAnsweredAsk {
        message: question.message().to_owned(),
        questions,
        choices,
    }
}

fn fitting(text: &str, bytes: usize) -> String {
    let mut shown = text.to_owned();
    let mut kept = text.len().min(bytes);
    while kept > 0 && encoded_len(&shown) > bytes {
        shown = format!("{}…", clipped(text, kept));
        kept = kept * 3 / 4;
    }
    shown
}

fn answer_text(answered: &ConversationAnsweredAsk) -> String {
    answered
        .questions
        .iter()
        .map(|asked| {
            let choice = answered
                .choices
                .iter()
                .find(|choice| choice.key == asked.key);
            let picked = asked
                .options
                .iter()
                .filter(|option| choice.is_some_and(|choice| choice.values.contains(&option.value)))
                .map(|option| option.label.as_str());
            let own_words = choice.and_then(|choice| choice.own_words.as_deref());
            let given: Vec<_> = picked.chain(own_words).collect();
            let given = if given.is_empty() {
                "Skipped".to_owned()
            } else {
                given.join(", ")
            };
            format!("{}\n{given}", asked.prompt)
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub(crate) fn answered_part(
    offset: usize,
    question: &str,
    mut answered: ConversationAnsweredAsk,
) -> ConversationPart {
    let text = clipped(&answer_text(&answered), MAX_ANSWER_TEXT_BYTES);
    let written: Vec<_> = answered
        .choices
        .iter_mut()
        .map(|choice| choice.own_words.take())
        .collect();
    let mut part = ConversationPart {
        message_id: None,
        offset,
        kind: "local_notice".into(),
        text: String::new(),
        tool_id: String::new(),
        notice_id: question.into(),
        notice_kind: QUESTION_NOTICE.into(),
        skipped: None,
        answered: Some(answered),
    };
    let room = MAX_ANSWERED_PART_BYTES.saturating_sub(encoded_len(&part)) / 2;
    let each = room / written.iter().flatten().count().max(1);
    part.text = fitting(&text, room);
    let choices = part.answered.iter_mut().flat_map(|ask| &mut ask.choices);
    for (choice, words) in choices.zip(written) {
        choice.own_words = words.map(|words| fitting(&words, each));
    }
    part
}
