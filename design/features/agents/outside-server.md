# A server somebody else builds on nessa-sdk

## User intent

nessa-sdk is a product other people embed (issue
[#2634](https://github.com/nessalabs/nessa-agent/issues/2634)). The
[agent API plan](agent-api.md) has a short program that talks to one agent. A
real host is harder: many sessions, a person who answers a review from another
request, callers that hang up, and a restart. This example shows that a server
like that needs nessa-sdk and nothing else of ours. Whatever it cannot do is a gap
in nessa-sdk, and is closed there.

## What it is

[examples/outside-server](../../../crates/nessa-sdk/examples/outside-server) is a
Cargo project of its own. It listens on this computer only, and every request
carries the key in `OUTSIDE_SERVER_KEY`.

| Request | Does |
| --- | --- |
| `PUT /sessions/{session}/messages/{message}` | Sends the text in its body, and answers with what the agent does, one JSON object on each line. The last line says how the turn ended. The same request again joins the same message. When a restart or a failure cut the message, it goes on, and the answer is the rest of it. |
| `GET /sessions/{session}/reviews` | Lists what the agent waits on a person for. |
| `POST /sessions/{session}/messages/{message}/reviews/{review}` | Answers one of them with `allow` or `deny`. A question can only be denied. |
| `DELETE /sessions/{session}/agent` | Ends the agent program. The next message starts one that continues the session. |

A line is one of `text`, `review`, `reviewClosed`, `skipped`, and last `ended` or
`error`. After `skipped`, list the reviews: one may be among what was missed.

What a session refuses is `{"error": …, "mayHaveHappened": …}`. For a message, the
second field is nessa-sdk's `applied()`: when it is false, the agent was not given
the message by this request, so it can be sent again. Send it under the same id: a
second request with that id may be on its way to the agent that comes next, and the
two are one message. Where the
server could not ask the session's records, it is true. It is also true when a cut
message could not go on, because it is still owed. A 409 then says that something holds
it back: a failure cut it and a later message ran, or it waited behind a message that hit
a usage limit. Waiting does not help then: send the words under a new id. One that a
restart cut goes on also after a later message. A repeated answer to a
review is told that no such review waits, also when the first one was taken.
Requests that reach no session, such as an unknown path, get axum's own answers.

```text
main.rs       puts it together: arguments, records, listener, and the order of a stop
http.rs       turns requests into calls, and events into lines
sessions.rs   owns which agent each session has
```

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| OUTSIDE-001 | The example names nessa-sdk and nothing else of ours, with the features a plain dependency turns on, and only versions the workspace has. | `outsiderFailures` and `versionFailures` in `scripts/outside-example.mjs`, on every run, with their own tests |
| OUTSIDE-002 | A session has one agent at a time. A broken one is replaced, a late report never closes its successor, an ended session opens again once nobody uses the old agent, and the records are shut down after the last agent. | [model] Model rules: sdk-outside-server#OneAgent, sdk-outside-server#SessionIsFree, sdk-outside-server#LettingGoCanFinish, sdk-outside-server#NoneIsForgotten, sdk-outside-server#OnlyBrokenIsReported, sdk-outside-server#StoreOutlivesAgents, sdk-outside-server#StopCanFinish. In the code: `src/sessions/tests.rs`, and `brokenAgent`, `killedAgent` and `endedWhileStarting` in `scripts/outside-server.mjs`. No check has a close that fails, so the line that reads `released()` is held by review |
| OUTSIDE-003 | A review is answered by its message and its id, from a request other than the one that reads the turn. Another message's review, a review that is over and an answer it doesn't take are refused. | `firstRun`, there |
| OUTSIDE-004 | After a restart the agent program continues the session it had, a message sent before is not run again, and the caller of a turn that waited for a review is told that it was cut and may still happen. | `secondRun` and `talkToServer`, there |
| OUTSIDE-005 | A caller that hangs up while its session opens leaves a session the next message can use. | `hungUp`, there |
| OUTSIDE-006 | A request without the key reaches no session. | `strangers`, there |
| OUTSIDE-007 | Whether a message may have happened is read from the session, also when its agent cannot start: one that ran is answered with its ending, and a new one says that nothing happened. | `brokenAgent`, `killedAgent` and `firstRun`, there; `src/sessions/tests.rs` for a server that stops and for a session open somewhere else. A failed answer to a review and a request that broke off are held by review |
| OUTSIDE-008 | After a restart, a message that waited for a review is resumed once, under the id its caller sent, and the caller reads the rest of it with that id. The review it stopped at is asked again and can be answered. | `goesOn`, there: two callers ask for `m4` at once. `goesOnAfterALaterOne` sends another message first, and `killedAgent` has a message that a failure cut and a later one holds back. The states are on [the page](../../../docs/state/services/sdk/outside-server.md#a-message-that-was-cut) |
| OUTSIDE-009 | The short example cuts a message that waits for a review, starts again and goes on with it under its id. The old review takes no answer, the new one does, and the message is then over. | `go_on` in `examples/outside`, read by `conversationFailures` in `scripts/outside-example.mjs` |

`just outside-example` runs all of these but the model, in about two minutes, most
of it building. CI runs the same script for every change that reaches nessa-sdk.

## What nessa-sdk was missing

- **A review could not be named outside the process.** `ReviewId` was only
  comparable. It has a text now, so an answer that comes back later is matched to
  the review it is for and to no other.
- **A turn that a restart cut could not be run again.** `Close::ForRestart` left it
  owed, and nothing on the root `Agent` resumed it. `recovery()` does now, and the short
  example uses it (OUTSIDE-009), and so does this server (OUTSIDE-008).

## Assumptions and limits

- One lock for all sessions keeps the example readable. While an agent closes, other
  sessions wait.
- Nothing ends an agent that nobody uses. A server for many people needs a limit.
- An agent that can run a command as the same user can read the key from the server's
  process and answer its own reviews. `Claude` runs no commands here. A real host
  keeps its key elsewhere.
- Nothing is audited: the builder's default keeps no record of who answered what.
- It runs on macOS and Linux, like `Claude`.
- Building the second project after the first compiles some crates again, because it
  asks for more of tokio. The build time the script prints is the first one's.
