# Embed an agent in your program

nessa-sdk runs a coding agent inside a Rust program of your own. You give it the agent's
program and a folder; it starts the agent, passes your messages on, brings you what it
says and asks, and keeps the session. You need no Nessa app and no Nessa server.

You need Rust, and `claude-agent-acp`, the program that runs Claude:

```sh
npm install -g @agentclientprotocol/claude-agent-acp@0.76.0
```

It signs in with `ANTHROPIC_API_KEY`, or with what `claude auth login` saved. It runs on
macOS and Linux. nessa-sdk is not on crates.io yet, so take it from the repository:

```toml
[dependencies]
nessa-sdk = { git = "https://github.com/nessalabs/nessa-agent" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## Say something and read the answer

```rust,no_run
use nessa_sdk::{AgentBuilder, Claude, Close, Review, TurnEvent};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let agent = AgentBuilder::new(Claude::at("claude-agent-acp"), "./my-project")
        .start()
        .await?;

    let mut turn = agent.send("Say hello, then write it to hello.txt").await?;
    while let Some(event) = turn.next().await {
        match event {
            TurnEvent::Text(text) => print!("{text}"),
            TurnEvent::Review(Review::Permission(wish)) => {
                println!("allowed: {}", wish.title());
                agent.reviews().allow_once(&wish).await?;
            }
            TurnEvent::Review(Review::Question(asked)) => {
                agent.reviews().decline(&asked).await?;
            }
            _ => {}
        }
    }
    println!("{:?}", turn.result().await?);

    agent.close(Close::WhenIdle).await?;
    Ok(())
}
```

```mermaid
sequenceDiagram
    participant Y as Your program
    participant N as nessa-sdk
    participant A as The agent's program
    Y->>N: start()
    N->>A: start it in the folder
    Y->>N: send("Say hello…")
    N->>N: save the message
    N->>A: the message
    A-->>N: text
    N-->>Y: TurnEvent::Text
    A->>N: may I write hello.txt?
    N-->>Y: TurnEvent::Review
    Y->>N: allow_once
    N->>A: yes
    A-->>N: done
    N->>N: save how it ended
    N-->>Y: result()
    Y->>N: close(WhenIdle)
    N->>A: end it
```

This prints every permission it gives. A real program shows `wish.title()` and
`wish.arguments_json()` to somebody first, and calls `allow_once` or `deny`.

Three things are off until you turn them on:

- **Nothing is audited.** `audit(sink)` tells your sink of every message, answer and close.
- **The session is only in memory.** [Keep the session](#keep-the-session) saves it.
- **The agent may not run shell commands.** Its own shell is refused, because nothing here
  could stop what a command leaves running. It reads, searches and changes files.

## Handles

An `Agent` is cheap to clone, and every clone is the same agent. Its calls are grouped by
what they are about.

| To | Use |
| --- | --- |
| send a message | `agent.send(…)`, or `agent.steer(…)` to add to the turn that runs |
| read a turn, stop it, learn how it ended | the `Turn` that `send` gives, or `agent.turn(id)` for one you know by its id |
| answer what the agent asks | `agent.reviews()` |
| see and change what waits | `agent.queue()` |
| change the model, the access or the effort | `agent.settings()` |
| go on after a crash or a restart | `agent.recovery()` |
| see what it is doing | `agent.state()` |
| see what it is and can do | `agent.about()` |
| end it | `agent.close(…)` |

A message that is sent while a turn runs waits in the queue. Dropping a `Turn` stops
nothing: the agent goes on, and `turn.stop()` is what stops it.

If you read slowly you lose the oldest events, never the newest, and `TurnEvent::Skipped`
stands where they were. `result()` is there all the same, and `reviews().list()` still
names every review that waits.

## When something fails

Each call has an error type of its own, whose variants say what to do next. `applied()`
says whether what you asked may have happened all the same:

```rust
use nessa_sdk::{Agent, NewTurn, SendError, Turn};
use std::time::Duration;

async fn send(agent: &Agent, id: &str, text: &str) -> Result<Turn, SendError> {
    loop {
        match agent.send(NewTurn::new(text).id(id)).await {
            Err(SendError::Recovering | SendError::Full) => {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            answer => return answer,
        }
    }
}
```

`Applied::No` means that the agent was not given the message and never will be.
`Applied::Unknown` means that it may have been. Give a message an id of your own when you
may send it twice: the second send joins the first and the agent sees it once.

A turn that you stopped ends as `Ok(ExecutionOutcome::Cancelled)`. A turn that failed says
with `owed()` whether it can go on later, and with `usage_limit()` whether the account ran
out and when that ends.

If `start()` fails with `StartError::Left`, the agent's program may still run. The error
carries the `Agent`: close it.

## Keep the session

Give the builder a store and a name for the session. The next start with the same name goes on
where the last one ended, also after a crash.

```rust,no_run
use nessa_sdk::session_storage::RecordStorage;
use nessa_sdk::sessions::SessionStorage;
use nessa_sdk::{AgentBuilder, Claude, Close};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let records = Arc::new(RecordStorage::new("./records")?);
    records.initialize().await?;

    let agent = AgentBuilder::new(Claude::at("claude-agent-acp"), "./my-project")
        .sessions(records.clone())
        .session("main")
        .start()
        .await?;

    let recovery = agent.recovery();
    recovery.settle().await?;
    for owed in recovery.list().await {
        if owed.may_have_begun() {
            println!("{} was cut and goes on", owed.id());
        }
        let turn = recovery.resume(owed.id()).await?;
        println!("{:?}", turn.result().await?);
    }

    agent.close(Close::ForRestart).await?;
    records.shutdown().await?;
    Ok(())
}
```

Nothing is ever run again by itself. `recovery().list()` names the messages that were cut and
you decide about each: `resume` or `decline`. A resumed agent is told that it was cut and why, so it
looks at what is done already. A real program also reads the events of a resumed turn, because it may
ask for permission again.

One program at a time holds the records folder; a second one gets `StorageError::Busy` from
`initialize()`. Within a program, a session has one agent at a time, and opening it a second time fails
with `StartFault::Store(StorageError::Busy)`.

How you close decides what is owed:

| Close | What runs | What waits |
| --- | --- | --- |
| `Close::WhenIdle` | ends by itself | runs, and ends by itself |
| `Close::ForRestart` | is cut, and is owed | is owed |
| `Close::Now` | is cut for good | never runs |

Dropping the last `Agent` closes it too: what it took goes on, and a review that nobody can answer any
more is declined. Keep the Tokio runtime alive until a `close` has answered, or the agent's
program may outlive yours.

## Serve many people

`agent.acting_as(Actor)` gives a handle for somebody. What is asked through it is recorded with their
name. nessa-sdk does not check who somebody is or what they may do: that is your program's job,
before it calls.

[`examples/outside-server`](../../crates/nessa-sdk/examples/outside-server) is a small HTTP server that
keeps many sessions, lets one request answer what another one's turn asks, and goes on
after a restart. Copy from it.

## Bring your own parts

The names above are at the root of the crate. Its modules are for a program that brings parts of
its own, and each says what it is about:

- a store of your own: `sessions::SessionStorage`
- an audit of your own: `executions::ExecutionAudit`
- a rule that refuses tool calls: `hooks::InvocationHook`, given to `AgentParts`
- an agent program of your own: `providers::AgentProvider`, given to `AgentParts`

`AgentBuilder` is a short way to fill `AgentParts` and covers only the first two. For the others, make the
provider yourself, for Claude an `acp::binding::AcpBinding`, and call `Agent::open(AgentParts { … })`. A
few of the names for this take types of the `nessa-types` crate, which is in the same repository.

```rust
use nessa_sdk::hooks::{
    HookError, InvocationHook, InvocationObservationWindow, ProposedToolCall, ToolVerdict,
};
use nessa_sdk::permissions::RefusalOutcome;

struct NoFetching;

impl InvocationHook for NoFetching {
    fn before_permission_review(
        &self,
        call: &ProposedToolCall<'_>,
        _: &InvocationObservationWindow<'_>,
    ) -> Result<ToolVerdict, HookError> {
        if call.name() == "WebFetch" {
            return Ok(ToolVerdict::refuse("no fetching here", RefusalOutcome::Continue));
        }
        Ok(ToolVerdict::Allow)
    }
}
```

A hook sees only the tool calls that the agent asks about. One that it runs without asking never
reaches a hook.

## Reference

Every public name is described in the crate's own documentation, which you read with

```sh
cargo doc -p nessa-sdk --no-deps --open
```

The list of names is [one file](../../crates/nessa-sdk/src/lib.rs). What a reader of the code
needs, such as what is saved when, is in the
[execution guides](../../crates/nessa-sdk/docs/agent_execution/README.md), and the rules the API keeps
are in [its plan](../../design/features/agents/agent-api.md).

A program that talks to a Nessa server and runs no agent itself does not need this crate. It uses
[the client](gateway-chat.md).
