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
