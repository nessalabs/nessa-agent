//! Issues (nessa-agent#1540), composed: one store beside the conversations,
//! the issue Cedar policies, and the wall clock. The gateway's `issue.*`
//! methods and the `IssueTools` built-in server share the one service.
//!
//! Issues are a feature of their own: when their store cannot open, the
//! gateway still starts and the methods answer `issues_unavailable`.
use nessa_issues::application::IssuesService;
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};
use std::{path::Path, sync::Arc};

/// The issues service over `namespace`'s store, or `None` when it cannot open.
pub(super) fn compose(namespace: &Path) -> Option<Arc<IssuesService>> {
    let root = super::local_auth::conversation_root(namespace);
    let path = root.join("issues.sqlite3");
    let opened = nessa_local_storage::create_directory(&root)
        .map_err(|error| error.to_string())
        .and_then(|()| LocalIssueStore::open(&path).map_err(|error| format!("{error:?}")));
    let store = match opened {
        Ok(store) => store,
        Err(reason) => {
            tracing::error!(%reason, "issues unavailable: the issue store did not open");
            return None;
        }
    };
    let policy = match CedarIssuePolicyEvaluator::new() {
        Ok(policy) => policy,
        Err(_) => {
            tracing::error!("issues unavailable: the issue policies did not load");
            return None;
        }
    };
    Some(Arc::new(IssuesService::new(
        Arc::new(store),
        Arc::new(policy),
        Arc::new(SystemWallClock),
    )))
}
