use crate::clipped;
use nessa_agent_domain::agent_execution::permissions::PendingQuestion;
use nessa_agent_domain::agent_execution::questions::{
    AcceptedAnswer, AgentQuestion, AnswerShape, QuestionChoice,
};
use nessa_session_view::view::{
    ConversationAnswerChoice, ConversationAnswerOption, ConversationAnsweredAsk, ConversationAsked,
    ConversationPart, ConversationQuestion,
};

const QUESTION_NOTICE: &str = "question";
const MAX_ANSWER_TEXT_BYTES: usize = 4096;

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
) -> Option<ConversationAnsweredAsk> {
    let accepted = match choices {
        Some(choices) => AcceptedAnswer::new(question, choices.to_vec())
            .ok()?
            .choices()
            .to_vec(),
        None => Vec::new(),
    };
    Some(ConversationAnsweredAsk {
        message: question.message().to_owned(),
        questions: asked_fields(question)
            .into_iter()
            .map(without_descriptions)
            .collect(),
        choices: accepted
            .iter()
            .map(|choice| ConversationAnswerChoice {
                key: choice.key().to_owned(),
                values: choice.values().map(str::to_owned).collect(),
                own_words: choice.own_words().map(str::to_owned),
            })
            .collect(),
    })
}

fn without_descriptions(mut asked: ConversationAsked) -> ConversationAsked {
    for option in &mut asked.options {
        option.description = None;
    }
    asked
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
    answered: ConversationAnsweredAsk,
) -> ConversationPart {
    ConversationPart {
        message_id: None,
        offset,
        kind: "local_notice".into(),
        text: clipped(&answer_text(&answered), MAX_ANSWER_TEXT_BYTES),
        tool_id: String::new(),
        notice_id: question.into(),
        notice_kind: QUESTION_NOTICE.into(),
        skipped: None,
        answered: Some(answered),
    }
}
