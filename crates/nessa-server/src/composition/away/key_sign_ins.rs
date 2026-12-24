use std::sync::Arc;

use async_trait::async_trait;
use nessa_away::{
    application::{AskForSignIn, AsksFor, SignIn, SignIns},
    domain::{AwayError, LentKey},
};
use nessa_gateway_machines::away_keys::application::{AwayKeys, KeyCause, KeyError, KeyUse};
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
        cause: match ask.asks_for {
            AsksFor::Place => KeyCause::ThreadPlaced,
            AsksFor::Message => KeyCause::MessageStarted,
        },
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
        KeyError::PolicyUnavailable => {
            "Nessa couldn't check whether this thread may use the key, so nothing ran.".into()
        }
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
            "Nessa couldn't write down that the key is used, so nothing ran. Try again.".into()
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
        let taken = taken.map_err(|error| refused(&agent.called, error))?;
        LentKey::new(taken.key.into_text())
            .map(|key| SignIn::Lent { id: taken.id, key })
            .ok_or_else(|| refused(&agent.called, KeyError::Unreadable))
    }

    async fn lent(
        &self,
        ask: &AskForSignIn,
        ended: Result<(), &'static str>,
    ) -> Result<(), AwayError> {
        let kept = self.keys.lent(&wanted(ask), ended).await;
        kept.map_err(|error| refused(&known(&ask.agent).called, error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_gateway_machines::away_keys::{
        application::{Asked, KeyAudit, KeyEntry, KeyEvent, KeyText},
        infrastructure::CedarKeyPolicy,
    };
    use nessa_vault::application::{SecretStore, SecretUnavailable};
    use std::sync::Mutex;
    use zeroize::Zeroizing;

    const KEY: &str = "sk-made-up-0123456789-abcdef-0123";

    #[derive(Default)]
    struct Entry(Mutex<Option<Vec<u8>>>, Mutex<Option<SecretUnavailable>>);

    impl SecretStore for Entry {
        fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
            let problem = *self.1.lock().unwrap();
            problem.map_or_else(|| Ok(self.0.lock().unwrap().clone().map(Into::into)), Err)
        }
        fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
            *self.0.lock().unwrap() = Some(bytes.to_vec());
            Ok(())
        }
        fn delete(&self) -> Result<(), SecretUnavailable> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    #[derive(Default)]
    struct Record(Mutex<usize>, Mutex<bool>);

    #[async_trait]
    impl KeyAudit for Record {
        async fn record(&self, _: KeyEvent) -> Result<(), String> {
            *self.0.lock().unwrap() += 1;
            match *self.1.lock().unwrap() {
                true => Err("full".into()),
                false => Ok(()),
            }
        }
    }

    struct World {
        entry: Arc<Entry>,
        record: Arc<Record>,
        keys: Arc<AwayKeys>,
        sign_ins: KeySignIns,
    }

    fn world() -> World {
        let (entry, record) = (Arc::<Entry>::default(), Arc::<Record>::default());
        let entries = vec![KeyEntry {
            agent: AgentId::CLAUDE,
            entry: entry.clone(),
        }];
        let policy = Arc::new(CedarKeyPolicy::new().unwrap());
        let keys = Arc::new(AwayKeys::new(entries, policy, record.clone()));
        World {
            entry,
            record,
            sign_ins: KeySignIns::new(keys.clone()),
            keys,
        }
    }

    impl World {
        async fn saved_by(self, by: &str) -> Self {
            let key = KeyText::new(KEY.to_owned().into()).unwrap();
            let asked = Asked { request: "r", by };
            self.keys.save("claude", key, asked).await.unwrap();
            self
        }

        async fn says(&self, ask: &AskForSignIn) -> String {
            let first = self.sign_ins.is_there(ask).await.unwrap_err();
            assert_eq!(self.sign_ins.take(ask).await, Err(first.clone()));
            first.to_string()
        }
    }

    fn ask(agent: &str, made_for_it: bool) -> AskForSignIn {
        AskForSignIn {
            asks_for: AsksFor::Message,
            thread: "t".into(),
            machine: Some("m".into()),
            made_for_it,
            agent: agent.into(),
            who: "ada".into(),
        }
    }

    #[tokio::test]
    async fn spec_threadkey_003_a_machine_of_a_person_is_never_lent_the_saved_key() {
        let world = world().saved_by("ada").await;
        let recorded = *world.record.0.lock().unwrap();
        for agent in ["claude", "codex"] {
            let theirs = ask(agent, false);
            assert_eq!(world.sign_ins.is_there(&theirs).await, Ok(()));
            assert_eq!(world.sign_ins.take(&theirs).await, Ok(SignIn::ItsOwn));
        }
        assert_eq!(*world.record.0.lock().unwrap(), recorded);
        let taken = world.sign_ins.take(&ask("claude", true)).await.unwrap();
        assert!(matches!(taken, SignIn::Lent { key, .. } if key.expose() == KEY));
    }

    #[tokio::test]
    async fn spec_threadkey_001_each_refusal_says_what_to_do() {
        let add = "Add Claude's key in Settings under Accounts.";
        let claude = ask("claude", true);
        let new = world();
        let says = new.says(&claude).await;
        assert!(
            says.contains("isn't signed in") && says.contains(add),
            "{says}"
        );
        let says = new.says(&ask("codex", true)).await;
        assert!(says.contains("can't sign in on a new machine"), "{says}");

        let says = world().saved_by("bob").await.says(&claude).await;
        assert!(
            says.contains("someone else") && says.contains(add),
            "{says}"
        );

        let world = world().saved_by("ada").await;
        *world.entry.1.lock().unwrap() = Some(SecretUnavailable::Locked);
        assert!(world.says(&claude).await.contains("Unlock it first"));
        *world.entry.1.lock().unwrap() = Some(SecretUnavailable::Unavailable);
        assert!(world.says(&claude).await.contains("Try again"));
        *world.entry.1.lock().unwrap() = None;
        *world.record.1.lock().unwrap() = true;
        let unrecorded = world.sign_ins.take(&claude).await.unwrap_err();
        assert!(unrecorded.to_string().contains("nothing ran"));
        assert!(world.sign_ins.lent(&claude, Ok(())).await.is_err());
        *world.record.1.lock().unwrap() = false;
        world.entry.write(b"{}").unwrap();
        assert!(world.says(&claude).await.contains("can't be read"));
    }
}
