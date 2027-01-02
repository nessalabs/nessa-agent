# Feature: Methods that belong to one connection

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "use DDD to properly
seperate concers and build hexagoanl design and dependency inversions and such
so we can maximally test everything as well".

Some things a person does belong to the window they do it in. A terminal's
output goes to the window that shows it and to no other, and stops when that
window goes. The socket used to keep a field for each such feature, so a
new one meant editing the socket, and testing one meant opening a socket. Now
an area hears that a connection opened, keeps what it needs for it, and is
told when it ends. It is tested with a stand-in connection.

The [state page](../../../docs/state/services/gateway/connection-work.md) owns
how this moves and its TLA+ model. How one request is allowed and answered is
[One way into the gateway](gateway-call.md).

## Requirements

- **CONNWORK-001** [model]: What a request starts for its connection reaches that connection and no other, also when that connection ended first and another opened since.
  Model rules: connection-work#OnlyItsOwn
- **CONNWORK-002**: A connection's id is never given to another connection while the gateway runs.
  Required scenarios: ids-differ
- **CONNWORK-003** [model]: The events of one stream, such as one view's output, are written in the order they happened. The area always knows about an event it had to skip.
  Model rules: connection-work#InOrder, connection-work#NoneLostUnknown
- **CONNWORK-004** [model]: A slow connection makes the area wait. Nothing grows without a bound, on the area's side or on the socket's.
  Model rules: connection-work#Bounded
- **CONNWORK-005** [model]: Nothing is told to a connection after its end. When its last handler has ended too, the area keeps nothing for it. Until then, what a running handler started is not taken from it.
  Model rules: connection-work#NothingLeftBehind, connection-work#NothingAfterTheEnd, connection-work#HoldersKeepIt
- **CONNWORK-006**: The code lets go as the model does: at once when no handler holds what the area kept, and otherwise with the last handler. A handler that starts after the end finds nothing.
  Required scenarios: ends-idle, ends-while-handlers-hold, starts-after-the-end
- **CONNWORK-007**: An area that is told of a connection gets who it is for and its id. It never gets the session, so it can't decide anything from a sign-in that has since ended.
  Required scenarios: facts-only
- **CONNWORK-008**: Telling a connection that ended says so. Its end wakes an area that waits for room, and a handler that still runs doesn't keep the socket from closing.
  Required scenarios: told-after-the-end, ends-while-waiting-for-room, closes-while-a-handler-holds
- **CONNWORK-009**: Every area is told of every connection before its first request, and one area that breaks at the start or the end of a connection keeps neither the others nor the socket from theirs.
  Required scenarios: all-areas, one-breaks-at-the-start, one-breaks-at-the-end, the-id-it-heard-of
- **CONNWORK-010**: An area is told of every signed-in connection, a guest's too. What a guest may ask is decided for each request, so an area gives a guest nothing by keeping something for them.
  Required scenarios: a-guest-connects
- **CONNWORK-011**: What areas tell a connection never takes the room of its answers. At most two events wait to be written, however many areas tell it something and however fast.
  Required scenarios: events-leave-room-for-answers
- **CONNWORK-012**: A request that breaks while it is answered gets `internal_error`, which says whether it may have taken effect, and is counted as a failed run. The connection, its other requests and the next ones go on.
  Required scenarios: a-request-that-breaks
- **CONNWORK-013**: The one writer of a connection never waits for another service. What an answer needs from an issue service is read in the request's own task, one such read at a time for a connection, so a slow service holds back those answers and no other. Just before it is sent, the writer checks with the gateway's own stores, for no longer than one write may take, that the person may still see it, and holds that until it is written.
  Required scenarios: a-slow-issue-service

## Plan

- `crates/nessa-gateway-frame` gets `ConnectionId`, the ports `OnConnection`
  (an area hears of a connection and hands back what ends with it) and `Tell`
  (say one named event to one connection), and `PerConnection`, the one keeper
  of what an area holds for each connection.
- The socket implements `Tell` over its one queue and its one event numbering.
  The queue stays the socket's: how long it is, and what happens to a connection
  that never reads, are its decisions.
- Finding what is kept is one map lookup. Opening and ending cost one call for
  each area.
- An event may be written before the answer to the request that caused it, as
  today. A view's output is safe, because the client makes room for it before it
  asks. An area that needs the
  other order puts the news in its answer.
- The socket and the stand-in connection run the same tests
  (`testing::tell_contract`).
- All areas share the two places for events, so a connection's answers keep the rest
  of its queue. One area that tells much makes the others wait, and no answer.
- An area keeps one thing for each connection. Keeping a second replaces the
  first, and the first one's end leaves the second alone.
- Terminals moved first, then windows and live documents.

- `Caller::connection()` gives a handler its connection's id. The socket sets it.
  One `ConnectionIds` for each gateway gives them out, and the terminals' own
  counter goes.
- The socket's `Tell` holds its queue weakly and is told of the end before the
  guards are dropped, so neither an area nor a late handler keeps the writer
  alive.
- A client that asks for a list and hears of a newer one before the answer keeps
  the newer one.

## Adversarial review

One review before any code, ten findings. The model had one handler for each
connection, so it could not show one handler ending while another still held the
work; it has two now. It said that nothing is written after the end, which the
socket does while it closes. The plan did not say how a waiting area wakes, how a
handler learns its connection, or what an area that breaks at the end does.
