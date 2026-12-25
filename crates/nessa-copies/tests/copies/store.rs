use crate::world::{by, id, sqlite};
use nessa_copies::application::{asked_what, CopiesStore, CopyHost, KeptCopies};
use nessa_copies::domain::{
    ByPerson, Item, LeaveOut, Place, Refused, Standing, StoreProblem, Trouble,
};
use nessa_copies::infrastructure::{SqlCopies, SCHEMA};
use nessa_data::{Epoch, PostgresTarget, SqlStore};
use nessa_sync::publishing::application::{Ask, Asked, Cause, Changed, Facts, Record};
use nessa_sync::publishing::infrastructure::{check_store, StoreSamples};
use std::sync::Arc;
use std::time::Duration;

const ME: &str = "me";

fn asked(request: &str, what: Ask) -> Asked<ByPerson> {
    Asked {
        by: by(),
        request: id(request),
        account: id(ME),
        what,
    }
}

fn change<T>(before: u64, to: T, cause: Option<Cause>) -> Changed<T, ByPerson> {
    Changed {
        before,
        to,
        record: cause.map(|cause| Record {
            cause,
            by: Some(by()),
            asked: None,
        }),
        at_ms: 5,
    }
}

async fn is_on(store: &SqlCopies) -> Standing {
    let off = Standing::off(id(ME));
    let to = off
        .turned_on("person".into(), id("r1"), 1, Duration::from_secs(60))
        .unwrap();
    let mut first = change(0, to.started(3), Some(Cause::Asked));
    first.record.as_mut().unwrap().asked = Some(asked("r1", Ask::TurnOn));
    let version = store.change_standing(first, Facts::Keep).await.unwrap();
    let on = store.standings().await.unwrap().remove(0);
    assert_eq!(on.standing.version, version);
    on.standing
}

async fn the_engine_finds_all_it_rests_on(store: SqlCopies) {
    let samples = StoreSamples {
        owner: "person".into(),
        by: by(),
        held: "key_a".into(),
    };
    check_store::<CopyHost>(&KeptCopies(Arc::new(store)), &samples).await;
}

async fn a_request_is_remembered_with_its_change(store: &SqlCopies) {
    is_on(store).await;
    let on = asked_what(&asked("r1", Ask::TurnOn));
    let off = asked_what(&asked("r1", Ask::TurnOff));
    assert_eq!(store.was_asked(&by(), "r1", &on).await, Ok(true));
    assert_eq!(store.was_asked(&by(), "r2", &on).await, Ok(false));
    let reused = store.was_asked(&by(), "r1", &off).await;
    assert_eq!(reused, Err(StoreProblem::RequestReused));
    assert_eq!(store.events(ME).await.unwrap().len(), 1);
}

async fn the_last_copy_time_moves_with_what_a_copy_says(store: &SqlCopies) {
    let on = is_on(store).await;
    let last = || async { store.standings().await.unwrap()[0].last_copied_at_ms };
    let write = |before, item: Item, at_ms| async move {
        let mut write = change(before, item, None);
        write.at_ms = at_ms;
        store.write_item(&id(ME), 3, write).await.unwrap()
    };
    let mut item = Item::unknown(id("a"));
    item.fact = item.fact.before_sending();
    let version = write(0, item.clone(), 7).await;
    assert_eq!(last().await, None);
    item.fact = item.fact.sent(4);
    let version = write(version, item.clone(), 9).await;
    assert_eq!(last().await, Some(9));
    item.fact = item.fact.troubled(Trouble::Full { change: 5 });
    write(version, item, 11).await;
    assert_eq!(last().await, Some(9));
    let off = on.clone().turned_off().unwrap();
    let off = store.change_standing(change(on.version, off, None), Facts::Keep);
    off.await.unwrap();
    assert_eq!(last().await, Some(9));
}

async fn leaving_out_survives_other_writes(store: &SqlCopies) {
    is_on(store).await;
    let leave = |request: &str, left_out| {
        store.leave_out(LeaveOut {
            account: id(ME),
            artifact: id("a"),
            left_out,
            by: by(),
            request: request.into(),
            at_ms: 5,
        })
    };
    let kept = || async { store.item(&id(ME), &id("a")).await.unwrap() };
    let nothing = kept().await;
    leave("r5", true).await.unwrap();
    leave("r5", true).await.unwrap();
    let left_out = kept().await;
    assert!(left_out.left_out);
    let mut item = left_out.item;
    item.fact = item.fact.before_sending();
    let sending = change(item.version, item.clone(), None);
    let version = store.write_item(&id(ME), 3, sending).await.unwrap();
    assert!(kept().await.left_out);
    let empty = Item::unknown(id("a"));
    let removed = change(version, empty, Some(Cause::NotWanted));
    store.write_item(&id(ME), 3, removed).await.unwrap();
    assert!(kept().await.left_out);
    leave("r6", false).await.unwrap();
    let after = kept().await;
    assert_eq!(
        (after.left_out, after.item.fact),
        (false, nothing.item.fact)
    );
    let causes = store.events(ME).await.unwrap();
    let causes: Vec<_> = causes.iter().map(|one| one.cause.as_str()).collect();
    assert_eq!(causes, ["asked", "asked", "left_out", "asked"]);
}

async fn a_removal_keeps_the_reason_it_began_with(store: &SqlCopies) {
    is_on(store).await;
    let leave = |request: &str, left_out| {
        store.leave_out(LeaveOut {
            account: id(ME),
            artifact: id("a"),
            left_out,
            by: by(),
            request: request.into(),
            at_ms: 5,
        })
    };
    let write = |before, item: Item, cause| async move {
        let change = change(before, item, cause);
        store.write_item(&id(ME), 3, change).await.unwrap()
    };
    let mut item = Item::unknown(id("a"));
    item.fact = item.fact.before_sending().sent(4);
    let version = write(0, item.clone(), None).await;
    leave("r5", true).await.unwrap();
    item.fact = item.fact.before_removing();
    let version = write(version, item.clone(), None).await;
    leave("r6", false).await.unwrap();
    let gone = Item::unknown(id("a"));
    let version = write(version, gone.clone(), Some(Cause::NotWanted)).await;
    item.fact = item.fact.before_removing();
    let version = write(version, item, None).await;
    write(version, gone, Some(Cause::NotWanted)).await;
    let events = store.events(ME).await.unwrap();
    let causes: Vec<_> = events[3..].iter().map(|one| one.cause.as_str()).collect();
    assert_eq!(causes, ["left_out", "artifact_gone"]);
}

async fn leaving_out_does_not_stop_a_write_in_hand(store: &SqlCopies) {
    is_on(store).await;
    let mut item = Item::unknown(id("a"));
    item.fact = item.fact.before_sending();
    let sending = change(0, item.clone(), None);
    let version = store.write_item(&id(ME), 3, sending).await.unwrap();
    let wish = LeaveOut {
        account: id(ME),
        artifact: id("a"),
        left_out: true,
        by: by(),
        request: "r5".into(),
        at_ms: 5,
    };
    store.leave_out(wish).await.unwrap();
    item.fact = item.fact.sent(4);
    let sent = change(version, item, None);
    store.write_item(&id(ME), 3, sent).await.unwrap();
    let kept = store.item(&id(ME), &id("a")).await.unwrap();
    assert_eq!((kept.left_out, kept.item.fact.says), (true, Some(4)));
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
    let seen = store.seen(&id(ME), &id("g"), &[id("a"), id("b")]).await;
    assert_eq!(seen, Ok(vec![(id("a"), 3)]));
    let elsewhere = store.seen(&id(ME), &id("h"), &[id("a")]).await;
    assert_eq!(elsewhere, Ok(Vec::new()));
    assert_eq!(store.saw(&place, 1).await, Ok(false));
}

async fn a_failed_stop_is_recorded(store: &SqlCopies) {
    is_on(store).await;
    let refused = Refused {
        account: Some(ME.into()),
        artifact: None,
        asked: None,
        by: None,
        cause: "cloud_unavailable",
        at_ms: 5,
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

            #[tokio::test]
            async fn the_engine_finds_all_it_rests_on() {
                let (_dir, store) = super::sqlite();
                super::the_engine_finds_all_it_rests_on(store).await;
            }
        }

        #[tokio::test]
        async fn the_same_rules_hold_on_postgres() {
            let Some(database) = postgres() else { return };
            $($rule(&on_postgres(&database, stringify!($rule))).await;)*
            the_engine_finds_all_it_rests_on(on_postgres(&database, "engine")).await;
        }
    };
}

rules!(
    a_request_is_remembered_with_its_change,
    the_last_copy_time_moves_with_what_a_copy_says,
    leaving_out_survives_other_writes,
    leaving_out_does_not_stop_a_write_in_hand,
    a_removal_keeps_the_reason_it_began_with,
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
