use nessa_sdk::session_storage::RecordStorage;
use nessa_sdk::sessions::{SessionStorage, StorageError};
use nessa_sdk::{
    Agent, AgentBuilder, ApprovalMode, Claude, Close, Phase, Review, StartError, StartFault,
    TurnEvent,
};
use std::{
    env,
    error::Error,
    io::{self, Write},
    sync::Arc,
    time::Duration,
};

async fn ask(agent: &Agent, question: &str) -> Result<(), Box<dyn Error>> {
    println!("> {question}");
    let mut turn = agent.send(question).await?;
    while let Some(event) = turn.next().await {
        match event {
            TurnEvent::Text(text) => print!("{text}"),
            TurnEvent::Review(Review::Permission(wish)) => {
                println!("[allowed: {}]", wish.title());
                agent.reviews().allow_once(&wish).await?;
            }
            TurnEvent::Review(Review::Question(asked)) => agent.reviews().decline(&asked).await?,
            TurnEvent::Skipped => print!("[...]"),
            _ => {}
        }
        io::stdout().flush()?;
    }
    println!("\n[{:?}]", turn.result().await?);
    Ok(())
}

fn agent(program: &str, records: &Arc<RecordStorage>, session: &str) -> io::Result<AgentBuilder> {
    Ok(AgentBuilder::new(Claude::at(program), env::current_dir()?)
        .model("claude-opus-5")
        .sessions(records.clone())
        .session(session))
}

async fn converse(program: &str, records: &Arc<RecordStorage>) -> Result<(), Box<dyn Error>> {
    let agent = agent(program, records, "outside-example")?.start().await?;
    let talked = async {
        ask(&agent, "Say hello").await?;
        let holds = agent.settings().set_model("claude-sonnet-5").await?;
        println!("{} holds {holds:?}", agent.settings().model());
        agent
            .settings()
            .set_approval_mode(ApprovalMode::Auto)
            .await?;
        ask(&agent, "Write it down").await
    }
    .await;
    let report = agent.close(Close::WhenIdle).await?;
    println!("released: {}", report.released());
    talked
}

async fn leave(program: &str, records: &Arc<RecordStorage>) -> Result<(), Box<dyn Error>> {
    let left = agent(program, records, "outside-example-left")?
        .start()
        .await?;
    let mut turn = left.send("Write it down").await?;
    while !matches!(turn.next().await, Some(TurnEvent::Review(_)) | None) {}
    println!("waits for an answer: {}", left.reviews().list()?.len());
    drop(left);
    while let Some(event) = turn.next().await {
        if let TurnEvent::Text(text) = event {
            println!("left alone: {text}");
        }
    }
    println!("[{:?}]", turn.result().await?);
    loop {
        match agent(program, records, "outside-example-left")?
            .open()
            .await
        {
            Err(StartError::Failed {
                why: StartFault::Store(StorageError::Busy),
                ..
            }) => tokio::time::sleep(Duration::from_millis(20)).await,
            opened => {
                let state = opened?.state();
                let fresh = state.phase() == Phase::NotStarted && state.unfinished().is_empty();
                println!("open again, nothing left: {fresh}");
                return Ok(());
            }
        }
    }
}

async fn read_late(program: &str, records: &Arc<RecordStorage>) -> Result<(), Box<dyn Error>> {
    let agent = agent(program, records, "outside-example-late")?
        .start()
        .await?;
    let mut turn = agent.send("Count").await?;
    let report = agent.close(Close::WhenIdle).await?;
    println!("closed when it was done: {}", !report.forced());
    println!("[{:?}]", turn.result().await?);
    let (mut skipped, mut last) = (false, String::new());
    while let Some(event) = turn.next().await {
        match event {
            TurnEvent::Text(text) => last = text,
            TurnEvent::Skipped => skipped = true,
            _ => {}
        }
    }
    println!("read late, some of it gone: {skipped}, and it ends with {last}");
    Ok(())
}

async fn go_on(program: &str, records: &Arc<RecordStorage>) -> Result<(), Box<dyn Error>> {
    let session = "outside-example-cut";
    let cut = agent(program, records, session)?.start().await?;
    let mut turn = cut.send("Write it down").await?;
    let asked = loop {
        match turn.next().await {
            Some(TurnEvent::Review(Review::Permission(wish))) => break wish,
            Some(_) => {}
            None => return Err("it asked for nothing".into()),
        }
    };
    cut.close(Close::ForRestart).await?;
    drop(cut);
    if let Err(error) = turn.result().await {
        println!("cut, and owed: {}", error.owed());
    }

    let agent = agent(program, records, session)?.start().await?;
    let recovery = agent.recovery();
    recovery.settle().await?;
    for owed in recovery.list().await {
        println!("goes on under its id: {}", owed.id() == turn.id());
        let mut again = recovery.resume(owed.id()).await?;
        while let Some(event) = again.next().await {
            match event {
                TurnEvent::Text(text) => println!("{text}"),
                TurnEvent::Review(Review::Permission(wish)) => {
                    let late = agent.reviews().allow_once(&asked).await;
                    println!("the old review: {late:?}");
                    agent.reviews().allow_once(&wish).await?;
                }
                _ => {}
            }
        }
        println!("it ended: {:?}", again.result().await?);
    }
    let left = recovery.list().await.len();
    if let Some(turn) = agent.turn(turn.id()).await {
        println!("owed now: {left}, and its stop: {:?}", turn.stop().await);
    }
    agent.close(Close::WhenIdle).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let (Some(program), Some(folder)) = (arguments.next(), arguments.next()) else {
        return Err("usage: outside-example <claude-agent-acp> <folder for the records>".into());
    };
    let records = Arc::new(RecordStorage::new(folder)?);
    records.initialize().await?;
    let talked = async {
        converse(&program, &records).await?;
        leave(&program, &records).await?;
        read_late(&program, &records).await?;
        go_on(&program, &records).await
    }
    .await;
    records.shutdown().await?;
    talked
}
