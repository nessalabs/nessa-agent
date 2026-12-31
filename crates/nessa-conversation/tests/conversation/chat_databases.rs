use super::{ChatDatabases, MissingDatabase};

#[test]
fn spec_owndata_003_the_agent_is_told() {
    let none = ChatDatabases {
        own: Vec::new(),
        missing: Vec::new(),
        is_all: true,
    };
    assert_eq!(none.told(), None);

    let copied = ChatDatabases {
        own: vec!["dev.db".into(), "api/prisma/dev.db".into()],
        ..none.clone()
    };
    let told = copied.told().expect("copies are told");
    assert!(told.contains("`dev.db`, `api/prisma/dev.db`"), "{told}");
    assert!(!told.contains("instead"), "{told}");

    let missing = ChatDatabases {
        missing: vec![("big.db".into(), MissingDatabase::TooLarge)],
        ..none.clone()
    };
    let told = missing.told().expect("what is missing is told");
    assert!(
        told.contains("`big.db` has no copy here: it is larger"),
        "{told}"
    );
    assert!(told.contains("Don't open the project's own file"), "{told}");

    let unknown = ChatDatabases {
        is_all: false,
        ..none
    };
    let told = unknown.told().expect("a search that failed is told");
    assert!(told.contains("may be missing here"), "{told}");
}

#[test]
fn spec_owndata_003_a_long_list_fits() {
    let path = |at: usize, length: usize| format!("{at}{}.db", "é".repeat(length / 2));
    for length in [8, 400, 4000] {
        let databases = ChatDatabases {
            own: (0..20).map(|at| path(at, length)).collect(),
            missing: (0..200)
                .map(|at| (path(at, length), MissingDatabase::NotIgnored))
                .collect(),
            is_all: false,
        };
        let told = databases.told().expect("told");
        assert!(told.len() <= 8192, "{}", told.len());
        assert!(told.contains("has its own copy"), "{told}");
        assert!(told.contains("more have no copy here."), "{told}");
        assert!(told.contains("may be missing here"), "{told}");
        assert!(told.contains("Don't open the project's own file"), "{told}");
    }
}

#[test]
fn spec_owndata_003_nothing_after_something() {
    let none = ChatDatabases {
        own: Vec::new(),
        missing: Vec::new(),
        is_all: true,
    };
    assert_eq!(none.told_after(None), None);
    let now = none.told_after(Some("before")).expect("a change is told");
    assert!(now.contains("no longer holds"), "{now}");
    assert_eq!(none.told_after(Some(&now)), Some(now));
}
