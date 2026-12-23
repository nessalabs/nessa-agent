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
  reconnecting.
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
- One time limit covers the call with its waits and repeats.
- The older groups keep calling the way they do now until the new groups
  replace them.

## Observations and assumptions

- `repeat` and `changes` come from the contract
  (`protocol/product/manifest.json`). The client keeps no list of its own.
- The gateway keeps the promise behind `remembered`, also after a restart.
- `safe` means that doing it twice ends the same. A late first send can still
  land after a newer change by someone else. Whether a method may be marked
  `safe` despite that is decided in the contract.

## Requirements

- **CALL-001** [model]: In every order of answers, lost connections, cancels and time limits, a call tells its caller exactly one thing.
  Model rules: client-call#ToldOnce
- **CALL-002** [model]: A method marked `once` is sent once. Any other is sent a bounded number of times, and only to the gateway its first send went to. Work marked `once` or `remembered` is done at most once.
  Model rules: client-call#OnceIsSentOnce, client-call#RepeatsAreBounded, client-call#RepeatsStayOnOneGateway, client-call#DoneOnce
- **CALL-003** [model]: `applied: "no"` is said only when the work was not done and will not be. An answer is given only when it was.
  Model rules: client-call#NoMeansNotDone, client-call#AnsweredMeansDone
- **CALL-004** [property]: The client's own step keeps those rules from every state it can reach, and agrees with the model on replayed runs.
- **CALL-005**: A call repeats, ends and reports as the step decides: the same request ID on every send, the caller's own ID when given, one time limit for the whole call, and nothing left behind when it ends.
  Required scenarios: repeats-with-the-same-id, uses-the-callers-id, once-is-not-repeated, cancel-before-sending, cancel-while-sent, cancel-while-waiting, time-limit-covers-repeats, another-gateway, closed-for-good, not-connected, leaves-nothing-behind
- **CALL-006**: A caller sees two kinds of error. `Refusal` carries the gateway's code, `applied`, details and run ID. `CallFailed` carries a reason, `applied` and the run ID when there is one. `isRefusal` tells them apart and accepts only the codes of the method named.
  Required scenarios: refusal-carries-its-facts, failure-says-why, is-refusal-narrows, unknown-code, unreadable-answer, too-large
- **CALL-007**: A wrong method, field or refusal code does not compile.
  Required scenarios: wrong-method, wrong-field, wrong-code
- **CALL-008**: The rules run without a network, a real clock or random numbers. The fake wire and the WebSocket pass the same tests.
  Required scenarios: fake-wire, web-socket
- **CALL-009**: Each layer uses only the layers below it, and only an entrance picks the real parts. The page entrance loads nothing that needs Node and stays under its size limit.
  Required scenarios: page-has-no-node, page-size

## Plan

- [x] `model` The state page, the TLA+ model and its negative controls.
- [x] `step` The pure step, explored in full and replayed against the model.
- [ ] `layers` Files moved into the layers, with no change in behaviour.
- [ ] `ports` `Wire`, `Clock` and `Ids`, with the shared tests.
- [ ] `requester` Requests typed by the contract, and the two errors.
- [ ] `repeat` Repeats by the contract's `repeat`.
- [ ] `entrances` The four entrances and the size check.

## Verification

- `node scripts/state-docs/check.mjs --models --page=client-call`
- `node scripts/state-docs/probe-models.mjs --page=client-call`
- `node scripts/state-docs/replay-models.mjs --model=client-call`
- `pnpm client:test`
