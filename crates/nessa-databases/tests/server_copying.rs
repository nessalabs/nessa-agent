use nessa_databases::answer;
use nessa_databases_talk::{Answer, Question, Refusal, Secret};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, NoTls};

const WORKTREE: &str = "0123456789";
const MOST: u64 = 10_000;

struct Shop {
    runtime: Runtime,
    address: String,
    server: String,
    name: String,
}

impl Shop {
    fn new(test: &str) -> Option<Self> {
        let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
            eprintln!("NESSA_POSTGRES_URL is not set; copying a server's database did not run");
            return None;
        };
        let (server, _) = url.rsplit_once('/').unwrap();
        let shop = Self {
            runtime: tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .unwrap(),
            address: format!("{server}/shop_{test}_{}", std::process::id()),
            server: server.into(),
            name: format!("shop_{test}_{}", std::process::id()),
        };
        shop.run("postgres", &format!("CREATE DATABASE {}", shop.name));
        shop.run(
            &shop.name,
            "CREATE TABLE orders (id serial PRIMARY KEY, status text);
             INSERT INTO orders (status) VALUES ('new'), ('it''s'), (NULL);",
        );
        Some(shop)
    }

    fn connected(&self, name: &str) -> Client {
        let url = format!("{}/{name}", self.server);
        self.runtime.block_on(async {
            let (client, connection) = tokio_postgres::connect(&url, NoTls).await.unwrap();
            tokio::spawn(connection);
            client
        })
    }

    fn run(&self, name: &str, sql: &str) {
        let client = self.connected(name);
        let ran = self.runtime.block_on(client.batch_execute(sql));
        ran.unwrap_or_else(|error| panic!("{sql}: {error:?}"));
    }

    fn statuses(&self, name: &str) -> Vec<Option<String>> {
        let client = self.connected(name);
        let rows = client.query("SELECT status FROM orders ORDER BY id", &[]);
        let rows = self.runtime.block_on(rows).unwrap();
        rows.iter().map(|row| row.get(0)).collect()
    }

    fn all(&self) -> Vec<String> {
        let client = self.connected("postgres");
        let like = format!("{}%", self.name);
        let named = "SELECT datname::text FROM pg_database WHERE datname LIKE $1 ORDER BY 1";
        let like: [&(dyn ToSql + Sync); 1] = [&like];
        let rows = client.query(named, &like);
        let rows = self.runtime.block_on(rows).unwrap();
        rows.iter().map(|row| row.get(0)).collect()
    }

    fn own(&self) -> String {
        format!("{}_nessa_{WORKTREE}", self.name)
    }

    fn copy(&self, may_replace: bool) -> Answer {
        answer(&self.asks(may_replace, MOST))
    }

    fn asks(&self, may_replace: bool, most_ms: u64) -> Question {
        copies(&self.address, &self.own(), may_replace, most_ms)
    }

    fn drop(&self, name: &str) -> Answer {
        answer(&Question::DropServer {
            address: Secret(self.address.clone()),
            name: name.into(),
            most_ms: MOST,
        })
    }
}

fn copies(address: &str, name: &str, may_replace: bool, most_ms: u64) -> Question {
    Question::CopyServer {
        address: Secret(address.into()),
        name: name.into(),
        may_replace,
        most_ms,
    }
}

impl Drop for Shop {
    fn drop(&mut self) {
        for name in self.all() {
            self.run(
                "postgres",
                &format!("DROP DATABASE \"{name}\" WITH (FORCE)"),
            );
        }
    }
}

fn refused(refusal: Refusal) -> Answer {
    Answer::Refused { refusal }
}

fn new() -> Vec<Option<String>> {
    vec![Some("new".into()), Some("it's".into()), None]
}

#[test]
fn spec_serverdata_001_nobody_is_connected() {
    let Some(shop) = Shop::new("alone") else {
        return;
    };
    assert_eq!(shop.copy(false), Answer::Copied);
    assert_eq!(shop.all(), [shop.name.clone(), shop.own()]);
    shop.run(&shop.own(), "UPDATE orders SET status = 'paid'");
    assert_eq!(shop.statuses(&shop.name), new());
}

#[test]
fn spec_serverdata_001_others_are_connected_and_write() {
    let Some(shop) = Shop::new("busy") else {
        return;
    };
    let other = shop.connected(&shop.name);
    let begins = "BEGIN; INSERT INTO orders (status) VALUES ('not done yet')";
    shop.runtime.block_on(other.batch_execute(begins)).unwrap();
    assert_eq!(shop.copy(false), Answer::Copied);
    assert_eq!(shop.statuses(&shop.own()), new());
    let goes_on = "COMMIT; INSERT INTO orders (status) VALUES ('later')";
    shop.runtime.block_on(other.batch_execute(goes_on)).unwrap();
    assert_eq!(shop.statuses(&shop.name).len(), 5);
    shop.run(&shop.own(), "INSERT INTO orders (status) VALUES ('mine')");
    assert_eq!(shop.statuses(&shop.own()).len(), 4);
}

#[test]
fn spec_serverdata_001_a_half_copy_has_another_name() {
    let Some(shop) = Shop::new("half") else {
        return;
    };
    let aside = format!("{}_nessa-{WORKTREE}", shop.name);
    shop.run("postgres", &format!("CREATE DATABASE \"{aside}\""));
    let blocks = shop.connected(&shop.name);
    let locks = "BEGIN; LOCK TABLE orders IN ACCESS EXCLUSIVE MODE";
    shop.runtime.block_on(blocks.batch_execute(locks)).unwrap();
    let asks = shop.asks(false, MOST);
    let copies = std::thread::spawn(move || answer(&asks));
    let is_begun = || {
        let there = shop.runtime.block_on(blocks.query_opt(
            "SELECT 1 FROM pg_locks WHERE NOT granted AND relation = 'orders'::regclass",
            &[],
        ));
        there.unwrap().is_some()
    };
    while !is_begun() {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(shop.all(), [shop.name.clone(), aside]);
    let lets_go = blocks.batch_execute("ROLLBACK");
    shop.runtime.block_on(lets_go).unwrap();
    assert_eq!(copies.join().unwrap(), Answer::Copied);
    assert_eq!(shop.all(), [shop.name.clone(), shop.own()]);
}

#[test]
fn spec_serverdata_003_too_slow() {
    let Some(shop) = Shop::new("slow") else {
        return;
    };
    let blocks = shop.connected(&shop.name);
    let locks = "BEGIN; LOCK TABLE orders IN ACCESS EXCLUSIVE MODE";
    shop.runtime.block_on(blocks.batch_execute(locks)).unwrap();
    let answered = answer(&shop.asks(false, 1_000));
    assert_eq!(answered, refused(Refusal::TooSlow));
    assert_eq!(shop.all(), std::slice::from_ref(&shop.name));
}

#[test]
fn spec_serverdata_003_may_not_make_databases() {
    let Some(shop) = Shop::new("rights") else {
        return;
    };
    let user = format!("clerk_{}", std::process::id());
    let makes = format!("CREATE ROLE {user} LOGIN PASSWORD 'pw'; GRANT SELECT ON orders TO {user}");
    shop.run(&shop.name, &makes);
    let at = shop.server.rsplit_once('@').unwrap().1;
    let theirs = format!("postgres://{user}:pw@{at}/{}", shop.name);
    let copied = answer(&copies(&theirs, &shop.own(), false, MOST));
    shop.run(
        &shop.name,
        &format!("DROP OWNED BY {user}; DROP ROLE {user}"),
    );
    assert_eq!(copied, refused(Refusal::NotAllowed));
    assert_eq!(shop.all(), std::slice::from_ref(&shop.name));
}

#[test]
fn spec_serverdata_003_the_server_is_off() {
    let name = format!("shop_nessa_{WORKTREE}");
    let answered = answer(&copies(
        "postgres://a:b@127.0.0.1:9/shop",
        &name,
        false,
        MOST,
    ));
    assert_eq!(answered, refused(Refusal::Unreachable));
}

#[test]
fn spec_serverdata_004_while_something_is_connected() {
    let Some(shop) = Shop::new("dropped") else {
        return;
    };
    shop.copy(false);
    let _server = shop.connected(&shop.own());
    let dropped = |was_there| Answer::Dropped { was_there };
    assert_eq!(shop.drop(&shop.own()), dropped(true));
    assert_eq!(shop.drop(&shop.own()), dropped(false));
    assert_eq!(shop.all(), std::slice::from_ref(&shop.name));
}

#[test]
fn spec_serverdata_004_a_name_taken_meanwhile() {
    let Some(shop) = Shop::new("taken") else {
        return;
    };
    let holds = shop.connected(&shop.name);
    let locks = "BEGIN; LOCK TABLE orders";
    shop.runtime.block_on(holds.batch_execute(locks)).unwrap();
    let answered = std::thread::scope(|scope| {
        let copies = scope.spawn(|| shop.copy(false));
        let begins = std::time::Instant::now();
        while shop.all().len() < 2 {
            assert!(
                begins.elapsed() < Duration::from_millis(MOST),
                "no copy began"
            );
        }
        shop.run("postgres", &format!("CREATE DATABASE {}", shop.own()));
        shop.run(&shop.own(), "CREATE TABLE theirs (id int)");
        shop.runtime
            .block_on(holds.batch_execute("COMMIT"))
            .unwrap();
        copies.join().unwrap()
    });
    assert_eq!(answered, refused(Refusal::InUse));
    shop.run(&shop.own(), "SELECT id FROM theirs");
    assert_eq!(shop.all(), [shop.name.clone(), shop.own()]);
}

#[test]
fn spec_serverdata_004_never_the_projects() {
    let Some(shop) = Shop::new("theirs") else {
        return;
    };
    let theirs = shop.name.clone();
    for name in [
        &theirs,
        "postgres",
        &format!("{theirs}_nessa_"),
        "shop_nessa_01234567zz",
    ] {
        assert_eq!(shop.drop(name), refused(Refusal::NotUnderstood));
    }
    shop.copy(false);
    let other = format!("other_nessa_{WORKTREE}");
    let asks = copies(&shop.address, &other, true, MOST);
    assert_eq!(answer(&asks), refused(Refusal::NotUnderstood));
    let elsewhere = shop.address.replace("127.0.0.1", "db.example.com");
    let elsewhere = elsewhere.replace("localhost", "db.example.com");
    let asks = copies(&elsewhere, &shop.own(), true, MOST);
    assert_eq!(answer(&asks), refused(Refusal::Elsewhere));
    shop.run(&shop.own(), "UPDATE orders SET status = 'paid'");
    assert_eq!(shop.copy(false), refused(Refusal::InUse));
    assert_eq!(shop.statuses(&shop.own())[0].as_deref(), Some("paid"));
    assert_eq!(shop.copy(true), Answer::Copied);
    assert_eq!(shop.statuses(&shop.own()), new());
    assert_eq!(shop.statuses(&theirs), new());
}
