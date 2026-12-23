# Feature: The gateway's desk area

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "the goal is to maximally
cover this decrease our build times and blat raidus for any change use DDD to
properly seperate concers and build hexagoanl design and dependency inversions
and such so we can maximally test everything as well"
([issue 2634](https://github.com/nessalabs/nessa-agent/issues/2634)).

The desk area is a person's own desk in the gateway: their terminals, their
window, and what the gateway says of itself.
[One way into the gateway](gateway-call.md) owns how a request reaches an area,
[Work for a connection](connection-work.md) how an area tells a window something,
and [terminals](../../../docs/design/terminals.md) what a terminal does.

## Requirements

- **DESKAREA-001**: A gateway says it is busy while a chat runs, a background command runs, an app's call is under way, or a terminal is open, whoever started it.
  Required scenarios: each-kind-of-work
- **DESKAREA-002**: Closing the gateway closes it to new chats' work and to new terminals, both or neither, and only while nothing runs. It says which of the two happened, and what runs.
  Required scenarios: idle, a-chat-runs, a-terminal-runs, closed-twice
- **DESKAREA-003**: Closing and opening again happen one at a time. An opening asked for during a closing comes after it, so the gateway ends open.
  Required scenarios: opened-while-closing
- **DESKAREA-004**: The gateway names its tunnel and its relay only while it has them.
  Required scenarios: none, both
- **DESKAREA-005**: A window that is slow still hears that its terminal ended, after everything told before. A view that is shown again does not hear its old ending.
  Required scenarios: a-full-queue, shown-again, the-window-has-gone
- **DESKAREA-006**: A start that may have happened is not offered again: the person is shown their terminals. A program kept across restarts keeps its record then.
  Required scenarios: terminal-that-may-have-started-is-shown-not-started-again, the-record-stays
- **DESKAREA-007**: The switch that lets chats carry on after a usage limit answers with what the gateway kept. A refusal says whether the switch may have moved, and a gateway without chats does not offer it.
  Required scenarios: on, off, kept-otherwise, each-refusal
- **DESKAREA-008**: A preview is a ticket for one port of the worker a chat has attached, given only when an HTTP server that worker owns answers there. It carries connections only while a window holds it, and ends with the window, the worker, the person's permission or the gateway, whichever goes first, and its connections with it. A ticket nobody holds within 15 seconds ends. One worker has at most 12 previews, a gateway 32, and a preview 16 connections.
  Required scenarios: held, each-refusal, each-limit, each-ending, nobody-holds-it
- **DESKAREA-009**: What a window shows is kept while its connection is open and no longer, and a change asked of it goes to the connection that said the latest. A refused change says whether the window may have made it: once the window was sent the change, only its own answer is a no.
  Required scenarios: gone-with-its-connection, each-refusal, sent-and-not-answered, sent-and-gone, not-written-down-after

## Plan

`gateway_methods/work.rs` in `nessa-gateway-desk` owns the order: chats close
first and terminals second, and a terminal opened in between opens the chats again.
It is step `Drain` of the model on
[Put a persistent cloud gateway to sleep](../../../docs/state/services/gateway/cloud-box-sleep.md).
Chats are reached through the port `RunningChats`, and the gateway's own address
and uptime through `AboutThisGateway`. `nessa-server/src/composition/desk_area.rs`
answers both. The switch is asked of the port `AutoContinue`, which
`nessa-server/src/composition/auto_continue.rs` answers with the person's standing
of that moment; Cedar's own rule for it stays with the chats.

`previews/tickets.rs` owns the tickets and when one ends. It asks the
caller's `Standing`, which the gateway answers with every check a call goes through at
that moment, the browser sign-in included, and the ports `AttachedWorkers` for the chat's worker and `PreviewConnections` for a connection and whose process holds its
other end. The WebSocket that carries a preview is
`previews/http.rs`, which decides nothing.

`window_methods/` asks the port `PeoplesWindows`, which
`nessa-server/src/composition/windows.rs` answers from the chats. The words both
use (a window, an action, an answer) are `nessa-workspace-windows`, which does no I/O.
The order of a change (written down, sent, answered, written down again) stays with
the chats' `control_window`, whose sequence is in
[the window an agent shares](../../../docs/design/agent-window.md).

The gateway does not name this crate. `nessa-server` hands it the area's routes, what
the area does for a connection, and `/preview/{channel}`.

## Verification

- DESKAREA-001 to 004: `crates/nessa-gateway-desk/tests/gateway_methods.rs`. That
  only an administrator may close, open or count is asked of the real policy in
  `crates/nessa-gateway/src/product/socket.rs`.
- DESKAREA-007: `crates/nessa-gateway-desk/tests/auto_continue.rs`.
- DESKAREA-005: `crates/nessa-gateway-desk/src/terminal/view_queue.rs` and
  `a_window_with_no_room_still_hears_that_the_helper_ended`.
- DESKAREA-008: `crates/nessa-gateway-desk/tests/previews.rs` and
  `crates/nessa-gateway-desk/src/previews/connections/tests.rs`.
- DESKAREA-009: `crates/nessa-gateway-desk/tests/window_methods.rs`,
  `crates/nessa-conversation/tests/conversation/window_control.rs`, the tests in
  `crates/nessa-server/src/composition/windows.rs`, and
  `verification/eval/desktop/stories/window-control.ts`.
- DESKAREA-006: `verification/eval/desktop/stories/terminal-start-unsure.ts`, `say why a terminal did not open` in
  `src/desktop/workspace/adapters/gateway/terminal-gateway.test.ts`, and
  `a_kept_program_stays_kept_when_the_helper_went_away_as_it_started`.
