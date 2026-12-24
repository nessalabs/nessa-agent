use std::sync::Arc;

use async_trait::async_trait;
use nessa_away::{
    application::{AskForSignIn, SignIn, SignIns},
    domain::{AwayError, LentKey},
};
use nessa_gateway_machines::away_keys::application::{AwayKeys, KeyError, KeyUse};
use nessa_types::agents::{vendors::compiled, AgentId};

pub(super) struct KeySignIns {
    keys: Arc<AwayKeys>,
}

impl KeySignIns {
    pub(super) fn new(keys: Arc<AwayKeys>) -> Self {
        Self { keys }
    }
}

struct Known {
    called: String,
    signs_in: bool,
}

fn known(agent: &str) -> Known {
    let facts = AgentId::parse(agent).and_then(compiled);
    Known {
        called: facts.map_or_else(|| agent.to_owned(), |facts| facts.display_name.to_owned()),
        signs_in: facts.is_none_or(|facts| facts.needs_sign_in),
    }
}

fn wanted(ask: &AskForSignIn) -> KeyUse {
    KeyUse {
        thread: ask.thread.clone(),
        machine: ask.machine.clone(),
        made_for_it: ask.made_for_it,
        agent: ask.agent.clone(),
        who: ask.who.clone(),
    }
}

fn refused(agent: &str, error: KeyError) -> AwayError {
    let add = format!(
        "Add {agent}'s key in Settings under Accounts. Nessa never takes your own sign-in along."
    );
    AwayError::NoSignIn(match error {
        KeyError::NotSaved => {
            format!("A new machine isn't signed in to {agent}. {add}")
        }
        KeyError::NotAllowed => format!(
            "The key for {agent} was saved by someone else, so this thread can't use it. {add}"
        ),
        KeyError::Unreadable => format!("The saved key for {agent} can't be read. {add}"),
        KeyError::NotTaken => format!(
            "{agent} can't sign in on a new machine with a key. Run it on a machine of yours \
             where it is signed in, or use another agent."
        ),
        KeyError::VaultLocked => {
            "The vault is locked, so Nessa can't read the key for a new machine. Unlock it first."
                .into()
        }
        KeyError::StorageUnavailable => {
            format!("Nessa couldn't read the key for {agent}. Try again.")
        }
        KeyError::Unrecorded { .. } => {
            "Nessa couldn't write down that the key is used, so it wasn't lent. Try again.".into()
        }
    })
}

#[async_trait]
impl SignIns for KeySignIns {
    async fn is_there(&self, ask: &AskForSignIn) -> Result<(), AwayError> {
        let agent = known(&ask.agent);
        if !ask.made_for_it || !agent.signs_in {
            return Ok(());
        }
        let there = self.keys.is_there(&wanted(ask)).await;
        there.map_err(|error| refused(&agent.called, error))
    }

    async fn take(&self, ask: &AskForSignIn) -> Result<SignIn, AwayError> {
        let agent = known(&ask.agent);
        if !ask.made_for_it || !agent.signs_in {
            return Ok(SignIn::ItsOwn);
        }
        let taken = self.keys.take(&wanted(ask)).await;
        let key = taken.map_err(|error| refused(&agent.called, error))?;
        LentKey::new(key.into_text())
            .map(SignIn::Lent)
            .ok_or_else(|| refused(&agent.called, KeyError::Unreadable))
    }
}
