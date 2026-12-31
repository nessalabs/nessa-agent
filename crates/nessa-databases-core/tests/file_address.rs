use nessa_databases_core::{is_named_as_sqlite, with_files_elsewhere};

const HOME: &str = "/home/sam";

fn moved(text: &str) -> String {
    with_files_elsewhere(text, Some(HOME), |path| {
        let within = path.strip_prefix("/home/sam/my app/")?;
        is_named_as_sqlite(within).then(|| format!("/copies/one two/{within}"))
    })
}

#[test]
fn spec_owndata_002_an_absolute_address() {
    for (line, now) in [
        (
            "DATABASE_URL=file:/home/sam/my app/dev.db",
            "DATABASE_URL=\"file:/copies/one two/dev.db\"",
        ),
        (
            "DATABASE_URL=\"file:///home/sam/my app/prisma/dev.db?mode=rwc\"",
            "DATABASE_URL=\"file:///copies/one two/prisma/dev.db?mode=rwc\"",
        ),
        (
            "export DB='sqlite:////home/sam/my app/dev.sqlite3' # local",
            "export DB='sqlite:////copies/one two/dev.sqlite3'",
        ),
        (
            "DB=sqlite:////home/sam/my%20app/dev.sqlite3",
            "DB=\"sqlite:////copies/one%20two/dev.sqlite3\"",
        ),
        (
            "DB=jdbc:sqlite:/home/sam/my app/a.db;busy=1",
            "DB=\"jdbc:sqlite:/copies/one two/a.db;busy=1\"",
        ),
        ("DB=/home/sam/my app/a.db", "DB=\"/copies/one two/a.db\""),
    ] {
        assert_eq!(moved(line), now, "{line}");
    }
}

#[test]
fn spec_owndata_002_an_address_put_together() {
    let put_together = "ROOT=/home/sam/my app\nDB=file:${ROOT}/dev.db\n";
    assert_eq!(
        moved(put_together),
        "ROOT=/home/sam/my app\nDB=\"file:/copies/one two/dev.db\"\n"
    );
    for line in [
        "DB=~/my app/dev.db",
        "DB=$HOME/my app/dev.db",
        "DB=${HOME}/my app/dev.db",
    ] {
        assert_eq!(moved(line), "DB=\"/copies/one two/dev.db\"", "{line}");
    }
}

#[test]
fn spec_owndata_002_others_stay() {
    let text = "# the app\r\n\nKEY='a=b' # one\r\nPORT = 3000\nDB=file:./dev.db\n\
        DB2=sqlite:///dev.db\nPG=postgres://sam@localhost/home/sam/my app/dev.db\n\
        OUT=/home/sam/my app/out.log\nOTHER=/home/sam/other/dev.db\n\
        EMPTY=\nnot a line\nLONG=\"-----BEGIN\n/home/sam/my app/dev.db\n-----END\"";
    assert_eq!(moved(text), text);
    assert_eq!(with_files_elsewhere(text, None, |_| None), text);
}
