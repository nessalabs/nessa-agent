#![cfg(feature = "encryption")]

use nessa_data::local::{open_encrypted, DatabaseKey, Schema};
use std::{sync::Barrier, thread};

#[test]
fn encrypted_databases_opened_at_the_same_moment_all_open() {
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let schema = Schema::new("CREATE TABLE kept(value TEXT);\nPRAGMA user_version = 1;").unwrap();
    let together = Barrier::new(8);
    thread::scope(|scope| {
        for number in 0..8 {
            let (private, schema, together) = (&private, &schema, &together);
            scope.spawn(move || {
                let path = private.join(format!("{number}.sqlite3"));
                together.wait();
                open_encrypted(&path, schema, &DatabaseKey::new([number; 32])).unwrap();
            });
        }
    });
}
