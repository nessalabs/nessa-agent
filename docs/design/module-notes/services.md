# Notes on the server's service modules

What the opening comments of these modules explained and no other page did. Each
section was moved here when the comments left the source (#1518); the code and its
tests are what holds.

## `crates/nessa-app-package/src/infrastructure/cedar/mod.rs`

Cedar behind `AppDesktopPolicyEvaluator`: what an installed app may do
on this computer.

```text
composition ──▶ CedarAppDesktopPolicy::new() ── strictly validates ──▶ schema.json + policies.cedar
caller ── DesktopFacts, DesktopAction ──▶ decide ── App entity + context ──▶ Authorizer ──▶ Allow | Deny
```

The app is one `NessaApp::App` entity whose attributes are the facts: what
its manifest asks (`asks`), what the grants file holds (`granted`) and the
digest it was written for (`grantedFor`, empty with no file). The digest
of the bytes that run is the context. The policies draw the conclusion;
every one carries an `@id`, and a bundle with one that does not is
refused. Any error, here or in Cedar, denies.


## `crates/nessa-app-package/src/infrastructure/server.rs`

Run a dynamic app's own server, the way its app host does.

```text
<launcher>/credential.json   written by Nessa when the app was installed
                             (owner only): the app's credential and
                             where its gateway is published
start_server
  write <launcher>/server/   the package's verified files,
                             node_modules/@nessa/client (Nessa's own build)
                             and a bootstrap that ends with the host
  pick a free loopback port and a token for this launch
  run node|bun <bootstrap>   NESSA_APP_* and NESSA_STAGE/DATA_DIR/INSTANCE
  wait until GET /.nessa-ready on the port answers sha256(token) in hex
  (or the server ends: its log says why). The token is never sent, so a
  program that took the port first cannot pass for the app's server.
drop RunningServer            closes its stdin, then kills what is left
```

The server signs in to Nessa with the app's own credential through
`@nessa/client`, which finds the gateway from its published endpoint, as
any Nessa client on this computer does, so a gateway restart on another
port does not strand it. What it may do there is what the owner approved
at install, and nothing of the owner's. On this computer it is an
ordinary program the owner chose to install: it runs as them.

The page reaches it only on 127.0.0.1, with the launch's token, which no
other page holds.

What a server must do: listen on `NESSA_APP_HOST`:`NESSA_APP_PORT`,
answer `GET /.nessa-ready` with sha256(`NESSA_APP_TOKEN`) in hex, and
refuse any other request without the `x-nessa-app-token` header. The
starter (`server-starter/main.mjs`) does all three.

## `crates/nessa-auth/src/application/mod.rs`

Connect external evidence to domain identity through injected dependencies.

```text
Input DTO ── mapping ── validated domain value (still not authority)

Evidence ── CredentialVerifier ── credential binding + proof expiry
                                     │
                                AccessReader
                                     │
                           credential + membership + revision
                                     │
                        AuthenticateSession + Clock + PolicyEvaluator
                                     │
                             AuthenticatedSession

Opaque session ID ── SessionVerifier ── credential binding
                                           │
                                   ResumeSession
                                           │
                        Cedar session entry + current AuthenticatedSession + snapshot
```

`dto` defines serialized input shapes; `mapping` validates their domain values.
`ports` defines the contracts implemented by local or hosted adapters. `session`
verifies credential evidence or opaque session proof before returning a context.
A credential identifier alone is never proof. Composition owns adapter selection
and lifetime; this module opens no socket or database.

`origin` validates the original retained issuance and its command identity;
readers expose it with current metadata under the existing access fence.
The session-entry policy consumes its cause without granting operations.
`revocation` binds the actual original revocation to that same current read;
`credential_journal` owns shared sequence/revision/correlation decoding.
Neither value reconstructs an actor or creates another history owner.

Authentication is not ongoing authorization. A gateway must apply current
policy to each action and handle expiry and revision invalidation. A DTO that
says “admin” is never permission to update a membership.

## `crates/nessa-auth/src/domain/mod.rs`

Identity, membership, and credential rules, independent of storage and transport.

Start with the identifiers, then build models from validated values. Constructors
enforce structural invariants; they do not verify a secret or grant authority.
Only application session assembly constructs an `AuthContext`.

```text
Principal ── Membership ── Organization
    │                         │
Credential ── Grant ── Resource
    │
Audience (the intended deployment)
```

- `identifiers`: opaque, bounded IDs and action names. No provider ID format.
- `models`: ownership, membership, lifetime, and revocation invariants.
- `auth_context`: stable identity selectors after application verification.
- `group`: an organization's group tree, its whole-tree rules and closure.
- `transition`: evidence of one lifecycle change (before, after, cause, initiator).
- `error`: validation failures without raw credential secrets.

This module imports neither serde nor application DTOs. Time values are Unix
seconds supplied by callers; domain objects never read a clock themselves.

## `crates/nessa-backup/src/infrastructure/cedar/mod.rs`

Who may write the deletion inventory, in Cedar. Composition builds
`CedarInventoryPolicy` once and injects it; nothing else names Cedar.

```text
composition ──▶ CedarInventoryPolicy::new()
                  loads and strictly validates schema.json + policies.cedar,
                  every policy carrying an @id
application ──▶ InventoryCapturePolicyEvaluator::evaluate(InventoryFacts)
                RestorePolicyEvaluator::evaluate(RestoreFacts)
                  evaluator.rs: kind ──▶ a Principal entity
                  cause ──▶ context
                  record or capture ──▶ the action
                  ──▶ Cedar Authorizer ──▶ Allow, with the @ids that
                  allowed it | Deny: Forbidden by @ids, or NotPermitted
                  ──▶ an error on any step: logged, Deny Unavailable
```

Arrows are construction and calls. Cedar sees the principal's kind and
why the write was asked. It does not see a verdict Rust already reached.
A bundle that does not validate fails construction; an entity, a request,
or an evaluation that errors is logged and denies.

## `crates/nessa-backup/src/infrastructure/decision_audit.rs`

The inventory policy decisions, stored before the log is read.

One JSON line per decision, in `backup/inventory-decisions.jsonl`. The
line names who asked, why, which action, the allow or deny, and the Cedar
policy ids. It does not name a person: a gateway capture has no human
principal. `observedAtMs` is this adapter's clock as it builds the line,
not the time the fence committed.

The whole file is replaced from a private temporary file, and the file and
its directory are synced, before the record is acknowledged. A directory
sync that fails after the rename restores the previous bytes. A line that
is not the next `inventory-decision-N`, or a file that does not end on a
complete line, is refused and left as it is.

Publication shares the inventory's directory lock so temporary cleanup
cannot remove the other publisher's replacement or rollback copy
(`a_decision_write_waits_for_inventory_rollback`).

The decision and the deletion log are two files. A crash after this sync
and before the log sync leaves an allow whose fences are not in the log
yet. The next capture stores another decision and reconciles.

## `crates/nessa-device-pairing/src/application/mod.rs`

Owner commands, activation, cleanup and device status, answered by the Auth
pairing owners and the canonical receiver authority.

```text
owner (create, pending, status, decide) --> Auth AuthorizePairing + PairingStore
activation (approve)  --> owner + PairingStore stage/publish + receivers (pair, current)
cleanup (ended stage) --> PairingStore stage lease + receivers (lookup, fence)
read_status (device status) --> Auth PairingStore + live TLS proof + receivers (holding)
recurrence            <-- activation, cleanup (whether a failure will recur)
linking (on / off)    --> NativeLinking: config.json, then the gateway starts again; LinkingAudit
tunnel (on / off)     --> NativeLinking: the same, for `native.tunnel` and its token file
announcement          --> LinkingAnnouncer: the gateway found on the local network while it listens there
nessa_protocol::pairing::DevicePairingStatus <-- read_status (projection it returns)
```
Arrows point from a use case to the owner it asks. Auth decides every
enrollment transition; `receivers` is the port to the receiver authority.

## `crates/nessa-device-pairing/src/infrastructure/announcer_macos.rs`

The local-network announcement on macOS, made by the system's Bonjour
responder (`mDNSResponder`) through `dns_sd`.

The gateway runs as a background launch agent, and macOS's Local Network
privacy silently drops multicast a process sends on its own sockets unless
that exact signed binary was allowed; a background process cannot ask. A
registration handed to the system responder is sent by the responder, so
it reaches the network with no permission and no prompt.

The service carries the same type and TXT as `super::MulticastAnnouncer`'s.
The name is the computer's own (the responder picks it, and renames on a
clash), and the host is the machine's `.local` name, which the responder
owns. A listener on an unspecified address is announced on every
interface; one named address is announced on its interface only. The
registration ends when its reference is deallocated.

## `crates/nessa-device-pairing/src/infrastructure/tls_stream.rs`

A native TLS connection as an async byte stream, once its blocking phase
is over: the protected product session (`super::protected`) frames on
it, read and written by either end.

```text
tokio socket <--ciphertext--> BufferedIo <--> NativeTransport (TLS, proof)
                                                 <--bytes--> AsyncRead + AsyncWrite
```
Arrows are byte flow. The TLS state never touches the socket: the socket
is moved out of the blocking stream (`DeadlineStream::take_socket`) and
polled here, and TLS reads and writes in-memory ciphertext. This type
frames nothing and grants nothing: framing is its consumer's, and who the
peer is, and what it may do, is decided above it.

Reading never polls the socket's write side, and writing never its read
side, so a reader and a writer split from one stream keep a waker each
(`reading_never_takes_the_writers_wakeup`). Ciphertext TLS produces while
reading (an alert, a key-update reply) waits in the buffer for the next
write. When the stream is dropped, whatever is still buffered gets one
nonblocking attempt to reach the socket, so a fatal alert TLS raised while
reading is sent rather than replaced by a bare close
(`a_fatal_alert_is_sent_before_the_close`). Once its connection owner
wakes it for shutdown, or `TlsCloser::close` ends it from outside, a
waiting reader is woken at once and every later read is refused. A close
from outside also wakes a writer parked on a full socket, and a closed
stream refuses every write and flush, so neither half outlives the
connection waiting on a peer that stopped reading
(`closing_wakes_a_writer_parked_on_a_full_socket`).

## `crates/nessa-gateway-desk/src/terminal/program_status.rs`

OSC 7501 (Program Status Protocol, rev 0.4) parser, record store, and
streaming VT scanner for terminal output.

A terminal program reports its state in-band over the PTY:
`ESC ] 7501 ; state=<state>[:<key>=<value>]... ST`
where `ST` is `ESC \` or `BEL`.

Feature detection: `ESC ] 7501 ; ? ST` is answered with
`ESC ] 7501 ; ?:states=idle,working,done,blocked,error:kinds=permission,question,auth ESC \`.

Record lifetime (rev 0.4):
- `working` and `blocked` drop on process exit or `OSC 133;A` (shell prompt,
  excluding `redraw=0` prompt redraws).
- `done`, `error`, and `idle` survive process exit and `OSC 133;A` until replaced or cleared.
- `RIS` (`ESC c`) clears every record; `DECSTR` and alt-screen switches clear nothing.
- Up to 256 records are retained per terminal with LRU eviction.

The same scan hands OSC 7577 (program resume) bodies on, unchecked, in
`ScanOutput::resume_reports`; `resume_tracker` decides what they mean.

When no OSC 7501 records are active, OSC 0 / OSC 2 window titles are also
inspected solely to recognize Claude Code or Codex while open.

## `crates/nessa-gateway-desk/src/terminal/resume_report.rs`

OSC 7577 (Program Resume Protocol, rev 0.5): one report a program sends
to say how to start it again after the terminal restarts.

`ESC ] 7577 ; pid=<pid>:time=<secs>:argv=<b64>,<b64>…[:cwd=<b64>]:mac=<hex> ST`,
or `clear=1` in place of `argv`. `mac` is the SHA-256 of the body before
`:mac=`, then `:`, then the terminal's token (`OSC7577_TOKEN`, which only
the terminal's first process was given). The checks run in the spec's
order, and each failure has the spec's outcome:

- **Ignored** (changes nothing): a missing, malformed or wrong `mac`, a
  missing or bad `time`, or a `time` more than `TIME_WINDOW_SECS` from
  the gateway's clock. Text a program merely printed (`cat`, a log tail,
  ssh output) never carries the token, so it lands here.
- **Rejected** (forgets the owner's record): a report that passed `mac`
  and `time` but breaks any other rule — a repeated key, a bad pid, both
  or neither of `argv` and `clear`, a relative path, a control character,
  or a `need` naming a key this terminal does not implement.
- **Accepted**: the report becomes the terminal's record.

## `crates/nessa-peer-gateways/src/application/mod.rs`

What the owner's peer commands change, as evidence: the records they hand
to an injected audit port before they answer. Serialization, record
identity and observation time belong to the adapter that keeps them.

Every call of a command writes an intent before anything else, even before
it checks whether it may run, and an outcome on every way it can end,
correlated by one operation id. No intent, no effect: a command whose
intent cannot be kept changes nothing. An outcome that cannot be kept
turns the answer into a refusal, while the effect it describes stays.

The poller changes what this gateway holds of a peer on its own, with no
owner asking: it saves a credential, marks an ended enrollment, empties a
cache, or drops the conversations a peer stopped granting. Each change is
handed over as one record right after it is made, while the poller still
holds the owner's commands' turn, naming the system as its initiator; the
poller waits for it to be kept only after it gives the turn back. A
record that cannot be kept is logged and the change stands: cleanup is
never held back for its evidence.

## `crates/nessa-protocol/src/build_update.rs`

How a paired environment that speaks another lease protocol gets its
gateway's build: frames that never change, so an environment of any
protocol and a gateway of any other still understand each other here.

```text
environment ── Hello{protocol: P'} ──▶ gateway (P' ≠ P)
  gateway ── VersionRefused{protocol: P} ──▶ environment; the connection ends
environment: may this gateway update this build? (its own policy) ──▶ no: stays as it is
environment dials again ── UpdateWanted{os, arch, libc} ──▶ gateway  (first frame, no Hello)
  gateway has no build for that platform ── UpdateRefused{reason} ──▶ environment
  otherwise ── Update{digest, size, protocol: P} ──▶ environment
            ── UpdatePart{data} … ──▶ environment   (the bytes, in order, base64)
            ── UpdateEnd ──▶ environment; the connection ends
environment: SHA-256 is digest, size is size, and the copy itself says P?
  ──▶ kept by its digest, and run in place of this build
```

Arrows are frames, in the order they are sent. Unlike the lease frames
(`lease`), which change with every protocol and are checked against the
protocol's fingerprint, these are read the same by every build: a gateway
refuses an environment it cannot speak to, and the environment learns
from the refusal itself which build to fetch. So nothing here may change
shape: a field may never be renamed, removed or given another meaning,
and a reader ignores fields it does not know
(`every_frame_keeps_its_shape`). A new kind of frame is ignored by an
older reader, which then ends the exchange as it would for nonsense.

The gateway decides nothing about whether an environment takes its build:
the environment's owner does, through that environment's own policy. The
gateway sends only its own build, or a release build of the same sources
it pins, and the environment checks every byte before it runs any.

## `crates/nessa-protocol/src/lib.rs`

The contract between the Nessa gateway and its clients.

Everything here is what both ends of a gateway connection need to agree on,
and nothing that only one end does. The gateway (`nessa-server`) depends on
this crate, and so will a device client; this crate depends on neither.

```text
nessa-server ──▶ nessa-protocol ◀── device client
```
Arrows are compile-time dependencies.

- `protocol`: wire frames and the payloads generated from the protocol schemas.
- `pairing`: native pairing framing, envelope codec, enrollment channel and socket.
- `lease`: the lease frames a gateway and an environment (`nessa env serve`) exchange.
- `build_update`: the frames, never changed, that bring a paired environment its gateway's build.
- `clock`: the monotonic clock port the pairing socket's deadlines read.
- `relay`: the preamble a gateway and a reader speak to a relay before it joins them.
- `sandbox_runner`: the frames an org sandbox's runner and the leader exchange.

Admission rule: no process state and no runtime of its own. `pairing::socket`
is the one deliberate exception, blocking std socket mechanics both ends
need; `tokio` is taken with `rt` only, for the one shared worker-fault mapping.

## `crates/nessa-protocol/src/pairing/mod.rs`

Native pairing as both ends of the connection speak it: length-prefixed
framing, the enrollment envelope codec, the enrollment channel over Auth's
TLS transport, the protected product frame bounds, and the
deadline-and-wake socket a connection runs on.

```text
enrollment_channel --> wire (envelope codec) --> status (what a status reply says)
                   --> frames (length-prefixed framing)
                   --> Auth NativeTransport
socket (deadline_stream --> wake, Clock; worker)
limits --> protocol / product bounds
```
Arrows are compile-time dependencies. The gateway's connection worker and
the device's enrollment client both run on `socket` and `enrollment_channel`;
neither end keeps a copy. Framing offsets are IO progress, not enrollment
state, and nothing here decides enrollment: Auth owns every phase.

## `crates/nessa-workspace-windows/src/window.rs`

What one desktop window shows: its arrangement, which side columns are
drawn, what fills its content region, the focused chat's right panel, and
its panes, left to right and
each column top to bottom. The window is the one authority for this; the
gateway keeps the latest the window published (`WorkspaceWindows`) so the
person's agents can read the space they share with the person.

```text
WorkspaceWindow ─▶ arrangement, sidebar, sessionList, showing, panel
      ├─panel─▶ open?, tabs ─▶ [ WidgetRef ], front (one of tabs, or none)
      └─columns─▶ [ WindowColumn { width%, panes ─▶ [ WindowPane { height%, focused, content } ] } ]
                                                  content ─▶ Conversation(id) | Draft | Widget(ref)
```

A window names conversations by id only. Their titles and agents are the
gateway's to say, read when an agent asks, so a stale title can never be
published here. A pane's place is said in words a person uses ("left",
"top right") by `WorkspaceWindow::places`, one rule for every reader.
