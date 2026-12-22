use crate::world::{by, sqlite};
use nessa_copies::application::CopiesStore;
use nessa_copies::domain::{
    AccountStanding, By, Cause, CopyNote, CopyRequest, FactsChange, Item, Place, Refused,
    StandingChange, StoreProblem,
};
use nessa_copies::infrastructure::{SqlCopies, SCHEMA};
use nessa_copies_core::artifact::Trouble;
use nessa_sql::{Epoch, PostgresTarget, SqlStore};

const ME: &str = "me";

fn note() -> CopyNote {
    CopyNote {
        by: By::Person(by()),
        cause: Cause::Asked,
        at_ms: 5,
    }
}

fn request(id: &str, what: &str) -> CopyRequest {
    CopyRequest {
        principal: "person".into(),
        request: id.into(),
        what: what.into(),
    }
}

fn change(to: AccountStanding, facts: FactsChange, request: Option<CopyRequest>) -> StandingChange {
    StandingChange {
        to,
        facts,
        note: note(),
        request,
    }
}

async fn is_on(store: &SqlCopies) -> AccountStanding {
    let mut to = AccountStanding::off(ME);
    to.person = "person".into();
    to.standing = to.standing.turned_on(1).unwrap().started(3);
    let first = change(to, FactsChange::Keep, Some(request("r1", "on")));
    store.change_standing(first).await.unwrap()
}

async fn standings_change_once(store: &SqlCopies) {
    let on = is_on(store).await;
    assert_eq!(on.revision, 1);
    assert_eq!(store.standings().await.unwrap(), std::slice::from_ref(&on));
    let old = AccountStanding::off(ME);
    let stale = store.change_standing(change(old, FactsChange::Keep, None));
    assert_eq!(stale.await, Err(StoreProblem::Moved));
    assert_eq!(store.was_asked(&request("r1", "on")).await, Ok(true));
    assert_eq!(store.was_asked(&request("r2", "on")).await, Ok(false));
    let reused = store.was_asked(&request("r1", "off")).await;
    assert_eq!(reused, Err(StoreProblem::RequestReused));
    let again = change(on.clone(), FactsChange::Keep, Some(request("r1", "on")));
    assert_eq!(store.change_standing(again).await, Err(StoreProblem::Moved));
    assert_eq!(store.events(ME).await.unwrap().len(), 1);
}

async fn items_are_kept_in_order(store: &SqlCopies) {
    let on = is_on(store).await;
    for name in ["b", "a", "C", "d"] {
        let mut item = Item::new(name);
        item.key = Some(format!("key_{name}"));
        item.fact = item.fact.before_saving().saved(4);
        store.write_item(ME, 3, &item, Some(9), None).await.unwrap();
    }
    let names = |after, most| async move {
        let items = store.items(ME, after, most).await.unwrap();
        items
            .iter()
            .map(|one| one.artifact.clone())
            .collect::<String>()
    };
    assert_eq!(names(None, 9).await, "Cabd");
    assert_eq!(names(Some("C"), 2).await, "ab");
    let other_run = store.write_item(ME, 4, &Item::new("a"), None, None).await;
    assert_eq!(other_run, Err(StoreProblem::Moved));
    let mut failed = store.item(ME, "a").await.unwrap();
    failed.fact = failed.fact.troubled(Trouble::Full { change: 5 });
    let written = store.write_item(ME, 3, &failed, None, Some(note()));
    let failed = Item {
        version: written.await.unwrap().version,
        ..failed
    };
    assert_eq!(store.item(ME, "a").await.unwrap(), failed);
    let standing = store.standings().await.unwrap().remove(0);
    assert_eq!(standing.last_copied_at_ms, Some(9));
    let standing = AccountStanding {
        last_copied_at_ms: None,
        ..standing
    };
    let rewritten = store.change_standing(change(standing, FactsChange::Keep, None));
    rewritten.await.unwrap();
    let standing = store.standings().await.unwrap().remove(0);
    assert_eq!(standing.last_copied_at_ms, Some(9));
    let mut off = standing;
    off.standing = off.standing.turned_off().unwrap().stopped();
    let stopped = store.change_standing(change(off, FactsChange::ForgetCopies, None));
    stopped.await.unwrap();
    let forgotten = store.item(ME, "a").await.unwrap();
    assert_eq!(forgotten.key.as_deref(), Some("key_a"));
    assert_eq!(forgotten.fact, Item::new("a").fact);
    let late = store.write_item(ME, 3, &failed, None, None).await;
    assert_eq!(late, Err(StoreProblem::Moved));
    let _ = on;
}

async fn a_write_given_up_on_changes_nothing_after_another(store: &SqlCopies) {
    is_on(store).await;
    let write = |item: Item| async move { store.write_item(ME, 3, &item, None, None).await };
    let mut item = Item::new("a");
    item.fact = item.fact.before_saving();
    let sending = write(item.clone()).await.unwrap();
    let late = Item {
        fact: sending.fact.saved(4),
        ..sending.clone()
    };
    let leaving = Item {
        fact: sending.fact.before_removing(),
        ..sending
    };
    let leaving = write(leaving).await.unwrap();
    assert_eq!(write(late.clone()).await, Err(StoreProblem::Moved));
    let gone = Item {
        fact: leaving.fact.removed(),
        ..leaving
    };
    assert_eq!(write(gone).await.unwrap(), Item::new("a"));
    assert_eq!(write(late.clone()).await, Err(StoreProblem::Moved));
    let again = write(item).await.unwrap();
    assert_eq!(write(late).await, Err(StoreProblem::Moved));
    assert_eq!(store.item(ME, "a").await.unwrap(), again);
}

async fn leaving_out_survives_other_writes(store: &SqlCopies) {
    is_on(store).await;
    let leave = |id, left_out| store.leave_out(ME, "a", left_out, note(), request(id, "a"));
    leave("r5", true).await.unwrap();
    leave("r5", true).await.unwrap();
    store
        .write_item(ME, 3, &Item::new("a"), None, None)
        .await
        .unwrap();
    assert!(store.item(ME, "a").await.unwrap().left_out);
    leave("r6", false).await.unwrap();
    assert_eq!(store.item(ME, "a").await.unwrap(), Item::new("a"));
    assert_eq!(store.events(ME).await.unwrap().len(), 3);
}

async fn what_was_seen_only_goes_up_until_it_is_made_here(store: &SqlCopies) {
    let place = Place {
        owner: ME.into(),
        gateway: "g".into(),
        artifact: "a".into(),
    };
    for (revision, answer) in [(2, true), (2, true), (1, false), (3, true), (2, false)] {
        assert_eq!(store.saw(&place, revision).await, Ok(answer));
    }
    assert_eq!(store.seen(&place).await, Ok(Some(3)));
    let seen = store.newest_seen(ME, "g").await.unwrap();
    assert_eq!(seen, [("a".to_owned(), 3)].into());
    assert_eq!(store.newest_seen(ME, "h").await.unwrap().len(), 0);
    assert_eq!(store.saw(&place, 1).await, Ok(false));
}

async fn a_failed_stop_is_recorded(store: &SqlCopies) {
    is_on(store).await;
    let refused = Refused {
        account: Some(ME.into()),
        artifact: None,
        asked: None,
        note: note(),
    };
    store.refused(refused).await.unwrap();
    let event = store.events(ME).await.unwrap().remove(1);
    assert_eq!((event.before.as_str(), event.after.as_str()), ("on", "on"));
}

macro_rules! rules {
    ($($rule:ident),*) => {
        mod on_sqlite {
            $(#[tokio::test]
            async fn $rule() {
                let (_dir, store) = super::sqlite();
                super::$rule(&store).await;
            })*
        }

        #[tokio::test]
        async fn the_same_rules_hold_on_postgres() {
            let Some(database) = postgres() else { return };
            $($rule(&on_postgres(&database, stringify!($rule))).await;)*
        }
    };
}

rules!(
    standings_change_once,
    items_are_kept_in_order,
    a_write_given_up_on_changes_nothing_after_another,
    leaving_out_survives_other_writes,
    what_was_seen_only_goes_up_until_it_is_made_here,
    a_failed_stop_is_recorded
);

fn postgres() -> Option<nessa_postgres::BlockingDatabase> {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres copies suite did not run");
        return None;
    };
    let options = nessa_postgres::PoolOptions::default();
    Some(nessa_postgres::BlockingDatabase::open(&url, options).unwrap())
}

fn on_postgres(database: &nessa_postgres::BlockingDatabase, rule: &str) -> SqlCopies {
    let target = PostgresTarget {
        database: database.clone(),
        schema: format!("copies_{}_{}", std::process::id(), rule),
    };
    let store = SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap();
    SqlCopies::new(store)
}
