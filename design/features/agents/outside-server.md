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
| `PUT /sessions/{session}/messages/{message}` | Sends the text in its body, and answers with what the agent does, one JSON object on each line. The last line says how the turn ended. The same request again joins the same message. |
| `GET /sessions/{session}/reviews` | Lists what the agent waits on a person for. |
| `POST /sessions/{session}/messages/{message}/reviews/{review}` | Answers one of them with `allow` or `deny`. A question can only be denied. |
| `DELETE /sessions/{session}/agent` | Ends the agent program. The next message starts one that continues the session. |

A failure answers `{"error": …, "mayHaveHappened": …}`. The second field is
nessa-sdk's `applied()`: when it is false, the message can be sent again under a new
id.

```text
main.rs       puts it together: arguments, records, listener, and the order of a stop
http.rs       turns requests into calls, and events into lines
sessions.rs   owns which agent each session has
```

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| OUTSIDE-001 | The example names nessa-sdk and nothing else of ours, with the features a plain dependency turns on, and only versions the workspace has. | `outsiderFailures` and `versionFailures` in `scripts/outside-example.mjs`, on every run, with their own tests |
| OUTSIDE-002 | A session has one agent at a time. A broken one is replaced, a late report never closes its successor, and the records are shut down after the last agent. | Model: `sdk-outside-server`, in [the state page](../../../docs/state/services/sdk/outside-server.md) |
| OUTSIDE-003 | A review is answered by its message and its id, from a request other than the one that reads the turn. Another message's review, a review that is over and an answer it doesn't take are refused. | `firstRun` in `scripts/outside-server.mjs` |
| OUTSIDE-004 | After a restart the agent program continues the session it had, a message sent before is not run again, and a turn that waited for a review was ended for its caller. | `secondRun` and `talkToServer`, there |
| OUTSIDE-005 | A caller that hangs up while its session opens leaves a session the next message can use. | `hungUp`, there |
| OUTSIDE-006 | A request without the key reaches no session, and an agent that cannot start says that nothing was sent. | `firstRun` and `withoutAnAgent`, there |

`just outside-example` checks all of them in about a minute and a half, most of it
building. CI runs the same script for every change that reaches nessa-sdk.

## What nessa-sdk was missing

- **A review could not be named outside the process.** `ReviewId` was only
  comparable. It has a text now, so an answer that comes back later is matched to
  the review it is for and to no other.
- **A turn that a restart cut cannot be run again.** `Close::ForRestart` leaves it
  owed, and nothing public resumes it yet. It arrives with `recovery()`; the
  example resumes the turn then, and answers the review it stopped at.

## Assumptions and limits

- One lock for all sessions keeps the example readable. While an agent closes, other
  sessions wait.
- Nothing ends an agent that nobody uses. A server for many people needs a limit.
- Nothing is audited: the builder's default keeps no record of who answered what.
- It runs on macOS and Linux, like `Claude`.
- Building the second project after the first compiles some crates again, because it
  asks for more of tokio. The build time the script prints is the first one's.
