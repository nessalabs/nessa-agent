use std::sync::Arc;

use nessa_definitions::application::Definitions;
use nessa_definitions::application::{By, Save};
use nessa_definitions::domain::{DefinitionId, Kind, Name, Owner, Piece, Says, SKILL_FILE};
use nessa_definitions_store::{CedarDefinitionPolicy, SqlDefinitions};

pub const EVERYONE: (&str, &str) = ("org", "person");

pub async fn save(definitions: &Definitions, kind: Kind, name: &str, file: &str, text: &str) {
    let owner = Owner {
        organization: EVERYONE.0.into(),
        person: EVERYONE.1.into(),
    };
    let id = DefinitionId {
        kind,
        name: Name::new(name).unwrap(),
    };
    let by = By {
        who: EVERYONE.1.into(),
        request: format!("save {name}"),
    };
    let save = Save {
        pieces: vec![Piece {
            path: file.to_owned(),
            text: Some(text.to_owned()),
            start: 0,
            end: 0,
        }],
        base: None,
        says: Says::default(),
        note: String::new(),
        seen_latest: 0,
    };
    definitions.save(&owner, &id, &by, save).await.unwrap();
}

pub async fn kept_skill() -> (tempfile::TempDir, Arc<Definitions>) {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(SqlDefinitions::open(&private.join("definitions.sqlite3")).unwrap());
    let policy = Arc::new(CedarDefinitionPolicy::new().unwrap());
    let definitions = Definitions::new(store.clone(), store, policy);
    let text = "---\nname: review\ndescription: Reviews a change\n---\n\nRead it all.\n";
    save(&definitions, Kind::Skill, "review", SKILL_FILE, text).await;
    (folder, definitions)
}
