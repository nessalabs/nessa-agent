use super::{container, Tools};
use nessa_databases_core::Address;
use std::fs;
use std::os::unix::fs::PermissionsExt;

const DOCKER: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$*" >> "$here/asked"
if [ "$1" = ps ]; then echo a1b2; exit 0; fi
echo "$PGUSER $PGPASSWORD" >> "$here/given"
case "$*" in
  *pg_dump*) echo "the whole database";;
  *) cat > "$here/read";;
esac
"#;

#[test]
fn spec_serverdata_001_in_a_container() {
    super::super::server::alone(carries()).unwrap();
}

async fn carries() -> Result<(), crate::Refusal> {
    let folder = tempfile::tempdir().unwrap();
    let docker = folder.path().join("docker");
    fs::write(&docker, DOCKER).unwrap();
    fs::set_permissions(&docker, fs::Permissions::from_mode(0o700)).unwrap();
    let address = Address::read("postgres://me:secret@localhost:5433/shop").unwrap();
    let tools = container(&address, &docker).await.unwrap();
    assert!(matches!(&tools, Tools::Container { id, .. } if id == "a1b2"));
    let most = std::time::Duration::from_secs(5);
    tools.carry(&address, "shop_nessa-1", most).await.unwrap();

    let said = |name: &str| fs::read_to_string(folder.path().join(name)).unwrap();
    assert_eq!(said("read"), "the whole database\n");
    assert_eq!(said("given"), "me secret\nme secret\n");
    let asked = said("asked");
    assert!(asked.starts_with("ps --format {{.ID}} --filter publish=5433\n"));
    let begins = "exec -i -e PGPASSWORD -e PGUSER a1b2";
    assert!(asked.contains(&format!("{begins} pg_dump ")), "{asked}");
    assert!(asked.contains(&format!("{begins} psql ")), "{asked}");
    assert!(!asked.contains("secret"), "{asked}");

    let elsewhere = Address::read("postgres://me@db.example.com/shop").unwrap();
    assert!(container(&elsewhere, &docker).await.is_none());
    Ok(())
}
