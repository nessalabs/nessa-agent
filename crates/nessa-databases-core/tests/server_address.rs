use nessa_databases_core::{server_databases, with_own_server_databases, Known, ServerDatabase};

const ENDING: &str = "_nessa_0123456789";

fn own(text: &str) -> Option<(String, Vec<ServerDatabase>)> {
    let mut known = Known::home(Some("/home/me"));
    known.learn(&[text.to_owned()]);
    with_own_server_databases(text, &known, ENDING)
}

fn now(text: &str) -> String {
    own(text).unwrap().0
}

#[test]
fn spec_serverdata_002_a_plain_address() {
    for (written, own) in [
        (
            "A=postgres://me:pw@localhost:5432/shop\n",
            "A=postgres://me:pw@localhost:5432/shop_nessa_0123456789\n",
        ),
        (
            "A=\"postgresql://127.0.0.1/shop?sslmode=disable\" # it\nB=1\n",
            "A=\"postgresql://127.0.0.1/shop_nessa_0123456789?sslmode=disable\" # it\nB=1\n",
        ),
        (
            "export A='postgresql+psycopg2://[::1]:5433/shop'\n",
            "export A='postgresql+psycopg2://[::1]:5433/shop_nessa_0123456789'\n",
        ),
        (
            "A=jdbc:postgresql://localhost/shop\n",
            "A=jdbc:postgresql://localhost/shop_nessa_0123456789\n",
        ),
        (
            "A=postgres:///shop\n",
            "A=postgres:///shop_nessa_0123456789\n",
        ),
        (
            "A=postgres://me:p%40w@localhost/my%20shop\n",
            "A=postgres://me:p%40w@localhost/my%20shop_nessa_0123456789\n",
        ),
    ] {
        assert_eq!(now(written), own);
    }
    let (_, all) = own("A=postgres://me:pw@localhost/my%20shop\n").unwrap();
    let database = ServerDatabase {
        variable: "A".into(),
        host: "localhost".into(),
        port: "5432".into(),
        name: "my shop".into(),
        is_here: true,
        address: Some("postgres://me:pw@localhost/my%20shop".into()),
    };
    assert!(!format!("{database:?}").contains("pw"));
    assert_eq!(all, [database]);
}

#[test]
fn spec_serverdata_002_a_name_from_a_variable() {
    let parts = "U=me\nP=pw\nH=localhost\nN=shop\n";
    let written = format!("{parts}A=postgres://${{U}}:${{P}}@${{H}}/${{N}}?a=b\nB=$A\nC=${{A}}\n");
    let now = now(&written);
    let own = "A=postgres://${U}:${P}@${H}/${N}_nessa_0123456789?a=b\nB=$A\nC=${A}\n";
    assert_eq!(now, format!("{parts}{own}"));
    let (_, all) = self::own(&written).unwrap();
    let seen: Vec<_> = all.iter().map(|one| (&*one.variable, &*one.name)).collect();
    assert_eq!(seen, [("A", "shop")]);

    let on = "S=postgres://localhost:5432\nA=${S}/shop\n";
    assert_eq!(
        self::now(on),
        format!("S=postgres://localhost:5432\nA=${{S}}/shop{ENDING}\n")
    );
}

#[test]
fn spec_serverdata_002_a_name_in_the_options() {
    let written = "A=postgresql://me@/other?host=/var/run/postgresql&dbname=shop&port=5433\n";
    let (now, all) = own(written).unwrap();
    assert_eq!(
        now,
        written.replace("dbname=shop", &format!("dbname=shop{ENDING}"))
    );
    let seen = (&*all[0].host, &*all[0].port, &*all[0].name, all[0].is_here);
    assert_eq!(seen, ("/var/run/postgresql", "5433", "shop", true));
}

#[test]
fn spec_serverdata_002_a_host_from_a_variable() {
    let written = "A=postgres://${DB_HOST:-localhost}/shop\n";
    assert_eq!(
        now(written),
        written.replace("shop", &format!("shop{ENDING}"))
    );
    let elsewhere = "DB_HOST=db.example.com\nA=postgres://${DB_HOST}/shop\n";
    assert_eq!(now(elsewhere), elsewhere);
    let either = "H=db.example.com\nA=postgres://${H}/shop\n";
    let mut known = Known::default();
    known.learn(&[either.into(), "H=127.0.0.1\n".into()]);
    let (now, _) = with_own_server_databases(either, &known, ENDING).unwrap();
    assert_eq!(now, either.replace("/shop", &format!("/shop{ENDING}")));
    let whole = "S=postgres://db.example.com\nA=${S}/shop\n";
    let mut known = Known::default();
    known.learn(&[whole.into(), "S=postgres://127.0.0.1\n".into()]);
    let (now, _) = with_own_server_databases(whole, &known, ENDING).unwrap();
    assert_eq!(now, whole.replace("/shop", &format!("/shop{ENDING}")));
}

#[test]
fn spec_serverdata_002_a_name_that_would_be_too_long() {
    let of = |length: usize| format!("A=postgres://localhost/{}\n", "n".repeat(length));
    assert!(own(&of(46)).is_some());
    assert!(own(&of(47)).is_none());
}

#[test]
fn spec_serverdata_002_elsewhere_stays() {
    for written in [
        "A=postgres://me:pw@db.example.com/shop\n",
        "A=postgres://localhost@db.example.com/shop\n",
        "A=postgres://${SOMEWHERE}/shop\n",
    ] {
        let (now, all) = own(written).unwrap();
        assert_eq!(now, written);
        assert!(!all[0].is_here);
    }
}

#[test]
fn spec_serverdata_002_the_rest_of_the_file_stays() {
    let written = "# postgres://localhost/shop\n\nA=mysql://localhost/shop\nB=file:/tmp/a.db\r\nC=\"two\nlines\"\nnot an entry\nD=postgres://localhost\nE=$\nF=a:b";
    let (now, all) = own(written).unwrap();
    assert_eq!((now.as_str(), all.len()), (written, 0));
}

#[test]
fn spec_serverdata_002_a_password_that_breaks_the_address() {
    for password in ["pa/ss", "pa?ss", "pa/s@s", "p?a/s"] {
        for host in ["localhost", "db.example.com"] {
            let written = format!("A=postgres://me:{password}@{host}/shop\n");
            assert_eq!(own(&written), None, "{written}");
        }
    }
    let fits = "A=postgres://me:p@s@localhost/shop\n";
    let (now, all) = own(fits).unwrap();
    assert_eq!(now, fits.replace("/shop", &format!("/shop{ENDING}")));
    assert_eq!((&*all[0].host, &*all[0].name), ("localhost", "shop"));
}

#[test]
fn spec_serverdata_002_what_is_copied_is_what_is_named() {
    let beside = "DB_PORT=5433\nDB=shop\n";
    for (value, address) in [
        (
            "postgres://localhost:${DB_PORT}/shop",
            "postgres://localhost:5433/shop",
        ),
        (
            "postgres://localhost:5433/$DB",
            "postgres://localhost:5433/shop",
        ),
        (
            "jdbc:postgresql://localhost:5433/${NONE:-shop}",
            "postgresql://localhost:5433/shop",
        ),
    ] {
        let text = format!("A={value}\n");
        let mut known = Known::default();
        known.learn(&[beside.into(), text.clone()]);
        let (now, all) = with_own_server_databases(&text, &known, ENDING).unwrap();
        assert_eq!(now, text.replace('\n', &format!("{ENDING}\n")));
        assert_eq!(all[0].address.as_deref(), Some(address));
        assert_eq!((&*all[0].port, &*all[0].name), ("5433", "shop"));
        assert_eq!(server_databases(&text, &known), Some(all));
    }
    let (_, all) = own("A=postgres://localhost:${NOWHERE}/shop\n").unwrap();
    assert_eq!((all[0].is_here, &all[0].address), (true, &None));
}
