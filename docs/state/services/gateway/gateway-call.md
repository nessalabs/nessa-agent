---
id: gateway-call
title: Carry one request through the gateway
kind: statechart
status: implemented
sourceRevision: 5ab001846a87dfdfdee06dcc124a0927dee51f59
parent: gateway
summary: One request takes a place in its lane, is allowed by Cedar, reaches one
  handler and is answered once. An answer that says nothing happened is always
  true, and work whose answer was lost says so.
sources:
  - crates/nessa-gateway-frame-core/src/outcome.rs
  - crates/nessa-gateway-frame/src/enter.rs
  - crates/nessa-gateway-frame/src/end.rs
  - crates/nessa-gateway-frame/src/lanes.rs
  - crates/nessa-gateway-frame/src/routes.rs
  - crates/nessa-gateway/src/product/areas.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-gateway/src/product/admission.rs
  - docs/state/tla/services/gateway/GatewayCall.tla
model:
  spec: tla/services/gateway/GatewayCall.tla
  config: tla/services/gateway/GatewayCall.cfg
  steps:
    Admit: The socket reads a request. It takes a place in its lane, or is refused
      when the lane is full.
    Allow: The session is read as it stands now, and Cedar allows this request.
    RefuseBeforeEntering: The session ended, Cedar denies it, its method isn't set
      up here, or its params can't be read.
    Enter: Its params are read and its handler starts.
    Change: The handler makes its change.
    Succeeds: The handler answers.
    SaysNo: The handler refuses, and nothing happened.
    SaysUnknown: The handler can't tell whether the change happened.
    Panics: The handler breaks.
    Deadline: The answer is due and the handler is still working, so the way in
      stops listening.
    AnswerLost: The way in answers for work it no longer listens to.
    Disconnect: The person's connection goes.
    SignInEnds: The person's credential or membership ends.
diagramLinks: {}
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T11:44:50.261Z
  config: tla/services/gateway/GatewayCall.cfg
  modelDigest: b3f516d44d200191bc8dc5358ad77e43e80e4b20372335d7d132dceacd46285c
  states: 1204
  held:
    - TypeOK
    - NoMeansNothingHappened
    - ReadsAreNeverUnknown
    - OneEnd
    - RecordIsTheAnswer
    - RunningWorkHoldsItsPlace
    - PlacesComeBack
    - LaneIsBounded
    - AppWorkStops
    - EntersOnlyWhenAllowed
  broke: []
  unchecked: []
---
# Carry one request through the gateway

This page follows one request to a method whose area uses the one way in
(`nessa-gateway-frame`). It starts when the socket has read the frame, and ends
when the request has its one answer and its one record. How a session outage is
answered belongs to [admission answers](admission-answers.md), which this page
relies on. A full lane is the one end without a record in the gateway today: the
socket takes the place for every method, so it refuses, answers and notes the
limit itself. That moves here with the last method. Methods that have not moved to the one way in still go through the
older function in `socket.rs` and are not covered here.

```mermaid
stateDiagram-v2
    [*] --> Admitted: read [a place is free] / take the place
    [*] --> Ended: read [lane full] / refuse, nothing happened
    Admitted --> Allowed: gate asked [still signed in and Cedar allows]
    Admitted --> Ended: gate asked [ended, denied or unavailable] / refuse, nothing happened
    Allowed --> Running: params read / start the handler
    Allowed --> Ended: not set up or unreadable / refuse, nothing happened
    Running --> Ended: handler answers or refuses
    Running --> Ended: handler breaks / unknown for a change
    Running --> Closing: deadline passes / stop listening
    Closing --> Ended: answer and record / unknown for a change
    Ended --> [*]
```

The work and the answer are separate facts. The deadline ends the answer, not
the work:

```mermaid
stateDiagram-v2
    [*] --> Working: handler starts / holds its place
    Working --> Over: handler ends / give the place back
    Working --> Over: caller leaves or deadline passes [lane ends with its caller] / stop, give the place back
    Over --> [*]
```

An app's call is the exception: it never outlives its answer or its caller, so
its area names how long it may take.

Two sides can write the record: the way in, and the work's own task when nobody
waits any more. One locked value holds what the work ended with or who writes the
record, so one of them always does and never both. Work that ends after the way
in took the record is recorded as late. When an ordinary caller is gone, the
work writes the one record itself.

## What each event does

| Event | Before the handler | While the handler works | After the answer |
| --- | --- | --- | --- |
| Lane full | Refused, nothing happened | Can't occur | Can't occur |
| Session ended | Refused if the gate has not answered yet, nothing happened. A yes it already gave stands | The work goes on. The connection closes by its own rule | No effect |
| Cedar denies | Refused, nothing happened | Not asked again | No effect |
| Params can't be read, or not set up | Refused, nothing happened | Can't occur | Can't occur |
| Handler answers | Can't occur | Answered. An answer too large to send is `unknown` for a change | Recorded as late, the answer stands |
| Handler refuses | Can't occur | It says itself whether nothing happened or it can't tell | Recorded as late, the answer stands |
| Handler panics | Can't occur | `unknown` for a change, otherwise nothing happened | Recorded as late, the answer stands |
| The gate or reading the params breaks | Refused, nothing happened | Can't occur | Can't occur |
| Deadline | Not running yet | Same as a panic. The work keeps its place until it ends, except an app's call, which stops | Can't occur |
| Caller leaves | The request goes on to its end, except an app's call, which stops | The same | No effect: an app's call has already stopped |
| Shutdown | No new request is read. One already read goes on | The work goes on until the process ends | No effect |

The process can end while work runs. Nobody is answered then: the
connection closes, and the client itself reports that it can't know. An ordinary
request that was still running may leave no record.

An ordinary request goes on without its caller because the socket keeps the task
that answers it. If that task were stopped before the handler started, the
request would end there with nothing happened.

## Rules the model holds

- `NoMeansNothingHappened`: "nothing happened" is said only when it is true, and
  it stays true.
- `ReadsAreNeverUnknown`: a method that changes nothing never answers `unknown`.
- `EntersOnlyWhenAllowed`: a handler starts only on a yes given to this request
  after it took its place. A sign-out just after that yes doesn't take it back.
- `OneEnd`: a request ends once, with one answer and one record, also when its
  caller is gone.
- `RecordIsTheAnswer`: the record says what the caller was told, also when the
  work ends just as the deadline passes.
- `RunningWorkHoldsItsPlace`, `PlacesComeBack` and `LaneIsBounded`: a lane bounds
  the work that runs, not the callers that wait, and no place is lost.
- `AppWorkStops`: an app's call ends with its answer and with its caller.

`PlacesComeBack` is about work that ended. Work that never ends keeps its place,
and its request is recorded as past its deadline.

`RefusalsAreTrue` is an assumption about each handler, not something the way in
can check: a handler that made its change and then says that nothing happened
breaks `NoMeansNothingHappened`. That is why a handler has a way to say that it
can't tell, and why every area tests its refusals.

The model has two requests and one place in their lane: a change beside a read,
and a change beside an app's call. Lanes don't share places, so more lanes add
nothing. A gateway that shuts down is one that admits nothing more. The model
does not cover the order of frames on the socket, or whether the deadline is ever
reached. It has no step for an ordinary caller that leaves, since nothing changes
then but who writes the record. The code's tests cover these.
