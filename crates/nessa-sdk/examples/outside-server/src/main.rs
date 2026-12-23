mod http;
mod sessions;

use nessa_sdk::{session_storage::RecordStorage, sessions::SessionStorage};
use sessions::Sessions;
use std::{env, error::Error, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    signal::unix::{signal, SignalKind},
    sync::oneshot,
    time::timeout,
};

const LAST_ANSWERS: Duration = Duration::from_secs(5);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let (Some(program), Some(folder), Some(port)) =
        (arguments.next(), arguments.next(), arguments.next())
    else {
        return Err(
            "usage: outside-server <claude-agent-acp> <folder for the records> <port>".into(),
        );
    };
    let key = env::var("OUTSIDE_SERVER_KEY").unwrap_or_default();
    if key.len() < 16 {
        return Err("set OUTSIDE_SERVER_KEY to a secret of 16 characters or more".into());
    }
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let listener = TcpListener::bind(("127.0.0.1", port.parse()?)).await?;
    let address = listener.local_addr()?;

    let records = Arc::new(RecordStorage::new(folder)?);
    records.initialize().await?;
    let sessions = Arc::new(Sessions::new(program, env::current_dir()?, records.clone()));

    let (stop, stopped) = oneshot::channel::<()>();
    let server = axum::serve(listener, http::routes(sessions.clone(), key))
        .with_graceful_shutdown(async { drop(stopped.await) });
    let mut server = tokio::spawn(async move { server.await });
    println!("listening on http://{address}");

    let failed = tokio::select! {
        _ = terminate.recv() => None,
        _ = interrupt.recv() => None,
        ended = &mut server => Some(ended),
    };
    let left = sessions.stop().await;
    drop(stop);
    if failed.is_none() {
        let _ = timeout(LAST_ANSWERS, &mut server).await;
    }
    let shut = records.shutdown().await;
    if !left.is_empty() {
        return Err(format!("agent programs that may still run: {}", left.join(", ")).into());
    }
    if let Some(ended) = failed {
        ended??;
    }
    shut?;
    println!("stopped");
    Ok(())
}
