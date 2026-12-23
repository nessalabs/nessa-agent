use nessa_sdk::session_storage::RecordStorage;
use nessa_sdk::sessions::SessionStorage;
use nessa_sdk::{Agent, AgentBuilder, Claude, Close, Review, TurnEvent};
use std::{env, error::Error, io::Write, sync::Arc};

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
        std::io::stdout().flush()?;
    }
    println!("\n[{:?}]", turn.result().await?);
    Ok(())
}

async fn converse(program: String, records: Arc<RecordStorage>) -> Result<(), Box<dyn Error>> {
    let agent = AgentBuilder::new(Claude::at(program), env::current_dir()?)
        .model("claude-opus-5")
        .sessions(records)
        .session("outside-example")
        .start()
        .await?;
    let talked = async {
        ask(&agent, "Say hello").await?;
        ask(&agent, "Write it down").await
    }
    .await;
    let report = agent.close(Close::WhenIdle).await?;
    println!("released: {}", report.released());
    talked
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let (Some(program), Some(folder)) = (arguments.next(), arguments.next()) else {
        return Err("usage: outside-example <claude-agent-acp> <folder for the records>".into());
    };
    let records = Arc::new(RecordStorage::new(folder)?);
    records.initialize().await?;
    let talked = converse(program, records.clone()).await;
    records.shutdown().await?;
    talked
}
