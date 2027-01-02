use nessa_databases::answer;
use nessa_databases_talk::{Answer, Question, Refusal, MOST_BYTES_OF_A_COPY};
use nessa_timer::clock;
use rusqlite::Connection;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn made(folder: &Path, name: &str, sql: &str) -> Connection {
    let connection = Connection::open(folder.join(name)).expect("opened");
    connection.execute_batch(sql).expect("made");
    connection
}

fn copy(folder: &Path, source: &str, to: &Path) -> Answer {
    answer(&Question::Copy {
        folder: folder.display().to_string(),
        source: source.into(),
        to: to.display().to_string(),
    })
}

fn refused(why: Refusal) -> Answer {
    Answer::Refused { refusal: why }
}

fn number(file: &Path, sql: &str) -> i64 {
    let connection = Connection::open(file).expect("opened");
    connection.query_row(sql, [], |row| row.get(0)).expect(sql)
}

#[test]
fn spec_owndata_001_one_moment_while_written() {
    for mode in ["wal", "delete"] {
        let folder = tempfile::tempdir().expect("folder");
        let at = folder.path();
        let sql = format!(
            "PRAGMA journal_mode = {mode}; CREATE TABLE a (n); CREATE TABLE b (n);
             INSERT INTO a VALUES (0); INSERT INTO b VALUES (0);
             CREATE TABLE wide AS WITH RECURSIVE c(n) AS
               (SELECT 1 UNION ALL SELECT n + 1 FROM c WHERE n < 4000)
               SELECT randomblob(4096) AS bytes FROM c;"
        );
        let writer = made(at, "dev.db", &sql);
        writer.busy_timeout(Duration::from_secs(20)).expect("waits");
        let is_over = Arc::new(AtomicBool::new(false));
        let ends = is_over.clone();
        let writes = std::thread::spawn(move || {
            while !ends.load(Ordering::SeqCst) {
                let both = "BEGIN; UPDATE a SET n = n + 1; UPDATE b SET n = n + 1; COMMIT;";
                let began = clock::os::now();
                writer.execute_batch(both).expect("written");
                std::thread::sleep(clock::os::now() - began);
            }
            writer
        });
        let copies: Vec<_> = (0..5)
            .map(|turn| at.join(format!("copy-{turn}")))
            .map(|to| (copy(at, "dev.db", &to), to))
            .collect();
        is_over.store(true, Ordering::SeqCst);
        let writer = writes.join().expect("the writer ends");
        for (answered, to) in copies {
            assert_eq!(answered, Answer::Copied, "{mode}");
            let apart = number(&to, "SELECT a.n - b.n FROM a, b");
            let rows = number(&to, "SELECT count(*) FROM wide");
            assert_eq!((apart, rows), (0, 4000), "{mode}");
        }
        let last = at.join("last");
        writer
            .execute_batch("BEGIN; UPDATE a SET n = -1")
            .expect("open");
        assert_eq!(copy(at, "dev.db", &last), Answer::Copied, "{mode}");
        assert!(number(&last, "SELECT n FROM a") >= 0);
        writer.execute_batch("COMMIT").expect("closed");
        let check = "SELECT count(*) FROM pragma_integrity_check WHERE integrity_check = 'ok'";
        assert_eq!(number(&last, check), 1);
        assert_eq!(number(&at.join("dev.db"), "SELECT n FROM a"), -1);
    }
}

#[cfg(unix)]
#[test]
fn spec_owndata_001_at_the_same_place() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    fs::create_dir_all(at.join("apps/web/prisma")).expect("folders");
    let source = "apps/web/prisma/dev.db";
    drop(made(at, source, "CREATE TABLE a (n);"));
    fs::set_permissions(at.join(source), fs::Permissions::from_mode(0o400)).expect("set");
    let to = at.join("copy");
    assert_eq!(copy(at, source, &to), Answer::Copied);
    let mode = fs::metadata(&to).expect("there").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let again = copy(at, source, &to);
    assert!(
        matches!(
            again,
            Answer::Refused {
                refusal: Refusal::Query(_)
            }
        ),
        "a copy replaces nothing: {again:?}"
    );
    for (source, why) in [
        ("gone.db", Refusal::Gone),
        ("../dev.db", Refusal::Gone),
        (".env#DATABASE_URL", Refusal::NotUnderstood),
    ] {
        let address = "DATABASE_URL=postgres://sam@localhost/shop";
        fs::write(at.join(".env"), address).expect("written");
        let other = at.join("other");
        assert_eq!(copy(at, source, &other), refused(why), "{source}");
        assert!(!other.exists());
    }
}

#[test]
fn spec_owndata_003_in_use() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let writer = made(at, "dev.db", "CREATE TABLE a (n);");
    writer.execute_batch("BEGIN EXCLUSIVE").expect("locked");
    let answered = copy(at, "dev.db", &at.join("copy"));
    assert_eq!(answered, refused(Refusal::InUse));
}

#[test]
fn spec_owndata_003_too_large() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let large = made(
        at,
        "dev.db",
        "PRAGMA page_size = 65536; CREATE TABLE a (n);",
    );
    drop(large);
    let pages = u32::try_from(MOST_BYTES_OF_A_COPY / 65_536 + 1).expect("fits");
    let mut file = OpenOptions::new()
        .write(true)
        .open(at.join("dev.db"))
        .expect("opened");
    file.set_len(u64::from(pages) * 65_536).expect("longer");
    file.seek(SeekFrom::Start(28)).expect("the header");
    file.write_all(&pages.to_be_bytes()).expect("written");
    let answered = copy(at, "dev.db", &at.join("copy"));
    assert_eq!(answered, refused(Refusal::TooLarge));
}

#[cfg(unix)]
#[test]
fn spec_owndata_001_into_a_folder_by_another_name() {
    let folder = tempfile::tempdir().expect("a folder");
    let at = folder.path();
    drop(made(
        at,
        "dev.db",
        "CREATE TABLE a (n); INSERT INTO a VALUES (7);",
    ));
    std::fs::create_dir(at.join("real")).expect("made");
    std::os::unix::fs::symlink(at.join("real"), at.join("link")).expect("linked");
    let to = at.join("link/0");
    assert_eq!(copy(at, "dev.db", &to), Answer::Copied);
    assert_eq!(number(&to, "SELECT n FROM a"), 7);
}

#[cfg(unix)]
fn put_back(folder: &Path, source: &str, from: &Path) -> Answer {
    answer(&Question::PutBack {
        folder: folder.display().to_string(),
        source: source.into(),
        from: from.display().to_string(),
    })
}

#[cfg(unix)]
#[test]
fn spec_owndata_006_while_another_program_has_it_open() {
    for (theirs, own) in [
        ("wal", "wal"),
        ("wal", "delete"),
        ("delete", "wal"),
        ("delete", "delete"),
    ] {
        let folder = tempfile::tempdir().expect("folder");
        let at = folder.path();
        let project = format!(
            "PRAGMA journal_mode = {theirs}; CREATE TABLE a (n); INSERT INTO a VALUES (1);"
        );
        drop(made(at, "project.db", &project));
        let from = at.join("aside");
        assert_eq!(copy(at, "project.db", &from), Answer::Copied);
        let chats = format!(
            "PRAGMA journal_mode = {own}; CREATE TABLE a (n); CREATE TABLE more (n);
             INSERT INTO a VALUES (2);"
        );
        let open = made(at, "dev.db", &chats);
        let seen = || open.query_row("SELECT n FROM a", [], |row| row.get::<_, i64>(0));
        assert_eq!(seen().expect("read"), 2);
        assert_eq!(put_back(at, "dev.db", &from), Answer::Copied, "{own}");
        assert_eq!(seen().expect("read"), 1, "{theirs} into {own}");
        open.execute_batch("INSERT INTO a VALUES (3)")
            .expect("goes on");
        let tables = "SELECT count(*) FROM sqlite_schema";
        assert_eq!(number(&at.join("dev.db"), tables), 1);
    }
}

#[cfg(unix)]
#[test]
fn spec_owndata_006_as_it_was_when_refused() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    drop(made(
        at,
        "from.db",
        "CREATE TABLE a (n); INSERT INTO a VALUES (1);",
    ));
    let from = at.join("from.db");
    let writer = made(
        at,
        "dev.db",
        "CREATE TABLE a (n); INSERT INTO a VALUES (2);",
    );
    writer
        .execute_batch("BEGIN IMMEDIATE; UPDATE a SET n = 3")
        .expect("open");
    assert_eq!(put_back(at, "dev.db", &from), refused(Refusal::InUse));
    writer.execute_batch("COMMIT").expect("closed");
    assert_eq!(number(&at.join("dev.db"), "SELECT n FROM a"), 3);

    std::os::unix::fs::symlink(at.join("dev.db"), at.join("link.db")).expect("linked");
    for source in ["link.db", "gone.db", "../dev.db", "notes.txt"] {
        assert_eq!(
            put_back(at, source, &from),
            refused(Refusal::Gone),
            "{source}"
        );
    }
}

#[cfg(unix)]
#[test]
fn spec_owndata_006_never_the_projects_file() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let sql = |n: u8| format!("CREATE TABLE a (n); INSERT INTO a VALUES ({n});");
    drop(made(at, "from.db", &sql(1)));
    drop(made(at, "project.db", &sql(9)));
    fs::hard_link(at.join("project.db"), at.join("dev.db")).expect("linked");
    fs::write(
        at.join("broken.db"),
        "no database, and long enough to be read",
    )
    .expect("made");
    for source in ["dev.db", "broken.db"] {
        let answered = put_back(at, source, &at.join("from.db"));
        assert_eq!(answered, refused(Refusal::Gone), "{source}");
    }
    assert_eq!(number(&at.join("project.db"), "SELECT n FROM a"), 9);

    let wal = format!("PRAGMA journal_mode = wal; {}", sql(9));
    let project = made(at, "live.db", &wal);
    drop(made(at, "own.db", &sql(2)));
    for ending in ["-wal", "-shm", "-journal"] {
        let theirs = at.join(format!("live.db{ending}"));
        if ending == "-journal" {
            fs::write(&theirs, [0; 64]).expect("made");
        }
        let before = fs::read(&theirs).expect("read");
        let beside = at.join(format!("own.db{ending}"));
        fs::hard_link(&theirs, &beside).expect("linked");
        let answered = put_back(at, "own.db", &at.join("from.db"));
        assert_eq!(answered, refused(Refusal::Gone), "{ending}");
        assert_eq!(fs::read(&theirs).expect("read"), before, "{ending}");
        fs::remove_file(beside).expect("unlinked");
    }
    drop(project);
    assert_eq!(put_back(at, "own.db", &at.join("from.db")), Answer::Copied);
}

#[cfg(unix)]
#[test]
fn spec_database_011_nothing_put_into_nessas_own_data() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    for below in ["kept/auth", "kept/conversations"] {
        fs::create_dir_all(at.join(below)).expect("folder");
    }
    let secrets = "kept/auth/secrets.sqlite3";
    drop(made(
        at,
        secrets,
        "CREATE TABLE t(n); INSERT INTO t VALUES (1)",
    ));
    drop(made(
        at,
        "from.db",
        "CREATE TABLE t(n); INSERT INTO t VALUES (2)",
    ));
    let answered = put_back(at, secrets, &at.join("from.db"));
    assert_eq!(answered, refused(Refusal::Gone));
    assert_eq!(number(&at.join(secrets), "SELECT n FROM t"), 1);
}

#[cfg(unix)]
#[test]
fn spec_owndata_006_with_pages_of_another_size() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let project = "PRAGMA page_size = 8192; CREATE TABLE a (n); INSERT INTO a VALUES (1);";
    drop(made(at, "from.db", project));
    let own = "PRAGMA journal_mode = wal; CREATE TABLE a (n); INSERT INTO a VALUES (2);";
    drop(made(at, "dev.db", own));
    assert_eq!(put_back(at, "dev.db", &at.join("from.db")), Answer::Copied);
    assert_eq!(number(&at.join("dev.db"), "SELECT n FROM a"), 1);
}
