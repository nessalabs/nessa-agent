use super::super::programs::{Programs, ProgramsHere, Run};
use super::{carried, container, Tools};
use crate::Refusal;
use nessa_databases_core::Address;
use std::cell::RefCell;
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn spec_serverdata_001_in_a_container() {
    super::super::server::alone(carries()).unwrap();
}

#[cfg(unix)]
async fn carries() -> Result<(), crate::Refusal> {
    let folder = tempfile::tempdir().unwrap();
    let docker = folder.path().join("docker");
    let text = folder.path().join("docker.text");
    fs::write(&text, DOCKER).unwrap();
    fs::set_permissions(&text, fs::Permissions::from_mode(0o700)).unwrap();
    let copies = Run::new("/bin/cp").args([&text, &docker]);
    assert!(ProgramsHere.said(copies).await.is_some());
    let address = Address::read("postgres://me:secret@localhost:5433/shop").unwrap();
    let tools = container(&ProgramsHere, &address, &docker).await.unwrap();
    assert!(matches!(&tools, Tools::Container { id, .. } if id == "a1b2"));
    let most = std::time::Duration::from_secs(5);
    let (reads, writes) = tools.carry(&address, "shop_nessa-1", most);
    assert!(ProgramsHere.pipes(reads, writes).await);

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
    assert!(container(&ProgramsHere, &elsewhere, &docker)
        .await
        .is_none());
    Ok(())
}

struct Pretend {
    versions: Vec<(&'static str, &'static str)>,
    has_docker: bool,
    works: bool,
    ran: RefCell<Vec<PathBuf>>,
}

impl Programs for Pretend {
    fn is_there(&self, program: &Path) -> bool {
        if program.ends_with("docker") {
            return self.has_docker && program == Path::new("/usr/local/bin/docker");
        }
        let has = |(one, _): &(&str, _)| Some(Path::new(one)) == program.parent();
        self.versions.iter().any(has)
    }

    fn names_in(&self, folder: &Path) -> Vec<String> {
        let within = |(one, _): &(&str, _)| {
            let rest = Path::new(one).strip_prefix(folder).ok()?;
            Some(rest.iter().next()?.to_str()?.to_owned())
        };
        self.versions.iter().filter_map(within).collect()
    }

    async fn said(&self, run: Run) -> Option<String> {
        if run.program.ends_with("docker") {
            return Some("a1b2\n".into());
        }
        let folder = run.program.parent()?;
        let (_, version) = self
            .versions
            .iter()
            .find(|(one, _)| Path::new(one) == folder)?;
        (!version.is_empty()).then(|| format!("pg_dump (PostgreSQL) {version}\n"))
    }

    async fn pipes(&self, reads: Run, writes: Run) -> bool {
        assert_eq!(reads.program.parent(), writes.program.parent());
        self.ran.borrow_mut().push(reads.program);
        self.works
    }
}

#[test]
fn spec_serverdata_001_what_no_program_can_do() {
    let address = Address::read("postgres://me:secret@localhost:5433/shop").unwrap();
    let carries = |versions: &[(&'static str, &'static str)], has_docker, works| {
        let programs = Pretend {
            versions: versions.to_vec(),
            has_docker,
            works,
            ran: RefCell::default(),
        };
        let most = Duration::from_secs(5);
        let carried = super::super::server::alone(async {
            Ok(carried(&programs, &address, "shop_nessa-1", 16, most).await)
        });
        (carried.unwrap(), programs.ran.into_inner())
    };
    let old = ("/usr/bin", "15.4");
    let same = ("/usr/lib/postgresql/16/bin", "16.2 (Debian 16.2-1)");
    let newer = ("/usr/local/bin", "17.0");
    let stuck = ("/opt/homebrew/bin", "");
    let with = |folder: &str, program: &str| vec![Path::new(folder).join(program)];
    let docker = with("/usr/local/bin", "docker");

    assert_eq!(carries(&[], false, true), (Err(Refusal::NoProgram), vec![]));
    let unfit = carries(&[old, stuck], false, true);
    assert_eq!(unfit, (Err(Refusal::NoProgram), vec![]));
    assert_eq!(carries(&[old], true, true), (Ok(()), docker.clone()));
    let first = carries(&[newer, same, old], true, true);
    assert_eq!(first, (Ok(()), with(same.0, "pg_dump")));
    assert_eq!(carries(&[newer], true, true), (Ok(()), docker));
    assert_eq!(carries(&[newer], false, true).1, with(newer.0, "pg_dump"));
    let failed = carries(&[same], false, false).0;
    assert!(matches!(failed, Err(Refusal::Query { .. })), "{failed:?}");
}

#[test]
fn spec_serverdata_003_a_failed_copy_ends_at_once() {
    let ended = super::super::server::alone(async {
        let writes_on =
            Run::new("/bin/sh").args(["-c", "while echo a line of the dump; do :; done"]);
        let stops = Run::new("/bin/sh").args(["-c", "exit 3"]);
        let pipes = ProgramsHere.pipes(writes_on, stops);
        Ok(nessa_timer::clock::timeout(Duration::from_secs(10), pipes).await)
    });
    assert_eq!(ended.unwrap().ok(), Some(false));
}
