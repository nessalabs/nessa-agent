use std::sync::Mutex;

use nessa_gateway_work::github_relay::application::{
    ConnectedGithub, GitHubCredentials, LiveEventStore, RelayStore,
};
use nessa_gateway_work::github_relay::domain::{Binding, Event, Page};
use nessa_github::domain::AccessToken;

use super::*;

struct Person;

fn binding(repository: &str) -> Binding {
    let name = format!("nessalabs/r{repository}");
    Binding::new(
        "11".into(),
        repository.into(),
        name,
        uuid::Uuid::from_u128(1),
    )
    .unwrap()
}

#[async_trait]
impl GitHubCredentials for Person {
    async fn token(&self) -> Result<AccessToken, Failure> {
        Err(Failure::CredentialsUnavailable)
    }

    async fn identify(&self, _: &str) -> Result<Binding, Failure> {
        Err(Failure::CredentialsUnavailable)
    }
}

#[async_trait]
impl ConnectedGithub for Person {
    fn user_id(&self) -> Option<String> {
        Some("11".into())
    }

    async fn repositories(&self) -> Result<Vec<Binding>, Failure> {
        Ok(vec![binding("42"), binding("43")])
    }
}

type Selected = (u64, usize, String, bool);

#[derive(Default)]
struct Store {
    selected: Mutex<Vec<Selected>>,
    bindings: Mutex<Vec<Binding>>,
    locked: Mutex<Option<Failure>>,
}

#[async_trait]
impl RelayStore for Store {
    async fn bindings(&self) -> Result<Vec<Binding>, Failure> {
        match self.locked.lock().unwrap().clone() {
            Some(failure) => Err(failure),
            None => Ok(self.bindings.lock().unwrap().clone()),
        }
    }

    async fn bind(&self, _: &Binding, _: bool) -> Result<(), Failure> {
        panic!("a choice binds nothing by itself")
    }

    async fn unbind(&self, _: &Binding) -> Result<(), Failure> {
        panic!("a choice unbinds nothing by itself")
    }

    async fn cursor(&self, of: &Binding) -> Result<i64, Failure> {
        if *of == binding("43") {
            return Err(Failure::Gap(9));
        }
        Ok(0)
    }

    async fn commit(&self, _: &Binding, _: i64, _: &Page) -> Result<(), Failure> {
        panic!("no page was read")
    }

    async fn gap(&self, _: &Binding, _: i64) -> Result<(), Failure> {
        panic!("no page was read")
    }

    async fn events(&self, _: &Binding) -> Result<Vec<Event>, Failure> {
        panic!("no event was asked for")
    }
}

#[async_trait]
impl LiveEventStore for Store {
    async fn select(
        &self,
        generation: u64,
        bindings: &[Binding],
        initiator: &str,
        accept_gaps: bool,
    ) -> Result<(), Failure> {
        let selected = (generation, bindings.len(), initiator.into(), accept_gaps);
        self.selected.lock().unwrap().push(selected);
        *self.bindings.lock().unwrap() = bindings.to_vec();
        Ok(())
    }
}

#[tokio::test]
async fn a_choice_and_what_stands_pass_between_the_handlers_and_the_relay() {
    let store = Arc::new(Store::default());
    let events = RelayEvents(Arc::new(Relay::new(Arc::new(Person), store.clone())));
    let choose = |generation, enabled, accept_gaps| {
        events.choose(LiveChoice {
            generation,
            enabled,
            accept_gaps,
            initiator: "ann".into(),
        })
    };
    let now = |enabled, repositories, gaps| LiveNow {
        enabled,
        repositories,
        gaps,
    };
    choose(1, true, false).await.unwrap();
    choose(2, true, true).await.unwrap();
    assert_eq!(events.now().await, Ok(now(true, 2, 1)));
    choose(3, false, true).await.unwrap();
    assert_eq!(events.now().await, Ok(now(false, 0, 0)));
    assert_eq!(
        *store.selected.lock().unwrap(),
        [
            (1, 2, "ann".into(), false),
            (2, 2, "ann".into(), true),
            (3, 0, "ann".into(), false),
        ]
    );
    for (failure, unread) in [
        (Failure::VaultLocked, LiveUnread::VaultLocked),
        (Failure::Storage, LiveUnread::Unavailable),
    ] {
        *store.locked.lock().unwrap() = Some(failure);
        assert_eq!(events.now().await, Err(unread));
    }
}

#[test]
fn a_choice_the_relay_refuses_keeps_what_the_person_can_do_about_it() {
    for (failure, told) in [
        (Failure::Capacity, NotChosen::Full),
        (Failure::VaultLocked, NotChosen::VaultLocked),
        (Failure::Storage, NotChosen::Lost),
        (Failure::Offline, NotChosen::Refused),
        (Failure::Forbidden, NotChosen::Refused),
        (Failure::CredentialsUnavailable, NotChosen::Refused),
    ] {
        assert_eq!(not_chosen(failure), told);
    }
}
