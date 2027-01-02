mod command;
mod menu;
mod message;
mod session;
mod store;
mod view_trail;

pub use command::{EverydayAnswer, EverydayQuery};
pub(in crate::preview_pane) use menu::Armed;
pub(in crate::preview_pane) use message::{page_script, page_secret};
pub(in crate::preview_pane) use session::{begin_download, end_download};
pub(in crate::preview_pane) use store::EverydayStores;
pub(in crate::preview_pane) use view_trail::{Seen, LISTS};

pub(in crate::preview_pane) fn answer_history(
    stores: &std::rc::Rc<std::cell::RefCell<EverydayStores>>,
    query: EverydayQuery,
) -> EverydayAnswer {
    match query {
        EverydayQuery::HistoryList { query, before } => {
            let before = match before.as_deref().map(str::parse::<u64>) {
                None => None,
                Some(Ok(id)) => Some(id),
                Some(Err(_)) => return EverydayAnswer::refused("Unknown history row"),
            };
            let listed = stores.borrow().history(&query, before);
            EverydayAnswer::Visits {
                rows: listed.rows,
                more: listed.more,
            }
        }
        EverydayQuery::ForgetVisit { id } => {
            let Ok(id) = id.parse::<u64>() else {
                return EverydayAnswer::refused("Unknown history row");
            };
            if stores.borrow_mut().forget_visit(id) {
                EverydayAnswer::Ok
            } else {
                EverydayAnswer::refused("Unknown history row")
            }
        }
        EverydayQuery::ClearHistory => {
            if stores.borrow_mut().clear_history() {
                EverydayAnswer::Ok
            } else {
                EverydayAnswer::refused(NOT_FORGOTTEN)
            }
        }
        _ => EverydayAnswer::refused("Not a history query"),
    }
}

pub(in crate::preview_pane) const NOT_FORGOTTEN: &str =
    "Some browsing history is still on this computer. Try again.";

#[cfg(test)]
mod tests;
