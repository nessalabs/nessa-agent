use std::sync::Arc;

use nessa_sdk::application::agent_execution::permissions::ActionContext;
use tokio::sync::watch;

use crate::application::app_reviews::{
    fits, new_review_id, AppReviews, ReviewAnswerer, ReviewAsk, ReviewEnd, APP_REVIEW_DEADLINE,
};
use crate::application::{BrowserCardAnswer, CardAnswerer, McpAppRef};

const SERVER: &str = "nessa-agents";

pub(super) struct BrowserCard {
    pub ask: ReviewAsk,
    pub execution: String,
    pub call: String,
    pub tool: &'static str,
    pub arguments: String,
}

pub(super) async fn ask_browser_card(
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
    if !fits(&review, card.ask, &app, SERVER, card.tool, &card.arguments) {
        return BrowserCardAnswer::NotShown { cause: "too_large" };
    }
    let Ok(waiting) = apps.open(
        epoch,
        review.clone(),
        card.ask,
        &app,
        SERVER,
        card.tool,
        &card.arguments,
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

fn answered_by_stop(stop: &watch::Receiver<bool>) -> bool {
    *stop.borrow()
}

pub(super) fn card_answer(end: ReviewEnd) -> BrowserCardAnswer {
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
#[path = "../../../tests/conversation/browser_read_answer.rs"]
mod answer_tests;
