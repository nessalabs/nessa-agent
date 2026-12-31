use super::{ChatDatabase, ChatDatabases, DatabaseSetBack, MissingDatabase};

fn one(path: &str, missing: Option<MissingDatabase>) -> ChatDatabase {
    ChatDatabase {
        is_on_a_server: false,
        name_there: None,
        path: path.into(),
        source: None,
        missing,
        can_be_set_back: true,
        set_back: None,
    }
}

fn told(items: Vec<ChatDatabase>, is_all: bool) -> Option<String> {
    ChatDatabases { items, is_all }.told()
}

#[test]
fn spec_owndata_003_the_agent_is_told() {
    assert_eq!(told(Vec::new(), true), None);

    let copied = vec![one("dev.db", None), one("api/prisma/dev.db", None)];
    let says = told(copied, true).expect("copies are told");
    assert!(says.contains("`dev.db`, `api/prisma/dev.db`"), "{says}");
    assert!(!says.contains("instead"), "{says}");

    let missing = vec![one("big.db", Some(MissingDatabase::TooLarge))];
    let says = told(missing, true).expect("what is missing is told");
    assert!(
        says.contains("`big.db` has no copy here: it is larger"),
        "{says}"
    );
    assert!(says.contains("Don't use the project's own data"), "{says}");

    let says = told(Vec::new(), false).expect("a search that failed is told");
    assert!(says.contains("may be missing here"), "{says}");
}

#[test]
fn spec_owndata_007_each_time_has_its_own_words() {
    let after = |times, is_over| {
        let set_back = Some(DatabaseSetBack { times, is_over });
        let database = ChatDatabase {
            set_back,
            ..one("dev.db", None)
        };
        told(vec![database], true).expect("told")
    };
    let mut all = vec![told(vec![one("dev.db", None)], true).expect("told")];
    all.extend([
        after(1, false),
        after(1, true),
        after(2, false),
        after(2, true),
    ]);
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count);
    assert!(after(1, false).contains("can't tell if that was done"));
    assert!(after(1, true).contains("back to what the project has"));
}

#[test]
fn spec_owndata_003_a_long_list_fits() {
    let path = |at: usize, length: usize| format!("{at}{}.db", "é".repeat(length / 2));
    for length in [8, 400, 4000] {
        let set_back = |times| {
            Some(DatabaseSetBack {
                times,
                is_over: true,
            })
        };
        let all = |times| {
            let own = (0..20).map(|at| ChatDatabase {
                set_back: set_back(times),
                ..one(&path(at, length), None)
            });
            let not_ignored = Some(MissingDatabase::NotIgnored);
            let missing = (0..200).map(|at| one(&path(at, length), not_ignored));
            told(own.chain(missing).collect(), false).expect("told")
        };
        let says = all(1);
        assert!(says.len() <= 8192, "{}", says.len());
        assert!(says.contains("has its own copy"), "{says}");
        assert!(says.contains("more back to what the project has"), "{says}");
        assert!(says.contains("more have no copy here."), "{says}");
        assert!(says.contains("may be missing here"), "{says}");
        assert!(says.contains("Don't use the project's own data"), "{says}");
        assert_ne!(says, all(2));
    }
}

#[test]
fn spec_owndata_003_nothing_after_something() {
    let none = ChatDatabases {
        items: Vec::new(),
        is_all: true,
    };
    assert_eq!(none.told_after(None), None);
    let now = none.told_after(Some("before")).expect("a change is told");
    assert!(now.contains("no longer holds"), "{now}");
    assert_eq!(none.told_after(Some(&now)), Some(now));
}

#[test]
fn spec_serverdata_003_shared_is_said() {
    let on_a_server = |path: &str, missing| ChatDatabase {
        is_on_a_server: true,
        name_there: None,
        ..one(path, missing)
    };
    let own = on_a_server("localhost:5432/shop", None);
    let says = told(vec![own.clone()], true).expect("told");
    assert!(
        says.contains("own copy of the project's Postgres data: `localhost:5432/shop`."),
        "{says}"
    );
    assert!(
        !says.contains("SQLite") && !says.contains("instead"),
        "{says}"
    );
    let shared = on_a_server("db.example.com:5432/shop", Some(MissingDatabase::Shared));
    let says = told(vec![own.clone(), shared.clone()], true).expect("told");
    assert!(
        says.contains("shared with everyone who uses them: `db.example.com:5432/shop`."),
        "{says}"
    );
    assert!(
        !says.contains("has no copy here") && !says.contains("instead"),
        "{says}"
    );
    let off = on_a_server("localhost:5433/shop", Some(MissingDatabase::ServerOff));
    let says = told(vec![own, off, shared], true).expect("told");
    assert!(
        says.contains("`localhost:5433/shop` has no copy here: its server couldn't be reached."),
        "{says}"
    );
    assert!(
        says.contains("Don't use the project's own data instead."),
        "{says}"
    );
}
