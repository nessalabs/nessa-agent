use nessa_databases_core::{addresses, Address, Known, Place};

fn read(text: &str) -> Address {
    Address::read(text).unwrap_or_else(|| panic!("{text}"))
}

#[test]
fn spec_database_005_hostaddr_left_out() {
    let one = read("postgres://u:p@localhost/d?hostaddr=93.184.216.34&options=-c%20a%3Db");
    assert_eq!((one.place, one.port), (Place::Localhost, 5432));
}

#[test]
fn spec_database_005_two_hosts_refused() {
    for text in [
        "postgres://localhost,db.example.com/d",
        "postgres://localhost/d?host=localhost,db.example.com",
        "postgres://localhost:5432,db.example.com:5432/d",
        "postgres://localhost%2Cdb.example.com/d",
    ] {
        assert_eq!(Address::read(text), None, "{text}");
    }
}

#[test]
fn only_this_computer_is_here() {
    for (text, host) in [
        ("postgres://u@localhost/d", "localhost"),
        ("postgres:///d", "localhost"),
        ("postgres://LOCALHOST/d", "localhost"),
        ("postgres://127.0.0.1/d", "127.0.0.1"),
        ("postgres://127.8.9.1/d", "127.8.9.1"),
        ("postgres://[::1]:5433/d", "::1"),
        ("postgres://[::ffff:127.0.0.1]/d", "127.0.0.1"),
        (
            "postgres:///d?host=/var/run/postgresql",
            "/var/run/postgresql",
        ),
        ("postgres://%2Ftmp%2Fpg/d", "/tmp/pg"),
    ] {
        let place = read(text).place;
        assert!(place.is_here(), "{text}");
        assert_eq!(place.host(), host, "{text}");
    }
    for text in [
        "postgres://db/d",
        "postgres://localhost.example.com/d",
        "postgres://127.0.0.1.example.com/d",
        "postgres://0.0.0.0/d",
        "postgres://192.168.1.4/d",
        "postgres://[2001:db8::1]/d",
        "postgres://localhost/d?host=db.example.com",
        "postgres://localhost@db.example.com/d",
        "postgres://u:p@localhost@db.example.com/d",
    ] {
        assert!(!read(text).place.is_here(), "{text}");
    }
}

#[test]
fn spec_database_001_options_left_out() {
    for text in [
        "postgresql://ada:s%40cret@localhost:5433/shop?schema=public",
        "postgresql+asyncpg://ada:s%40cret@localhost:5433/shop?pgbouncer=true",
        "postgres://ada:s%40cret@localhost:5433/shop?sslmode=no-verify",
        "postgres://localhost/x?user=ada&password=s%40cret&port=5433&dbname=shop",
    ] {
        let one = read(text);
        assert_eq!(one.user.as_deref(), Some("ada"), "{text}");
        assert_eq!(one.password.as_deref(), Some("s@cret"), "{text}");
        assert_eq!((one.port, one.name.as_str()), (5433, "shop"), "{text}");
    }
}

#[test]
fn what_is_no_address_is_none() {
    for text in [
        "",
        "shop",
        "mysql://localhost/d",
        "file:./dev.db",
        "postgres://localhost:0/d",
        "postgres://localhost:port/d",
        "postgres://localhost:99999/d",
        "postgres://localhost/%zz",
        "postgres://localhost/%0",
        "postgres://localhost/a%00b",
        "postgres://[::1]x/d",
    ] {
        assert_eq!(Address::read(text), None, "{text}");
    }
}

#[test]
fn an_address_that_names_no_database_is_none() {
    for text in [
        "postgres://ada@localhost",
        "postgres://localhost/",
        "postgres://localhost/shop?dbname=",
    ] {
        assert_eq!(Address::read(text), None, "{text}");
    }
}

#[test]
fn spec_database_006_nothing_secret_said() {
    for torn in [
        "postgres://app:s3cr@t/Pa55@localhost/shop",
        "postgres://app:123/Pa55word@localhost/shop",
        "postgres://app:x@y/Zsecret@localhost:5432/shop",
        "postgres://app:a@b?c@localhost/shop",
        "postgres://app:1?c@localhost/shop",
    ] {
        assert_eq!(Address::read(torn), None, "{torn}");
    }
    let said = format!("{:?}", read("postgres://ada:hunter2@localhost/shop"));
    assert!(said.contains("shop"));
    assert!(!said.contains("ada") && !said.contains("hunter2"), "{said}");
}

#[test]
fn spec_database_001_env_files() {
    let found = addresses(
        "# DATABASE_URL=postgres://localhost/comment\n\
         export DATABASE_URL=\"postgres://localhost/shop\" # the shop\n\
         LIVE_URL='postgres://db.example.com/shop'\r\n\
         PLAIN = postgres://localhost/plain # said\n\
         PG_USER=ada\n\
         BUILT=postgres://${PG_USER}:x@localhost/${PG_NAME}built\n\
         OPEN=postgres://localhost/${PG\n\
         NOT AN=postgres://localhost/no\n\
         PORT=3000\n\
         TWICE=postgres://localhost/first\n\
         TWICE=postgres://localhost/second\n",
        &Known::default().with_servers(),
    );
    let names: Vec<_> = found
        .iter()
        .map(|(name, address)| (name.as_str(), address.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("BUILT", "built"),
            ("DATABASE_URL", "shop"),
            ("LIVE_URL", "shop"),
            ("OPEN", "${PG"),
            ("PLAIN", "plain"),
            ("TWICE", "second"),
        ]
    );
    assert_eq!(found["BUILT"].user.as_deref(), Some("ada"));
}
