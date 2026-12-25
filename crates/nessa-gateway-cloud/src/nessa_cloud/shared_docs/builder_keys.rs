use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application as account_key;
use nessa_builders::application::{Caller, Handed, KeyTurn, Locked, PageKeys};
use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_cloud_contract::{KeyRef, PageRecord as Page};
use nessa_publish::application::{open_part, Part};
use nessa_shared_docs::application::{KeyKeeper, KeyProblem};

pub struct BuilderKeys {
    keeper: Arc<KeyKeeper>,
}

impl BuilderKeys {
    pub fn new(keeper: Arc<KeyKeeper>) -> Self {
        Self { keeper }
    }
}

struct Turn {
    keeper: Arc<KeyKeeper>,
    turn: nessa_shared_docs::application::KeyTurn,
}

fn cause(problem: KeyProblem) -> &'static str {
    match problem {
        KeyProblem::Later | KeyProblem::NotFound => "key_not_ready",
        KeyProblem::PersonChanged => "person_key_changed",
        KeyProblem::Refused => "key_refused",
    }
}

#[async_trait]
impl KeyTurn for Turn {
    async fn take_back(&self, caller: &Caller, account: &str) -> Result<(), &'static str> {
        let by = account_key::Caller {
            organization_id: caller.organization_id.clone(),
            principal_id: caller.principal_id.clone(),
            credential_id: caller.credential_id.clone(),
            agent: None,
        };
        let taken = self.keeper.take_back(&self.turn, by, account).await;
        taken.map_err(cause)
    }
}

#[async_trait]
impl PageKeys for BuilderKeys {
    async fn handed(&self, page: &str) -> Handed {
        match self.keeper.check_codes(page).await {
            Ok(Some(codes)) => Handed::To(codes),
            Ok(None) => Handed::NoKeyNeeded,
            Err(_) => Handed::NotKnown,
        }
    }

    async fn turn(&self, page: &str) -> Box<dyn KeyTurn> {
        Box::new(Turn {
            keeper: self.keeper.clone(),
            turn: self.keeper.turn(page).await,
        })
    }

    async fn people_changed(&self, _page: &str) {
        self.keeper.people_changed();
    }

    async fn open(
        &self,
        page: &Page,
        key: &KeyRef,
        what: Locked<'_>,
        locked: Vec<u8>,
    ) -> Result<Vec<u8>, BuildersProblem> {
        let opened = self.keeper.open_as_reader(&page.page, key).await;
        let secret = opened.map_err(|problem| match problem {
            KeyProblem::Later => BuildersProblem::Pages(PagesProblem::Unavailable),
            KeyProblem::NotFound | KeyProblem::PersonChanged | KeyProblem::Refused => {
                BuildersProblem::KeyMissing
            }
        });
        let secret = secret?.secret;
        let part = match what {
            Locked::Index => Part::Index,
            Locked::File { path } => Part::File { path },
        };
        open_part(&page.page, key, &secret, part, &locked)
            .map(|plain| plain.to_vec())
            .map_err(|_| BuildersProblem::Pages(PagesProblem::Malformed))
    }
}
