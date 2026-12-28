use std::sync::Arc;

use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_browser_contracts::bridge::ActStep;
use nessa_session_view::view::{
    ConversationBrowserAsk, ConversationBrowserStep, ConversationBrowserStepKind,
    ConversationBrowserTool, MAX_BROWSER_STEP_TEXT_CHARS,
};
use serde_json::{json, Value};
use tokio::sync::watch;

use crate::application::app_reviews::{
    fits_browser, new_review_id, AppReviews, ReviewAnswerer, ReviewAsk, ReviewEnd,
    APP_REVIEW_DEADLINE,
};
use crate::application::{BrowserCardAnswer, CardAnswerer, McpAppRef};

const SERVER: &str = "nessa-agents";

pub(in crate::application::service) struct BrowserCard {
    pub ask: ReviewAsk,
    pub execution: String,
    pub call: String,
    pub shown: ConversationBrowserAsk,
}

pub(in crate::application::service) fn browser_tool(name: &str) -> Option<ConversationBrowserTool> {
    crate::domain::BrowserTool::ALL
        .into_iter()
        .find(|tool| tool.name() == name)
        .map(crate::application::app_reviews::conversation_browser_tool)
}

pub(in crate::application::service) fn shown_steps(
    steps: &[ActStep],
) -> Vec<ConversationBrowserStep> {
    steps.iter().map(shown_step).collect()
}

fn shown_step(step: &ActStep) -> ConversationBrowserStep {
    let bare = |kind| ConversationBrowserStep {
        kind,
        element: None,
        text: None,
        omitted: None,
        key: None,
        delta_y: None,
    };
    match step {
        ActStep::Click { element } => ConversationBrowserStep {
            element: Some(*element),
            ..bare(ConversationBrowserStepKind::Click)
        },
        ActStep::Type { element, text } => {
            let (text, omitted) = clipped_text(text);
            ConversationBrowserStep {
                element: Some(*element),
                text: Some(text),
                omitted,
                ..bare(ConversationBrowserStepKind::Type)
            }
        }
        ActStep::Select { element, value } => {
            let (text, omitted) = clipped_text(value);
            ConversationBrowserStep {
                element: Some(*element),
                text: Some(text),
                omitted,
                ..bare(ConversationBrowserStepKind::Select)
            }
        }
        ActStep::Press { key } => ConversationBrowserStep {
            key: Some(key.clone()),
            ..bare(ConversationBrowserStepKind::Press)
        },
        ActStep::Scroll { delta_y } => ConversationBrowserStep {
            delta_y: Some(delta_y.get()),
            ..bare(ConversationBrowserStepKind::Scroll)
        },
        ActStep::WaitForLoad => bare(ConversationBrowserStepKind::WaitForLoad),
    }
}

fn clipped_text(text: &str) -> (String, Option<u32>) {
    let total = text.chars().count();
    if total <= MAX_BROWSER_STEP_TEXT_CHARS {
        return (text.to_owned(), None);
    }
    let kept = text.chars().take(MAX_BROWSER_STEP_TEXT_CHARS).collect();
    let omitted = u32::try_from(total - MAX_BROWSER_STEP_TEXT_CHARS).unwrap_or(u32::MAX);
    (kept, Some(omitted))
}

pub(in crate::application::service) fn shown_arguments(shown: &ConversationBrowserAsk) -> String {
    let mut value =
        json!({ "tool": super::super::super::app_reviews::browser_tool_name(shown.tool) });
    let object = value.as_object_mut().expect("an object");
    let mut put = |key: &str, field: Option<Value>| {
        if let Some(field) = field {
            object.insert(key.to_owned(), field);
        }
    };
    put("site", shown.site.clone().map(Value::from));
    put("tab", shown.tab.clone().map(Value::from));
    put("url", shown.url.clone().map(Value::from));
    if !shown.sites.is_empty() {
        put("sites", Some(json!(shown.sites)));
    }
    value.to_string()
}

fn fitted(
    review: &str,
    ask: ReviewAsk,
    app: &McpAppRef,
    arguments: &str,
    mut shown: ConversationBrowserAsk,
) -> Option<ConversationBrowserAsk> {
    while !fits_browser(review, ask, app, SERVER, arguments, &shown) {
        shown.tabs.pop()?;
        shown.tabs_omitted = shown.tabs_omitted.saturating_add(1);
    }
    Some(shown)
}

pub(in crate::application::service) async fn ask_browser_card(
    apps: Arc<AppReviews>,
    epoch: u64,
    card: BrowserCard,
    mut stop: watch::Receiver<bool>,
) -> BrowserCardAnswer {
    if *stop.borrow() {
        return BrowserCardAnswer::NotShown { cause: "stopped" };
    }
    let app = McpAppRef {
        execution_id: card.execution,
        tool_id: card.call,
        instance_id: SERVER.to_owned(),
    };
    let review = new_review_id();
    let arguments = shown_arguments(&card.shown);
    let Some(shown) = fitted(&review, card.ask, &app, &arguments, card.shown) else {
        return BrowserCardAnswer::NotShown { cause: "too_large" };
    };
    let Ok(waiting) = apps.open_browser(
        epoch,
        review.clone(),
        card.ask,
        &app,
        SERVER,
        &arguments,
        shown,
    ) else {
        return BrowserCardAnswer::NotShown {
            cause: "not_opened",
        };
    };
    let ended = waiting.ended(APP_REVIEW_DEADLINE);
    tokio::pin!(ended);
    let answered = tokio::select! {
        end = &mut ended => Some(end),
        stopped = stop.wait_for(|stopped| *stopped) => {
            drop(stopped);
            None
        }
    };
    let end = match answered {
        Some(end) => end,
        None => {
            apps.withdraw(&review);
            ended.await
        }
    };
    match end {
        ReviewEnd::Withdrawn { .. } if *stop.borrow() => {
            BrowserCardAnswer::Ended { cause: "stopped" }
        }
        end => card_answer(end),
    }
}

pub(in crate::application::service) fn card_answer(end: ReviewEnd) -> BrowserCardAnswer {
    let answerer = |by: &ReviewAnswerer| {
        ActionContext::new(by.principal_id.as_str(), &by.surface_id, &by.request_id)
            .ok()
            .map(|context| CardAnswerer {
                by: context,
                owner: by.owner,
            })
    };
    let unattributed = BrowserCardAnswer::Ended {
        cause: "answer_unattributed",
    };
    match end {
        ReviewEnd::AllowedForApp(by) => {
            answerer(&by).map_or(unattributed, |by| BrowserCardAnswer::AllowSite { by })
        }
        ReviewEnd::Allowed(by) => {
            answerer(&by).map_or(unattributed, |by| BrowserCardAnswer::Allow { by })
        }
        ReviewEnd::Denied(by) => {
            answerer(&by).map_or(unattributed, |by| BrowserCardAnswer::Deny { by })
        }
        ReviewEnd::Expired => BrowserCardAnswer::Ended { cause: "expired" },
        ReviewEnd::Withdrawn { .. } => BrowserCardAnswer::Ended { cause: "withdrawn" },
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/browser_read_answer.rs"]
mod answer_tests;
