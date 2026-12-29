use std::sync::Arc;

use sha2::{Digest, Sha256};
use tokio::sync::watch;

use super::journal;
use super::ports::{
    Admission, BookmarkDecision, BookmarkPolicyEvaluator, BookmarkStore, Decided, Kept,
    PolicyUnavailable, Recorded, StoreProblem,
};
use crate::domain::{change, ItemId, Owner, Refused, Step};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByAgent {
    pub chat: String,
    pub turn: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct By {
    pub who: String,
    pub request: String,
    pub agent: Option<ByAgent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub revision: u64,
    pub held: Vec<(ItemId, ItemId)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    Refused(Refused),
    RevisionMoved { now: u64 },
    RequestReused,
    Unavailable(String),
}

impl From<StoreProblem> for ChangeProblem {
    fn from(StoreProblem(why): StoreProblem) -> Self {
        Self::Unavailable(why)
    }
}

pub struct PeoplesBookmarks {
    store: Arc<dyn BookmarkStore>,
    policy: Arc<dyn BookmarkPolicyEvaluator>,
}

impl PeoplesBookmarks {
    pub fn new(
        store: Arc<dyn BookmarkStore>,
        policy: Arc<dyn BookmarkPolicyEvaluator>,
    ) -> Arc<Self> {
        Arc::new(Self { store, policy })
    }

    pub fn may_use(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<BookmarkDecision, PolicyUnavailable> {
        self.policy.may_use(owner, who, admission)
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.store.changes()
    }

    pub async fn read(&self, owner: &Owner) -> Result<Kept, StoreProblem> {
        self.store.read(owner).await
    }

    pub async fn change(
        &self,
        owner: &Owner,
        by: &By,
        over: Option<u64>,
        steps: Vec<Step>,
    ) -> Result<Answer, ChangeProblem> {
        let asked = asked(over, &steps);
        let decides = move |kept: &Kept, before: Option<Recorded>| {
            if let Some(before) = before {
                return if before.asked == asked {
                    Ok(Decided::Already(before))
                } else {
                    Err(ChangeProblem::RequestReused)
                };
            }
            if over.is_some_and(|over| over != kept.revision) {
                return Err(ChangeProblem::RevisionMoved { now: kept.revision });
            }
            let done = change(&kept.bookmarks, steps).map_err(ChangeProblem::Refused)?;
            let moved = u64::from(done.bookmarks != kept.bookmarks);
            let record = Recorded {
                asked,
                revision: kept.revision + moved,
                held: done.held,
            };
            Ok(Decided::Keep {
                bookmarks: done.bookmarks,
                record,
                journal: journal::done(&done.steps),
            })
        };
        let done = self.store.change(owner, by, Box::new(decides)).await?;
        Ok(Answer {
            revision: done.revision,
            held: done.held,
        })
    }
}

fn asked(over: Option<u64>, steps: &[Step]) -> String {
    let steps: Vec<_> = steps.iter().map(journal::step).collect();
    let said = serde_json::json!([over, steps]).to_string();
    let digest = Sha256::digest(said);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
