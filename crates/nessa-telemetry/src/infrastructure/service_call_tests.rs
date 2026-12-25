use super::*;
use crate::{Event, Failure, RunId, Runs, Shape, Sink, StartedBy, Telemetry};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const RUN: &str = "0123456789AB";

#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<Failure>>>);

impl Sink for Kept {
    fn emit(&self, event: &Event) {
        if let Shape::Failed { failure, .. } = event.shape() {
            self.0.lock().unwrap().push(failure.clone());
        }
    }
}

async fn answering(answer: &'static str) -> (String, tokio::task::JoinHandle<String>) {
    answering_then(answer, false).await
}

async fn answering_then(
    answer: &'static str,
    stays: bool,
) -> (String, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let heard = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut asked = vec![0; 4096];
        let read = stream.read(&mut asked).await.unwrap();
        if answer.is_empty() {
            std::future::pending::<()>().await;
        }
        stream.write_all(answer.as_bytes()).await.unwrap();
        if stays {
            std::future::pending::<()>().await;
        }
        String::from_utf8_lossy(&asked[..read]).to_lowercase()
    });
    (base, heard)
}

async fn ask(base: &str) -> (Vec<Failure>, bool) {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let kept = Kept::default();
    let telemetry = Telemetry::new(vec![Box::new(kept.clone())], 8).unwrap();
    let run = Runs::new(telemetry.clone()).begin(RunId::read(RUN), StartedBy::Work("sync"));
    let request = reqwest::Client::new()
        .get(format!("{base}/_api/v1/pages/p_9?after=secret"))
        .timeout(Duration::from_millis(500));
    let whole = run
        .carry(async {
            let mut answer = send_to("nessa-pages", request).await?;
            while answer.chunk().await?.is_some() {}
            Result::Ok(())
        })
        .await
        .is_ok();
    assert!(telemetry.flush(Duration::from_secs(10)));
    let failures = kept.0.lock().unwrap().clone();
    (failures, whole)
}

fn failed(problem: &'static str) -> Failure {
    Failure::of_call("nessa-pages", "GET", &["pages", "p_9"], problem)
}

#[tokio::test]
async fn spec_devrun_003_a_call_carries_the_run_and_a_refusal_is_no_failure() {
    let (base, heard) = answering("HTTP/1.1 404 No\r\ncontent-length: 2\r\n\r\nno").await;
    assert_eq!(ask(&base).await, (vec![], true));
    let asked = heard.await.unwrap();
    assert!(
        asked.contains(&format!("{RUN_HEADER}: {}", RUN.to_lowercase())),
        "{asked}"
    );
}

#[tokio::test]
async fn spec_devrun_003_each_way_a_service_can_fail_is_told_apart() {
    let (base, _heard) = answering("HTTP/1.1 503 No\r\ncontent-length: 0\r\n\r\n").await;
    let answered = failed("service_failed").status(503);
    assert_eq!(ask(&base).await, (vec![answered], true));

    let (base, _heard) = answering("HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\nhalf").await;
    assert_eq!(ask(&base).await, (vec![failed("cut_off")], false));

    let (base, _heard) = answering("").await;
    assert_eq!(ask(&base).await, (vec![failed("too_slow")], false));

    let unused = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", unused.local_addr().unwrap());
    drop(unused);
    assert_eq!(ask(&base).await, (vec![failed("not_reached")], false));
    assert_eq!(failed("not_reached").step(), "GET /pages/*");
}

async fn given_up_after(wait: Duration, answer: &'static str) -> Vec<Failure> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (base, heard) = answering_then(answer, true).await;
    let kept = Kept::default();
    let telemetry = Telemetry::new(vec![Box::new(kept.clone())], 8).unwrap();
    let run = Runs::new(telemetry.clone()).begin(None, StartedBy::Work("sync"));
    let request = reqwest::Client::new().get(format!("{base}/_api/v1/pages/p_9"));
    let asking = run.carry(async {
        let mut answer = send_to("nessa-pages", request).await?;
        while answer.chunk().await?.is_some() {}
        Result::Ok(())
    });
    assert!(nessa_timer::clock::timeout(wait, asking).await.is_err());
    heard.abort();
    assert!(telemetry.flush(Duration::from_secs(10)));
    let failures = kept.0.lock().unwrap().clone();
    failures
}

#[tokio::test]
async fn spec_devrun_003_a_call_its_caller_gave_up_on_is_a_failure_once_it_took_long() {
    let half = "HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\nhalf";
    let broken = "HTTP/1.1 503 No\r\ncontent-length: 9\r\n\r\nhalf";
    let (long, short) = (Duration::from_millis(2300), Duration::from_millis(300));
    let (silent, cut, told, wanted_no_more) = tokio::join!(
        given_up_after(long, ""),
        given_up_after(long, half),
        given_up_after(long, broken),
        given_up_after(short, ""),
    );
    assert_eq!(silent, [failed("given_up")]);
    assert_eq!(cut, [failed("given_up")]);
    assert_eq!(told, [failed("service_failed").status(503)]);
    assert_eq!(wanted_no_more, []);
}

#[tokio::test]
async fn an_upgraded_connection_is_no_failure_and_a_refused_one_is() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    for (answer, upgrades) in [
        (
            "HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\n\r\n",
            true,
        ),
        ("HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n", false),
    ] {
        let kept = Kept::default();
        let telemetry = Telemetry::new(vec![Box::new(kept.clone())], 8).unwrap();
        let run = Runs::new(telemetry.clone()).begin(RunId::read(RUN), StartedBy::Work("sync"));
        let (base, _) = answering_then(answer, true).await;
        let request = reqwest::Client::new()
            .get(base)
            .header("connection", "upgrade")
            .header("upgrade", "websocket");
        let upgraded = run
            .carry(async { send_to("pages", request).await.unwrap().upgrade().await })
            .await;
        assert_eq!(upgraded.is_ok(), upgrades);
        assert!(telemetry.flush(Duration::from_secs(10)));
        assert_eq!(kept.0.lock().unwrap().len(), usize::from(!upgrades));
    }
}
