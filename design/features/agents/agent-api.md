# The agent API others embed

## User intent

Saurav asked for nessa-sdk to be a product that other people can embed: a small,
stable public surface, used by our own server in the same way, with no Nessa
internals showing through (issue
[#2634](https://github.com/nessalabs/nessa-agent/issues/2634)). Someone with a
Rust program should start an agent, send it a message, answer its questions and
close it, in a program short enough to read in one sitting. When something
fails, the type of the error should say what to do next.

Two things are in the way today. `Agent` has about 55 public methods, plus a way
into the session manager behind it. And every one of them fails with the same
`AgentError`, whose 46 variants include many that the call at hand can never
return.

## The program we want to be able to write

```rust
use nessa_sdk::{Agent, Applied, Claude, Close, Review, SendError, TurnEvent};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = std::env::current_dir()?;
    let agent = Agent::builder(Claude::at("claude-agent-acp"), workspace)
        .model("opus")
        .start()
        .await?;

    let mut turn = match agent.send("Fix the failing test").await {
        Ok(turn) => turn,
        Err(SendError::Refused(why)) => return Err(why.into()),
        Err(error) if error.applied() == Applied::No => {
            agent.send("Fix the failing test").await?
        }
        Err(error) => return Err(error.into()),
    };

    while let Some(event) = turn.next().await {
        match event {
            TurnEvent::Text(text) => print!("{text}"),
            TurnEvent::Review(Review::Permission(ask)) => {
                println!("{}", ask.title());
                agent.reviews().allow_once(&ask).await?;
            }
            TurnEvent::Skipped => eprintln!("(some output was skipped)"),
            _ => {}
        }
    }
    println!("{:?}", turn.result().await?);

    let report = agent.close(Close::WhenIdle).await?;
    println!("released: {}", report.released());
    Ok(())
}
```

Its defaults: sessions are kept in memory, audit goes to a local sink that
always accepts, the clock is the system clock, access asks about every write.
Each has a builder method. A host such as nessa-server sets all of them.

## Observations and assumptions

- The state machine that runs an agent (`lifecycle.rs`, `scheduling.rs`,
  `resumption.rs`) is right and stays the only one. This plan changes how it is
  reached and adds one state, `Draining`, for a close that waits.
- Production already uses one `Agent` per opening: it prepares, authorizes and
  starts once, and builds a new one after a close. So `start()` can be one call,
  and a closed agent can stay closed.
- A turn's failure is saved in the session, so its type belongs beside the ports
  and not in the engine.
- The session store keeps its own copy of the error shape
  (`session_storage/snapshot/errors.rs`). That saved form does not change here;
  the store translates it.
- Every save is reconciled before the same id is looked up again. The
  [send page](../../../docs/state/services/sdk/agent-send.md) depends on this.

## Requirements

- **EMBED-001** [model]: In the model of every order of sends, closes, program deaths and failed cleanups, a waiting close cuts nothing and takes nothing new, a cutting close is the only thing that cuts a turn, the first cause stays, and a close says released only when the program is gone and the close is saved.
  Model rules: sdk-agent-handles#ClosedHoldsNoWork, sdk-agent-handles#DrainingTakesNothingNew, sdk-agent-handles#OnlyAnAskedCloseCuts, sdk-agent-handles#FirstCauseStays, sdk-agent-handles#ReleasedIsTrue, sdk-agent-handles#CloseCanFinish
- **EMBED-002** [model]: In the model of every start and every moment a caller may leave, start answers with a usable agent or with what is left, and dropping handles never cuts a turn or leaves an agent nobody can end.
  Model rules: sdk-agent-start-and-drop#OkMeansUsable, sdk-agent-start-and-drop#FailedStartSaysWhatIsLeft, sdk-agent-start-and-drop#ClosedLeavesNothing, sdk-agent-start-and-drop#WorkKeepsTheAgent, sdk-agent-start-and-drop#LeavingCutsNothing, sdk-agent-start-and-drop#StartCanAnswer, sdk-agent-start-and-drop#LeftAgentCanGo
- **EMBED-003** [model]: In the model of one message through lost saves, a silent agent and restarts, the agent is given the words at most once, and an answer of "nothing happened" is true for good.
  Model rules: sdk-agent-send#GivenOnce, sdk-agent-send#NoMeansNever, sdk-agent-send#OkMeansKept, sdk-agent-send#TakenIsSaved
- **EMBED-004** [model]: In the model of a slow, late or repeated reader, a turn's events never miss one silently, never end early, and never hide the result.
  Model rules: sdk-turn-events#GapIsTold, sdk-turn-events#EndsOnlySettled, sdk-turn-events#LastIsGiven, sdk-turn-events#ResultNeedsSettlement, sdk-turn-events#ReaderCanFinish, sdk-turn-events#ResultCanBeRead

### Rules that arrive with the code

Each becomes a requirement above in the pull request that makes it true.

| Rule | Arrives with | Checked by |
| --- | --- | --- |
| EMBED-005: Each operation fails with its own error type, and every variant of it can be reached. | errors | one test per variant on fakes; the match has no wildcard |
| EMBED-006: `applied()` is `No` only when nothing happened and nothing can still happen. | errors | an enumeration of every variant, plus the engine on a store and an agent that never answer |
| EMBED-007: The engine does what EMBED-001 says: a send during a waiting close is refused, a review is still answered, a cutting close takes over. | builder and handles | engine tests on fakes, one per row of the page's ordering table |
| EMBED-008: Dropping a `Turn` or an `Agent` returns at once and stops nothing. | builder and handles | engine tests, and one in the stress suite |
| EMBED-009: A `Turn` gives its own turn's events only, from the first. | builder and handles | engine tests with two turns and a slow reader |
| EMBED-010: A closed agent stays closed. | builder and handles | engine test over every handle's calls |
| EMBED-011: Every public name of nessa-sdk is on a checked list, documented, and usable without another Nessa crate. | public surface | a test that reads the list, `deny(missing_docs)`, and an example built outside the workspace |
| EMBED-012: nessa-server uses only names from nessa-sdk's root and the listed ports. | callers | the architecture check |

## Errors

### One type per operation

`Applied` is the same answer the wire gives: `No` when nothing happened and
nothing can still happen, `Unknown` otherwise. "It happened, but its record was
not saved" is also `Unknown`, because repeating it would do it twice.

| Type | Returned by | Variants | `applied()` |
| --- | --- | --- | --- |
| `StartError` | `builder.start` | `Settings`, `NotOffered`, `Unsupported`, `Input`, `Store`, `Provider`, `TookTooLong`, `ContextNotRestored`, `Unrecorded`, `Interrupted`, each of the last seven with `left` | `No` when `left` is empty |
| `SendError` | `send`, `steer` | `Closed`, `NotReady`, `Full`, `Refused`, `HostRefused`, `HostUnavailable`, `IdTaken`, `NotSaved`, `NotHandedOver`, `Unanswered`, `Unresolved`, `Unrecorded` | `Unknown` for the last three, and for `NotSaved` when the save may still land |
| `TurnError` | `turn.result` | `Closed`, `NotReady`, `Refused`, `HookRefused`, `Provider`, `OutputLimit`, `Unsaved`, `Interrupted`, `AfterEnd` | `No` for `NotReady`, `Refused`, `HookRefused`, and `Closed` before the turn ran |
| `StopError` | `turn.stop` | `Unsupported`, `NotRunning`, `Provider`, `Unrecorded` | `No` for the first two |
| `QueueError` | `queue().reorder`, `remove` | `Closed`, `NotQueued`, `OrderChanged`, `Unrecorded` | `No` for the first three |
| `ReviewError` | `reviews().answer`, `withdraw` | `NotWaiting`, `Invalid`, `Undelivered`, `Unrecorded` | `No` for the first two |
| `SettingsError` | `settings().model`, `access`, `effort` | `Closed`, `NotReady`, `Busy`, `Unsupported`, `Refused`, `Provider`, `Unrecorded` | `No` for the first five |
| `RecoveryError` | `recovery().resume`, `decline`, `retry` | `Closed`, `NotReady`, `NotOwed`, `Busy`, `Full`, `NotSaved`, `Unrecorded` | `No` for the first five |
| `CloseError` | `close` | `Kept`, `Unrecorded` | always `Unknown` |

`CloseError` carries the same report that a good close returns, so a caller
always learns what was released and what was not.

### Shared causes

Small types that several operations carry. None of them has variants its
operations cannot produce.

| Type | Says | Variants |
| --- | --- | --- |
| `InputRefusal` | why a message cannot be sent as it is | `Invalid`, `TooLarge`, `Image`, `ImageBytes`, `File`, `UnknownApp`, `AccessChanged` |
| `ProviderFault` | what went wrong with the agent program | `SignIn`, `UsageLimit`, `Refused`, `Lost`, `BrokeProtocol`, `Silent`, `Exited`, `Overran` |
| `EvidenceFault` | which required record is missing | `Audit`, `Store` |
| `Leftover` | what could not be released | `Program`, `ExecutableUse` |
| `NotReady` | why the agent cannot take a call now | today's attachment phases without `Attached` |
| `Aftermath` | what else failed after the first failure | at most one `EvidenceFault`, one `Leftover`, and the failed hooks |

`Aftermath` replaces today's five variants that box another `AgentError`. Those
nest without a bound, which is why a diagnostic limit of 128 nodes and 32
levels exists. A flat value needs neither.

Ports get their own answers and never see an operation's error. An audit sink
answers `EvidenceFault::Audit`. The store answers `StorageError`, and its save
says whether it was refused or never answered. The agent program's adapter
answers `ProviderFault`, `NotReady` for a failed opening, or
`InputRefusal` when only it can tell. `TurnError` and the shared causes live
beside the ports. The other operation types live in the engine.

### Where each of today's variants goes

| Today | Becomes |
| --- | --- |
| `AttachmentUnavailable` | `NotReady` in `SendError`, `TurnError`, `SettingsError`, `RecoveryError` |
| `AttachmentAuthorizationStale` | gone: `start()` authorizes and attaches in one call, so nobody can hold a stale authority |
| `OutputRetentionLimit` | `TurnError::OutputLimit` |
| `DiagnosticLimit` | gone: there is no error tree to bound; long provider text is cut where it arrives |
| `Configuration` | `StartError::Settings`; `SettingsError::Refused` for a model change |
| `SubmissionConflict` | `SendError::IdTaken` |
| `SubmissionUnresolved` | `SendError::Unresolved`; `TurnError::Interrupted` when a task died |
| `ExecutionObservation` | `TurnError::AfterEnd` when the outcome is known; `TurnError::Interrupted` when not |
| `MultipleOperationFailures` | the first failure's own variant, with the rest in `Aftermath` |
| `OperationAndCleanupFailure` | the same, with `Leftover` in `Aftermath` |
| `Scheduling` | `Full` in `SendError`, `RecoveryError`; `Duplicate` becomes `SendError::IdTaken`; `InvalidCapacity` is `StartError::Settings` |
| `StorageDuringClose` | `CloseError::Unrecorded` |
| `Storage` | `StartError::Store`, `SendError::NotSaved`, `TurnError::Unsaved`, `RecoveryError::NotSaved`; `EvidenceFault::Store` elsewhere |
| `StorageInitialization` | `StartError::Store` with `left` |
| `StorageAfterExecution` | `TurnError::AfterEnd` |
| `Unsupported` | `Unsupported` in `StartError`, `StopError`, `SettingsError` |
| `InvalidInput` | `InputRefusal::Invalid`; `StartError::Input` for a prompt; `ReviewError::Invalid`; `SettingsError::Refused`; `QueueError::NotQueued` or `OrderChanged` |
| `RefusedAfterSave` | `SendError::HostRefused` |
| `AfterSaveUnavailable` | `SendError::HostUnavailable` |
| `UnknownApp` | `InputRefusal::UnknownApp` |
| `UserImage` | `InputRefusal::ImageBytes` |
| `UserFile` | `InputRefusal::File` |
| `ImageInputRefused` | `InputRefusal::Image` |
| `MessageTooLarge` | `InputRefusal::TooLarge` |
| `Busy` | `Busy` in `SettingsError`, `RecoveryError`; gone from sending, which queues |
| `ApprovalModeChanged` | `InputRefusal::AccessChanged` |
| `Closed` | `Closed` in every type that has it; `TurnError::Closed` carries the cause |
| `SteeringUnconfirmed` | `SendError::Unanswered` |
| `StalePermission` | `ReviewError::NotWaiting` |
| `Protocol` | `ProviderFault::BrokeProtocol` |
| `AgentUnavailable` | `StartError::NotOffered`; `SettingsError::Refused` for a model of an agent that is no longer offered |
| `AuthenticationRequired` | `ProviderFault::SignIn` |
| `UsageLimitReached` | `ProviderFault::UsageLimit` |
| `ContextNotRestored` | `StartError::ContextNotRestored` |
| `Provider` | `ProviderFault::Refused` |
| `Transport` | `ProviderFault::Lost`; `ReviewError::Undelivered` for an answer; `SendError::NotHandedOver` when a steer never left |
| `AgentExited` | `ProviderFault::Exited` |
| `Deadline` | `ProviderFault::Silent`; `EvidenceFault::Audit` when the audit sink was the slow one |
| `StartupDeadline` | `StartError::TookTooLong` |
| `Backpressure` | `TurnEvent::Skipped` for a slow reader; `ProviderFault::Overran` when the agent sent more than the engine holds |
| `CleanupUncertain` | `Leftover::Program`; `CloseError::Kept` |
| `AuditFailure` | `EvidenceFault::Audit`, carried by each type's `Unrecorded` |
| `AuditAndCleanupFailure` | `Unrecorded` with `Leftover` in `Aftermath` |
| `PermissionAnswerDeliveryAndAuditFailure` | `ReviewError::Undelivered` with `Aftermath` |
| `BeforeInvocationHook` | `TurnError::HookRefused` |
| `AfterInvocationHooks` | `TurnError::AfterEnd` with the hooks in `Aftermath` |

`TurnError::AfterEnd` keeps the outcome the turn reached. It stays an error: a
turn whose required record is missing is never reported as a success.

## Handles

| Handle | Today's methods | New calls |
| --- | --- | --- |
| `Agent::builder` | `prepare`, `authorize_attachment`, `start_attachment`, `add_hook`, `add_invocation_hook`, `install_owned_lifetime` | builder nouns and `start()` |
| `Agent` | `enqueue`, `enqueue_with_notes`, `enqueue_steering`, `steer`, `invoke`, `subscribe` | `send`, `steer` |
| `Agent` | `close`, `suspend`, `close_report`, `suspend_report`, `end_owned_lifetime`, `awaits_close`, `attachment_cleanup_pending`, `may_hold_provider_resources` | `close(Close)`, `state()` |
| `Agent` | `capabilities`, `operation_capabilities`, `provider_identity`, `launch_offered`, `attachment_status`, `preview_group`, `read_traces` | `about()` |
| `Turn` | `QueuedInvocation::wait`, `cancel_turn`, `supports_turn_cancel`, event `next` | `next`, `result`, `stop`, `id` |
| `queue()` | `queued_ids`, `unsettled_execution_ids`, `active_execution_id`, `is_idle`, `reorder_queued`, `remove_queued` | `list`, `reorder`, `remove` |
| `reviews()` | `pending_permission`, `pending_reviews`, `pending_questions`, `answer_permission`, `answer_question`, `cancel_permission` | `list`, `answer`, `withdraw` |
| `settings()` | `approval_mode`, `set_approval_mode`, `idle_for_approval_change`, `effort_level`, `effort_levels`, `set_effort_level`, model changes | `model`, `access`, `effort`, and `set_…` for each |
| `recovery()` | `owed_turns`, `resume_turn`, `resume_turn_at`, `decline_turn`, `retry_declined_turns`, `retry_cancelled_receipts` | `list`, `resume`, `decline`, `retry` |
| `session()` | `session_manager` | reading history, notes and leases: only what callers use today |

`session()` is not in the shared contract. nessa-conversation reaches through
`session_manager()` in 45 places, mostly to read a snapshot, so the accessor
cannot go until something narrower takes its place.

Every call that changes something is recorded with who asked. The builder takes
one default actor for the simple program; `agent.acting_as(actor)` is a cheap
view for a host that serves many people.

`Close` is `WhenIdle`, `Now` or `ForRestart`. `ForRestart` is today's suspend: it
leaves the cut turns owed.

`send` takes anything that turns into a `NewTurn`: a string, or a value that
also carries files, notes, an id, and facts about who sent it.

## Cost

Handles are one reference and an id. Sending, stopping and answering stay at
today's cost; the queue holds at most 64 entries. Each `Turn` keeps at most 256
unread events, where today one stream of 256 is shared by all turns. An
`Aftermath` holds one record, one leftover and one entry for each hook.

## Plan

- [x] `model` Model the handles, start and drop, one message, and a turn's events, with a control for each rule.
- [ ] `errors` Add the operation types and shared causes, move every producer over, and delete `AgentError`. Waits for step 1 of the crate split; step 2 of the split waits for it.
- [ ] `handles` Add the builder, `Draining`, and the handles over the one state machine.
- [ ] `callers` Move nessa-conversation, nessa-gateway and nessa-server, one handle at a time, in an order agreed with the owner of nessa-conversation's layout. Then delete the old methods.
- [ ] `surface` List every public name, deny missing docs, and build the example from outside the workspace.
- [ ] `stress` Add a waiting close, a dropped turn and a slow reader to the conversation stress suite.

## Adversarial review

Pending.

## Verification

- `node scripts/state-docs/check.mjs --models` for the four pages, and the
  controls in `scripts/state-docs/probes/agent-handles.mjs`,
  `agent-start-and-drop.mjs`, `agent-send.mjs` and `turn-events.mjs`.
