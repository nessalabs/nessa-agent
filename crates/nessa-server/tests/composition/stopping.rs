use super::{serve_with_cleanup, CLEANUP_ENDS, CONNECTIONS_END};
use axum::{routing::get, Router};
use std::{future::pending, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
};

const LAUNCHD_ENDS_IT: Duration = Duration::from_secs(30);

async fn stops_in_time(router: Router, request: &str, cleanup_hangs: bool) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let served = tokio::spawn(serve_with_cleanup(
        listener,
        None,
        router,
        async move { stopped.await.unwrap() },
        async move {
            if cleanup_hangs {
                pending::<()>().await;
            }
        },
    ));
    let mut client = TcpStream::connect(address).await.unwrap();
    client.write_all(request.as_bytes()).await.unwrap();
    let mut first = [0_u8; 1];
    if !request.is_empty() {
        client.read_exact(&mut first).await.unwrap();
    }
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    stop.send(()).unwrap();
    let (served, cleanup) = served.await.unwrap();
    served.unwrap();
    cleanup.unwrap();
    assert!(
        started.elapsed() < LAUNCHD_ENDS_IT,
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn spec_gwstop_001_a_cleanup_that_hangs_is_cut_off() {
    stops_in_time(Router::new(), "", true).await;
}

#[tokio::test]
async fn spec_gwstop_001_an_open_answer_does_not_hold_the_stop() {
    let open = || async {
        let words = async_stream();
        axum::body::Body::from_stream(words)
    };
    let router = Router::new().route("/open", get(open));
    stops_in_time(router, "GET /open HTTP/1.1\r\nhost: here\r\n\r\n", false).await;
}

fn async_stream() -> impl futures_util::Stream<Item = Result<&'static str, std::io::Error>> {
    use futures_util::StreamExt;
    futures_util::stream::once(async { Ok("first") }).chain(futures_util::stream::pending())
}

#[test]
fn spec_gwstop_001_the_parts_fit_before_the_system_ends_it() {
    let blocked_work = crate::bootstrap::BLOCKED_WORK_WAIT;
    let telemetry = crate::composition::telemetry::FLUSH_WAIT;
    let whole = CLEANUP_ENDS + CONNECTIONS_END + blocked_work + telemetry;
    assert!(whole < LAUNCHD_ENDS_IT, "{whole:?}");
}
