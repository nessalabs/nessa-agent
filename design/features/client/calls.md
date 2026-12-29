# Calls through the client

## User intent

Saurav (2026-12-23, SDK build): build the client so that its concerns are
properly separated, a change touches little, and everything can be tested as
much as possible. The client API is promised to our own apps and plugins.

A person writing an app asks for one thing and is told one thing. If it
failed, they can tell whether it may have happened, without reading our code.

Sources:

- [One call across a lost connection](../../../docs/state/services/client/call.md)
  owns the chart, the event table and the TLA+ model.
- [Managed connection](../../../docs/state/services/client/connection.md) owns
  reconnecting, and noticing that the gateway is gone.
- Issue: https://github.com/nessalabs/nessa-agent/issues/2634

## Decisions

- A refusal ends the call. Only a lost connection leads to a repeat. A busy
  gateway is not asked again by itself.
- A call started without a connection fails at once, as today. Nothing was
  sent, so it says `no`. Waiting for a connection happens only for a call that
  was already sent.
- A repeat goes only to the gateway and person the first send went to. Each
  gateway remembers its own requests, so another one would do the work again.
- After an unanswered send, a refusal of the repeat is reported as `unknown`.
- One time limit covers the call with its waits and repeats. On this path the
  wire keeps no timer of its own. In a plugin's page the window asks for the page,
  and the window's request has its own limit, told by `atLeastMs`.
- The same person means the same gateway, organization and principal in the
  session the gateway confirmed.
- `applied` speaks for this call only. A caller who repeats by hand with an ID
  from an earlier call still has the doubt that call left.
- The older chat commands and MCP App calls keep that doubt for their caller, since
  they offer the repeat (`retry()`, or the same prepared message again). They read
  `applied` and nothing else. They had a list of codes of their own, and it
  disagreed with the gateway's ([one answer](../gateway/sessions-area.md)).
- The doubt lives in the window's memory, for the last thousand IDs that
  ended in doubt. A window that was loaded again starts without it.
- A message is known by its own ID (`turnId`) as well as by its request's: a
  window that sends the same message again under a new request ID keeps the doubt.
- "Never sent" is what the client knows for certain: too large, or no connection to
  send it on. A connection that closes under the call is `unknown`.
- `uncertain` is not "worth another try". A busy gateway did nothing, and may be
  asked again: closing an MCP App tries its release again after such an answer.
- "Same request ID" is `params.requestId`. The ID on the wire is the run ID in
  the logs, and is new for every send.
- A call is sent at most three times (`MAX_SENDS` in the pure step).
- The phone sends calls of the lanes `requests` and `controls` together. The other
  lanes have few places on a gateway, for all its clients or for one connection
  (record reads have one), and a call without a place is refused as busy.
- The phone's client gives writing one request 30 seconds. A request written in part
  cannot be taken back, so past that the connection ends.
- The older API objects keep calling the way they do now until
  [the groups](groups.md) replace them.

## Observations and assumptions

- `repeat`, `changes` and `requestId` come from the contract
  (`protocol/product/method-facts.json`), which generates both the table and the
  types. The client keeps no list of its own.
- The gateway keeps the promise behind `remembered`, also after a restart.
- `safe` covers reads, changes guarded by `ifRevision`, and ending one thing
  whose ID is never used again. A plain setter is `once`, because a late first
  send would undo a newer change.
- A method the contract says nothing about counts as `once` and as
  changing something, so its failures say `unknown`.

## Requirements

- **CALL-001** [model]: In every order of answers, lost connections, cancels and time limits, a call tells its caller at most one thing, and that thing comes from its newest send.
  Model rules: client-call#ToldOnce, client-call#EndedByTheNewestSend
- **CALL-002** [model]: A method marked `once` is sent once. Any other is sent a bounded number of times, and only to the gateway its first send went to. The work is done at most once.
  Model rules: client-call#OnceIsSentOnce, client-call#RepeatsAreBounded, client-call#RepeatsStayOnOneGateway, client-call#DoneOnce
- **CALL-003** [model]: `applied: "no"` is said only when the work was not done and will not be. `unknown` is said only when a request that changes something was handed to a connection. An answer is given only when the work was done.
  Model rules: client-call#NoMeansNotDone, client-call#UnknownNeedsASend, client-call#RefusedOnlySendSaysNo, client-call#AnsweredMeansDone
- **CALL-004** [property]: The client's own step keeps those rules from every state it can reach, agrees with the model on replayed runs, always ends at its time limit, and can be answered on a repeat.
- **CALL-005**: A call repeats, ends and reports as the step decides: the same request ID on every send, the caller's own ID when given, one time limit for the whole call, and nothing left behind when it ends.
  Required scenarios: no-contract-entry, repeats-with-the-same-id, uses-the-callers-id, once-is-not-repeated, cancel-before-sending, cancel-while-sent, cancel-while-waiting, time-limit-covers-repeats, another-gateway, closed-for-good, not-connected, leaves-nothing-behind
- **CALL-006**: A caller sees two kinds of error. `Refusal` carries the gateway's code, `applied`, details and run ID, and says when what was refused was a repeat after a lost connection. `CallFailed` carries a reason, `applied` and the run ID when there is one. `isRefusal` tells them apart and accepts only the codes of the method named.
  Required scenarios: refusal-carries-its-facts, failure-says-why, is-refusal-narrows, unknown-code, unreadable-answer, too-large
- **CALL-007**: A wrong method, field or refusal code does not compile.
  Required scenarios: wrong-method, wrong-field, wrong-code
- **CALL-008**: The rules run without a network, a real clock or random numbers. The fake wire and the WebSocket pass the same tests.
  Required scenarios: fake-wire, web-socket
- **CALL-009**: Each layer uses only the layers below it, and only an entrance picks the real parts. The page entrance loads nothing that needs Node and stays under its size limit.
  Required scenarios: page-has-no-node, page-size
- **CALL-010**: What only our own apps use is behind `@nessa/client/internal`. They import that entrance, never `@nessa/client`, and nothing outside them imports it.
  Required scenarios: internal-adds-to-the-public-one, each-side-keeps-its-entrance
- **CALL-011**: A failed chat command or MCP App call is certain not to have happened only when the gateway said `no`, or the client never sent it. The code decides nothing. After a try of the same request or the same message that may have happened, it stays unknown until the request is answered, or the gateway says what became of the whole choice (a model choice not applied, a review still waiting).
  Required scenarios: only-what-the-gateway-said, never-sent, earlier-try-in-doubt, same-message-again, another-request, gateway-settles-the-choice, leaves-nothing-behind
- **CALL-012** [model]: For the standard heartbeat (paired direct connections with a fallback use [paired route recovery](paired-route-recovery.md)), a gateway that no longer answers does not leave the client connected for more than about 35 seconds, and one that answers within ten seconds is never given up, also when the computer slept, the window was in the background or a long upload is on its way.
  Model rules: client-connection#AnsweringGatewayIsKept, client-connection#SilenceEndsTheConnection
  Required scenarios: gone-gateway, quiet-gateway, anything-counts, slept, long-upload
- **CALL-013**: The phone's client waits for each call as long as the contract lets the gateway work on it, and sends the next calls meanwhile, so a Stop passes a message whose agent is still starting. An answer that comes too late ends its own call and no other. It has at most four `controls` calls out at once, the number the contract gives each connection (`x-connectionCalls`) and the gateway's own default, so the gateway does not refuse one of them as busy. A gateway configured with fewer `controlSlots` still does. In the other lanes with few places it has one call at a time.
  Required scenarios: waits-as-long, late-answer, one-at-a-time, controls-at-once

## Plan

- [x] `model` The state page, the TLA+ model and its negative controls.
- [x] `step` The pure step, explored in full and replayed against the model.
- [x] `layers` Files moved into the layers, with no change in behaviour.
- [x] `ports` `Wire`, `Clock` and `Ids`, with the shared tests. Hosted sign-in,
  guest reach and review details still read their own timers. They move with the
  groups.
- [x] `requester` Requests typed by the contract, and the two errors.
- [x] `repeat` Repeats by the contract's `repeat`, with a check that only one file
  outside the wire session sends. The rules come from
  the generated `product-method-rules.ts`.
- [x] `groups` (piece K) [The groups](groups.md) use typed requests. The README
  says what is repeated. The state pages follow the screens as
  they move (piece D), because they describe what a screen calls.
- [x] `entrances` `@nessa/client`, `/node` and `/page`, and the size check.
- [x] `internal` `/internal` for our own apps. `@nessa/client` keeps connecting, the
  groups, the contract's types and the errors.
- [x] `applied` (piece K) The chat commands and MCP App calls read `applied`; the
  client's own list of codes is gone (CALL-011).
- [x] `old-api` The old class and its error files are gone (piece D). Its methods left
  the plugin page with the page's switch to the groups (piece K).
- [x] `alive` Both clients notice a gateway that vanished (CALL-012).
- [x] `phone-calls` The phone's calls have the contract's time and run together (CALL-013).

## Verification

- `node scripts/state-docs/check.mjs --models --page=client-call --page=client-connection`
- `node scripts/state-docs/probe-models.mjs --page=client-call`
- `node scripts/state-docs/replay-models.mjs --model=client-call`
- `pnpm client:test`
- `cargo test -p nessa-client-core --lib product::`
