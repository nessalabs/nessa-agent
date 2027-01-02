use nessa_databases_core::{
    database_it_is_beside, is_named_as_sqlite, with_files_elsewhere, Known,
};

fn home() -> Known {
    Known::home(Some("/home/sam/"))
}

fn from_project(project: &str, text: &str, mut known: Known) -> Option<String> {
    known.learn(&[text.to_owned()]);
    with_files_elsewhere(text, &known, |path| {
        let within = path.strip_prefix(project)?.strip_prefix('/')?;
        is_named_as_sqlite(within).then(|| format!("/copies/one two/{within}"))
    })
}

fn moved(text: &str) -> String {
    from_project("/home/sam/my app", text, home()).unwrap()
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
            "export DB='sqlite:////home/sam/my app/dev.sqlite3' # local\r\n",
            "export DB='sqlite:////copies/one two/dev.sqlite3' # local\r\n",
        ),
        (
            "DB=sqlite:////home/sam/my%20app/caf%C3%A9.db",
            "DB=sqlite:////copies/one%20two/caf%C3%A9.db",
        ),
        (
            "DB=file:%2Fhome%2fsam%2Fmy%20app%2Fdev.db",
            "DB=file:/copies/one%20two/dev.db",
        ),
        (
            "DB=file:%2F%2F%2Fhome%2Fsam/my%20app/dev.db",
            "DB=file:%2F%2F/copies/one%20two/dev.db",
        ),
        (
            "DB=jdbc:sqlite:/home/sam/my app/a.db;busy=1\t# local\r\n",
            "DB=\"jdbc:sqlite:/copies/one two/a.db;busy=1\"\t# local\r\n",
        ),
        (
            "DB = `/home/sam/my app/a.db`",
            "DB = `/copies/one two/a.db`",
        ),
        ("DB: /home/sam/my app/a.db", "DB: /copies/one two/a.db"),
        (
            "DBS=/home/sam/my app/a.db,/home/sam/my app/b.db",
            "DBS=\"/copies/one two/a.db,/copies/one two/b.db\"",
        ),
        (
            "RUN=\"/home/sam/my app/bin/save --from /home/sam/my app/a.db\"",
            "RUN=\"/home/sam/my app/bin/save --from /copies/one two/a.db\"",
        ),
        (
            "DB=file://localhost/home/sam/my app/a.db",
            "DB=\"file://localhost/copies/one two/a.db\"",
        ),
        (
            "DB=\"${DB:-/home/sam/my app/a.db}\";",
            "DB=\"${DB:-/copies/one two/a.db}\";",
        ),
        (
            "ROOT=\nDB=\"file:${ROOT:-/home/sam/my app}/dev.db\"",
            "ROOT=\nDB=\"file:${ROOT:-/copies/one two}/dev.db\"",
        ),
        (
            "DB=\"${A-file:/home/sam}/my app/${B:-${C:-dev}}.db\"",
            "DB=\"file:/copies/one two/${B:-${C:-dev}}.db\"",
        ),
        (
            "DB='${A:-${B:-/home/sam}/my app/dev.db}'",
            "DB='${A:-/copies/one two/dev.db}'",
        ),
        (
            "DB='${A:-/home/sam/${B:-my app}/dev.db}'",
            "DB='${A:-/copies/one two/dev.db}'",
        ),
        (
            "DB='${A:-${B:-/home/sam}/my app}/dev.db'",
            "DB='${A:-/copies/one two}/dev.db'",
        ),
        (
            "R='/home/sam/my app'\nDB='file:${R:?not set}/dev.db'",
            "R='/home/sam/my app'\nDB='file:/copies/one two/dev.db'",
        ),
        (
            "R='/home/sam/my app'\nDB='${R:+file:$R/dev.db}'",
            "R='/home/sam/my app'\nDB='${R:+file:/copies/one two/dev.db}'",
        ),
        (
            "X=\nDB='${X+file:/home/sam/my app/dev.db}'",
            "X=\nDB='${X+file:/copies/one two/dev.db}'",
        ),
        (
            "DB='file:${X:+x}${Y:-/home/sam}/my app/dev.db'",
            "DB='file:${X:+x}/copies/one two/dev.db'",
        ),
        (
            "ALL='a.db;/home/sam/my app/b.db'",
            "ALL='a.db;/copies/one two/b.db'",
        ),
        (
            "LONG=\"first\n  /home/sam/my app/dev.db\nlast\"",
            "LONG=\"first\n  /copies/one two/dev.db\nlast\"",
        ),
    ] {
        assert_eq!(moved(line), now, "{line}");
    }
    for project in ["/home/sam/R&D", "/home/sam/C#", "/home/sam/a;b?c"] {
        let line = format!("DB='file:{project}/dev.db'");
        let now = from_project(project, &line, home()).unwrap();
        assert_eq!(now, "DB='file:/copies/one two/dev.db'");
    }
}

#[test]
fn spec_owndata_002_an_address_put_together() {
    for by in ["${ROOT}", "$ROOT"] {
        let text = format!("ROOT=/home/sam/my app\nDB=\"file:{by}/dev.db?key=${{KEY}}&a=$B\"\n");
        let now = "ROOT=/home/sam/my app\nDB=\"file:/copies/one two/dev.db?key=${KEY}&a=$B\"\n";
        assert_eq!(moved(&text), now);
    }
    for line in [
        "DB=~/my app/dev.db",
        "DB=$HOME/my app/dev.db",
        "DB=${HOME}/my app/dev.db",
    ] {
        assert_eq!(moved(line), "DB=\"/copies/one two/dev.db\"", "{line}");
    }
    for root in ["$HOME/my app", "~/my app", "'/home/sam/my app' # here"] {
        let text = format!("ROOT={root}\nDB=\"file:$ROOT/dev.db\"\n");
        let now = format!("ROOT={root}\nDB=\"file:/copies/one two/dev.db\"\n");
        assert_eq!(moved(&text), now);
    }
    let texts = [
        "ROOT=/srv/app\nDB=file:${ROOT}/a.db\n",
        "ROOT=/home/sam/my app\nDB=file:${ROOT:-/x}/b.db\n",
        "TOP=$BASE/my app\nDB=$TOP/c.db\nBASE=/home/sam\n",
        "D=/srv/d.db\nDB=${D:-/home/sam/my app/d.db}\nBASE=/srv\nEND=$END$END/x\n",
    ]
    .map(str::to_owned);
    let mut known = home();
    known.learn(&texts);
    for (text, name) in texts.iter().zip(["a", "b", "c", "d"]) {
        let now = from_project("/home/sam/my app", text, known.clone()).unwrap();
        assert!(now.contains(&format!("/copies/one two/{name}.db")), "{now}");
    }
    let mut known = home();
    let beside = "PLACE='file:/home/sam/my app'\nBOTH=/home/sam/my app/a.db:/home/sam/my app/b.db";
    known.learn(&[beside.to_owned()]);
    let text = "DB=\"${PLACE}/dev.db\"\nALL=\"$BOTH\"\n";
    assert_eq!(
        from_project("/home/sam/my app", text, known).unwrap(),
        "DB=\"file:/copies/one two/dev.db\"\nALL=\"$BOTH\"\n"
    );
}

#[test]
fn spec_owndata_002_a_path_the_new_one_ends_in() {
    let to = |path: &str| (path == "/data/dev.db").then(|| "/copies/one/data/dev.db".to_owned());
    for (before, after) in [
        ("DB=file:/data/dev.db", "DB=file:/copies/one/data/dev.db"),
        (
            "DB=sqlite:///data/dev.db",
            "DB=sqlite:///copies/one/data/dev.db",
        ),
        ("DB=/data/dev.db", "DB=/copies/one/data/dev.db"),
        (
            "R=/data\nDB=file:$R/dev.db",
            "R=/data\nDB=file:/copies/one/data/dev.db",
        ),
    ] {
        let mut known = home();
        known.learn(&[before.to_owned()]);
        assert_eq!(with_files_elsewhere(before, &known, to).unwrap(), after);
    }
}

#[test]
fn spec_owndata_002_others_stay() {
    let text = "# the app /home/sam/my app/dev.db\r\n\nKEY='a=b' # one\r\nPORT = 3000\nDB=file:./dev.db\n\
        DB2=sqlite:///dev.db\nPG=postgres://sam@localhost/home/sam/my app/dev.db\n\
        PORT=3000 # /home/sam/my app/dev.db\nOUT=/home/sam/my app/out.log\nOTHER=/home/sam/other/dev.db\nBAK=/home/sam/my app/dev.db.bak\n\
        EMPTY=\nnot a line\nX=${X}/home/sam/my app/dev.db\nODD=${\nPRICE=$5 100%\nLONG=\"-----BEGIN\nabc/def+/\n-----END\"";
    assert_eq!(moved(text), text);
}

#[test]
fn spec_owndata_002_what_can_not_be_written_is_refused() {
    let to = |_: &str| Some("/copies/a\"b/dev.db".to_owned());
    assert_eq!(with_files_elsewhere("DB=\"/a/dev.db\"", &home(), to), None);
    let same = |path: &str| Some(path.to_owned());
    assert_eq!(with_files_elsewhere("DB=/a/dev.db", &home(), same), None);
}

#[test]
fn a_file_sqlite_keeps_beside_a_database() {
    for ending in ["-wal", "-shm", "-journal"] {
        let path = format!("a/dev.sqlite3{ending}");
        assert_eq!(database_it_is_beside(&path), Some("a/dev.sqlite3"));
    }
    assert_eq!(database_it_is_beside("a/song-wal"), None);
    assert_eq!(database_it_is_beside("a/dev.db"), None);
}

#[test]
fn spec_owndata_002_a_variable_stays_a_variable() {
    let dev = "BASE=/srv\nAPP=my app\nDB_PATH='/home/sam/my app/dev.db'\nURL=file:${DB_PATH}\nN=dev\nROOT='/home/sam/my app'\nBY=\"${ROOT}/${N}.db\"\n";
    let test = "DB_PATH='/home/sam/my app/test.db'\nN=test\n";
    let local = "BASE=/home/sam\nAPP=other\n";
    let mut known = home();
    known.learn(&[dev, test, local].map(str::to_owned));
    let project = "/home/sam/my app";
    let to = "/copies/one two";
    let now = from_project(project, dev, known.clone()).unwrap();
    let expected = format!("BASE=/srv\nAPP=my app\nDB_PATH='{to}/dev.db'\nURL=file:${{DB_PATH}}\nN=dev\nROOT='/home/sam/my app'\nBY=\"{to}/${{N}}.db\"\n");
    assert_eq!(now, expected);
    let now = from_project(project, "DB='${BASE}/${APP}/all.db'\n", known.clone()).unwrap();
    assert_eq!(now, format!("DB='{to}/all.db'\n"));
    known.learn_fixed(&["DB_PATH='/home/sam/my app/dev.db'".to_owned()]);
    let now = from_project(project, "URL='file:${DB_PATH}'\n", known).unwrap();
    assert_eq!(now, format!("URL='file:{to}/dev.db'\n"));
}

#[test]
fn spec_owndata_002_a_value_that_is_known_late_is_not_crowded_out() {
    let mut text: String = (0..8).map(|at| format!("A=$B-{at}\n")).collect();
    text.push_str("DB=$A\nA=$C\nC='/home/sam/my app/dev.db'\n");
    let mut known = home();
    known.learn_fixed(std::slice::from_ref(&text));
    known.learn(&[text]);
    let now = from_project("/home/sam/my app", "URL='$DB'\n", known).unwrap();
    assert_eq!(now, "URL='/copies/one two/dev.db'\n");
}

#[test]
fn spec_owndata_002_a_file_that_grows_too_large_is_refused() {
    let long = "a".repeat(4096);
    let text = format!("A={long}\nB={}\n", "$A".repeat(30_000));
    assert_eq!(from_project("/home/sam/my app", &text, home()), None);
    let deep = format!("A={}{}\n", "${B:-".repeat(9_000), "}".repeat(9_000));
    assert_eq!(from_project("/home/sam/my app", &deep, home()), None);
    let many = format!("A=/{}\n", ",a".repeat(30_000));
    assert_eq!(from_project("/home/sam/my app", &many, home()), Some(many));
}

#[test]
fn spec_owndata_002_no_value_is_forgotten() {
    let project = "/home/sam/my app";
    let database = "DB_PATH='/home/sam/my app/dev.db'\n";
    let others = |many: usize| -> String {
        let one = |at| format!("DB_PATH=/elsewhere/{at}.db\n");
        (0..many).map(one).collect()
    };
    let url = "URL='file:${DB_PATH}'\n";
    let with = |many| {
        let mut known = home();
        let text = format!("{}{database}", others(many));
        known.learn_fixed(std::slice::from_ref(&text));
        known.learn(&[text]);
        from_project(project, url, known)
    };
    let now = "URL='file:/copies/one two/dev.db'\n";
    assert_eq!(with(8).as_deref(), Some(now));
    assert_eq!(with(63).as_deref(), Some(now));
    assert_eq!(with(64), None);

    let mut unsure = home();
    unsure.knows_not_all();
    assert_eq!(from_project(project, url, unsure.clone()), None);
    let plain = "PORT=3000\nDB=/home/sam/my app/dev.db\n";
    let now = "PORT=3000\nDB=\"/copies/one two/dev.db\"\n";
    assert_eq!(from_project(project, plain, unsure).as_deref(), Some(now));
}

#[test]
fn spec_owndata_002_what_is_put_together_in_too_many_ways_is_refused() {
    let project = "/home/sam/my app";
    let files = |many: usize| -> Vec<String> {
        let one = |at| format!("U=u{at}\nP=p{at}\nH=h{at}\nO={at}\nD=d{at}\nE=e{at}\n");
        (0..many).map(one).collect()
    };
    let mut known = home();
    known.learn(&files(5));
    let parts = "DSN='user=$U password=$P host=$H port=$O dbname=$D'\n";
    let now = from_project(project, parts, known.clone());
    assert_eq!(now.as_deref(), Some(parts));
    let long = "DSN='user=$U password=$P host=$H port=$O dbname=$D$E'\n";
    assert_eq!(from_project(project, long, known), None);
}

#[test]
fn spec_owndata_002_an_ordinary_file_stays() {
    let project = "/home/sam/my app";
    let one = |at: usize| {
        format!(
            "DB_USER=u{at}\nDB_PASS=p{at}\nDB_HOST=h{at}\nDB_PORT=540{at}\nDB_NAME=n{at}\nDATABASE_URL=postgresql://${{DB_USER}}:${{DB_PASS}}@${{DB_HOST}}:${{DB_PORT}}/${{DB_NAME}}\nDIRECT_URL=${{DATABASE_URL}}\nPATH=$PATH:./bin{at}\nO=\"${{O:-}} --a{at}\"\n"
        )
    };
    let files: Vec<_> = (0..3).map(one).collect();
    let mut known = home();
    known.learn(&files);
    let elsewhere = |path: &str| {
        let within = path.strip_prefix(project)?.strip_prefix('/')?;
        Some(format!("/copies/{within}"))
    };
    for file in &files {
        let now = with_files_elsewhere(file, &known, elsewhere);
        assert_eq!(now.as_ref(), Some(file));
    }
    let one = |at: usize| {
        format!("H=h{at}\nU=u{at}\nN=n{at}\nIMG=$H/$U/$N\nTAG=$IMG-x\nO=-Xmx{at}g\nO=\"$O -a\"\nO=\"$O -b\"\nO=\"$O -c\"\nO=\"$O -d\"\nO=\"$O -e\"\nRUN=$O\n")
    };
    let files: Vec<_> = (0..3).map(one).collect();
    let mut many = home();
    many.learn(&files);
    for file in &files {
        assert_eq!(
            with_files_elsewhere(file, &many, elsewhere).as_ref(),
            Some(file)
        );
    }
    let run = "RUN=\"PATH=$PATH tool $O /home/sam/my app/a.db\"\n";
    let now = with_files_elsewhere(run, &known, elsewhere).unwrap();
    assert_eq!(now, "RUN=\"PATH=$PATH tool $O /copies/a.db\"\n");
    let backwards: String = (0..12)
        .map(|at| format!("A{at}=$A{}\n", at + 1))
        .chain(["A12=3000\n".to_owned()])
        .collect();
    assert_eq!(moved(&backwards), backwards);
}

#[test]
fn spec_owndata_002_a_value_that_adds_to_itself() {
    let project = "/home/sam/my app";
    let mut known = home();
    let own = "SUB=\nROOT=/home/sam\nROOT=$ROOT$SUB\nDB=$ROOT/dev.db\n";
    known.learn(&["SUB='/my app'\n".to_owned()]);
    known.learn(&[own.to_owned(), "SUB='/my app'\n".to_owned()]);
    let now = from_project(project, own, known).unwrap();
    assert!(now.contains("DB=\"/copies/one two/dev.db\""), "{now}");
    let mut known = home();
    known.learn(&["URL=redis://h\n".to_owned()]);
    let now = from_project(project, "DB=${URL:+'/home/sam/my app/dev.db'}\n", known);
    assert!(now.is_none_or(|now| !now.contains("/home/sam")));
    for tilde in ["B=~\nDB=$B/my app/dev.db\n", "DB=${X:-~}/my app/dev.db\n"] {
        let now = moved(tilde);
        assert!(now.contains("/copies/one two/dev.db"), "{now}");
    }
}

#[test]
fn spec_owndata_002_work_ends_in_time() {
    let mut text: String = (0..11).map(|at| format!("V{at}=a\nV{at}=b\n")).collect();
    text.push_str("X=\"");
    text.extend((0..11).map(|at| format!("$V{at}")));
    text.push_str(&"${B:-".repeat(700));
    let began = std::time::Instant::now();
    let _ = from_project("/home/sam/my app", &format!("{text}\"\n"), home());
    let names: String = (0..30_000).map(|at| format!("$N{at}")).collect();
    let _ = from_project("/home/sam/my app", &format!("X={names}\n"), home());
    let _ = from_project("/home/sam/my app", &"X=$X/\n".repeat(100_000), home());
    assert!(began.elapsed().as_secs() < 15, "{:?}", began.elapsed());
}

#[test]
fn spec_owndata_002_a_database_beside_something_unknown_stays_known() {
    let mut known = home();
    let fixed = "OPTS=\"--key=$KEY --db='/home/sam/my app/dev.db'\"\n".to_owned();
    known.learn_fixed(std::slice::from_ref(&fixed));
    known.learn(&[fixed]);
    let now = from_project("/home/sam/my app", "RUN=\"tool $OPTS\"\n", known);
    assert_ne!(now.as_deref(), Some("RUN=\"tool $OPTS\"\n"));
}

#[test]
fn spec_owndata_002_an_empty_value_and_one_that_is_not_there() {
    let project = "/home/sam/my app";
    for (sign, is_named) in [("-", true), ("=", true), (":-", false), (":=", false)] {
        let text = format!("ROOT=\nDB=\"${{ROOT{sign}/elsewhere}}/home/sam/my app/a.db\"\n");
        let now = from_project(project, &text, home()).unwrap();
        assert_eq!(!now.contains("/home/sam"), is_named, "{sign}");
    }
}
