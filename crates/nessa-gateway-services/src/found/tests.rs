use super::*;

use async_trait::async_trait;
use nessa_gateway_readers::{NoAnswer, Stop};
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

type Tells = oneshot::Sender<Result<Answer, NoAnswer>>;

struct WhenTold(mpsc::UnboundedSender<Tells>);

#[async_trait]
impl Reader<Question, Answer> for WhenTold {
    async fn read(&self, _: &Question, _: Stop) -> Result<Answer, NoAnswer> {
        let (tells, told) = oneshot::channel();
        self.0.send(tells).expect("the test waits for it");
        told.await.unwrap_or(Err(NoAnswer::Stopped))
    }
}

struct Looks {
    servers: Arc<FoundServers>,
    begun: mpsc::UnboundedReceiver<Tells>,
}

type Answered = tokio::task::JoinHandle<Option<Vec<u64>>>;

impl Looks {
    fn new() -> Self {
        let (looker, begun) = mpsc::unbounded_channel();
        let servers = FoundServers::new(Arc::new(WhenTold(looker)), 1);
        Self { servers, begun }
    }

    fn ask(&self, folder: &str) -> Answered {
        let (servers, folder) = (self.servers.clone(), PathBuf::from(folder));
        tokio::spawn(async move {
            let place = servers.place().await?;
            let found = servers.in_folder(place, &folder, HashSet::new).await?;
            Some(found.items.iter().map(|one| one.port).collect())
        })
    }

    async fn begin(&mut self, folder: &str) -> (Tells, Answered) {
        let asked = self.ask(folder);
        (self.begun.recv().await.expect("it begins"), asked)
    }

    fn kept(&self) -> usize {
        self.servers.folders().len()
    }
}

fn saw(ports: &[u16]) -> Result<Answer, NoAnswer> {
    let one = |port: &u16| Listening {
        process: 7,
        session: 7,
        program: "node".into(),
        folder: String::new(),
        address: Ipv4Addr::LOCALHOST.into(),
        port: *port,
    };
    Ok(Answer::Found {
        listeners: ports.iter().map(one).collect(),
        more: false,
    })
}

async fn answer(asked: Answered) -> Option<Vec<u64>> {
    asked.await.expect("whole")
}

#[tokio::test]
async fn spec_foundserver_008_older_ends_last() {
    let mut looks = Looks::new();
    let (older, first) = looks.begin("/shop").await;
    let (newer, second) = looks.begin("/shop").await;
    let (other, elsewhere) = looks.begin("/other").await;
    newer.send(saw(&[3000, 4000])).unwrap();
    assert_eq!(answer(second).await, Some(vec![3000, 4000]));
    older.send(saw(&[5000])).unwrap();
    assert_eq!(answer(first).await, Some(vec![3000, 4000]));
    other.send(saw(&[6000])).unwrap();
    assert_eq!(answer(elsewhere).await, Some(vec![6000]));
    let (later, third) = looks.begin("/shop").await;
    later.send(saw(&[5000])).unwrap();
    assert_eq!(answer(third).await, Some(vec![5000]));
}

#[tokio::test]
async fn spec_foundserver_008_newer_fails() {
    let mut looks = Looks::new();
    let (older, first) = looks.begin("/shop").await;
    let (newer, second) = looks.begin("/shop").await;
    newer.send(Err(NoAnswer::Broken)).unwrap();
    assert_eq!(answer(second).await, None);
    older.send(saw(&[5000])).unwrap();
    assert_eq!(answer(first).await, Some(vec![5000]));
}

#[tokio::test]
async fn spec_foundserver_008_nothing_kept() {
    let mut looks = Looks::new();
    let (older, first) = looks.begin("/shop").await;
    let (_newer, second) = looks.begin("/shop").await;
    older.send(saw(&[5000])).unwrap();
    answer(first).await;
    assert_eq!(looks.kept(), 1);
    second.abort();
    assert!(second.await.unwrap_err().is_cancelled());
    assert_eq!(looks.kept(), 0);
    for ended in [Err(NoAnswer::Late), Ok(Answer::CouldNotLook), saw(&[0])] {
        let (tells, asked) = looks.begin("/shop").await;
        tells.send(ended).unwrap();
        assert_eq!(answer(asked).await, None);
        assert_eq!(looks.kept(), 0);
    }
}

#[tokio::test]
async fn spec_foundserver_004_a_sixth_waits() {
    let mut looks = Looks::new();
    let mut under_way = Vec::new();
    for _ in 0..MOST_READERS {
        under_way.push(looks.begin("/shop").await);
    }
    let sixth = looks.ask("/shop");
    let early = tokio::time::timeout(Duration::from_millis(50), looks.begun.recv()).await;
    assert!(early.is_err(), "it waits for a place");
    let (tells, asked) = under_way.remove(0);
    tells.send(saw(&[3000])).unwrap();
    assert_eq!(answer(asked).await, Some(vec![3000]));
    looks
        .begun
        .recv()
        .await
        .unwrap()
        .send(saw(&[3001]))
        .unwrap();
    assert_eq!(answer(sixth).await, Some(vec![3001]));
}

#[tokio::test]
async fn spec_foundserver_002_kept_while_it_looked() {
    for (before, after) in [(None, Some(7)), (Some(7), None), (None, None)] {
        let mut looks = Looks::new();
        let sessions = Arc::new(Mutex::new(HashSet::from_iter(before)));
        let (servers, kept) = (looks.servers.clone(), sessions.clone());
        let asked = tokio::spawn(async move {
            let place = servers.place().await?;
            let kept = || kept.lock().unwrap().clone();
            servers.in_folder(place, Path::new("/shop"), kept).await
        });
        let tells = looks.begun.recv().await.unwrap();
        *sessions.lock().unwrap() = HashSet::from_iter(after);
        tells.send(saw(&[3000])).unwrap();
        let found = asked.await.unwrap().unwrap();
        let is_kept = before.or(after).is_some();
        assert_eq!(found.items.is_empty(), is_kept, "{before:?} {after:?}");
    }
}
