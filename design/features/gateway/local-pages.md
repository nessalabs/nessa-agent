# Feature: A page of the computer, seen from elsewhere

## User intent

Saurav, 2026-12-28, on the iPhone app: "i want full support for nessa app", and
that the phone "has all access". A dev server an agent started listens on the
computer only. From a phone, `localhost` is the phone, so the page it built could
not be looked at.

The primitive is one HTTP request made on the computer for somebody who may already
open a terminal there. Drawing the page is the caller's work.
[Previews](desk-area.md) forward whole connections from a chat's worker to a
desktop that listens for them. A phone has no such listener, and this carries no
connection.

## Requirements

- **LOCALPAGES-001**: A request goes to this computer only: 127.0.0.1, or ::1 when nothing answers there. The caller gives a port and a path, and no path makes it another computer.
  Required scenarios: a-page-answers, only-on-the-second-address, a-path-that-names-another-computer
- **LOCALPAGES-002**: No request reaches a port the gateway's own process listens on, on any address, one it opened while the connection was made included. A gateway that can't list its ports asks no page.
  Required scenarios: a-port-of-the-gateway, a-port-taken-while-connecting, own-ports-unknown, what-this-process-listens-on
- **LOCALPAGES-003**: A redirect is told and not followed. Headers that concern one connection are left out both ways, and the gateway sets the host and asks for an unpacked page.
  Required scenarios: a-redirect, headers-of-one-connection
- **LOCALPAGES-004**: Only who may open a terminal in the project may ask, and the check comes before the page is asked.
  Required scenarios: a-project-the-caller-may-not-use
- **LOCALPAGES-005**: A page is read up to 4 MiB and says when it was longer. A stream of events is told as an answer without a body. Nothing waits longer than 5 seconds for a connection and 25 for an answer.
  Required scenarios: a-body-that-is-too-long, a-stream-of-events
- **LOCALPAGES-006**: A refusal says whether the page may have heard the request. Once a connection stood, no failure says that nothing happened.
  Required scenarios: nothing-there, heard-and-not-answered
- **LOCALPAGES-007**: An answer that does not fit one message is read in parts by the connection that asked and no other. It goes when every part was read, after 30 seconds without a read, and with its connection.
  Required scenarios: in-parts, another-connection, a-long-page-whole-and-gone-after-a-restart
- **LOCALPAGES-008**: A connection has at most 8 answers under way or kept, and the gateway 32. Four more of a connection wait up to 5 seconds for a place and are then told the gateway is busy, and any further one is told at once, so a connection can always read what frees a place. A connection that ends leaves its places at once.
  Required scenarios: the-ninth-waits-and-is-told-the-gateway-is-busy, too-many-wait, a-connection-that-ends-leaves-its-places

## Plan

The crate `nessa-local-pages` asks a page. `request.rs` turns what was asked into a
request that can be sent, `answer.rs` cuts an answer into parts that fit one
message, and `kept.rs` owns the places and when an answer goes. They do no I/O.
`local_pages.rs` in `nessa-gateway-desk` answers the methods. It asks `TerminalPlaces`, the port that decides whether a caller may open a
terminal in a project, so there is one rule for both and Cedar keeps it. Pages are
reached through the port `LocalPages` and the gateway's ports through `OwnPorts`;
`infrastructure/` answers both. The ports are read from the process's open
sockets for each request, so a listener added later is covered without being named.

Each request is logged like the rest of the desk: who asked, with which credential
and request id, the project, the port, the method and the outcome. The path is left out, because
paths carry tokens.

Reading a part is one map lookup. Listing the ports is linear in the process's open
files.

On Windows the gateway's ports can't be listed yet, so the call answers
`unavailable` there.

## Verification

- LOCALPAGES-001 to 008: `crates/nessa-gateway-desk/tests/local_pages.rs`.
- LOCALPAGES-007 through the gateway: `verification/eval/desktop/stories/local-page-read-in-parts.ts`.
- Every size a message can have: `crates/nessa-local-pages/src/answer/tests.rs`.
- When an answer goes: `crates/nessa-local-pages/src/kept/tests.rs`.
