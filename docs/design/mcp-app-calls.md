# An MCP App's calls, held to policy and audited

An MCP App ([ADR 344](../adr/done/344-mcp-ui.md)) reaches its own server
through the gateway: `mcp.callTool` and `mcp.readResource`, on the
conversation's own session of that server
([one connection per harness session](mcp-connections.md)). Its host releases
one mount of it with `mcp.releaseApp`. It may also speak in its
conversation: write the person's next message and give the model context
(#390, "An app in its conversation" below). The wire contract is
[protocol/README.md](../../protocol/README.md#an-mcp-apps-calls); this is what
the gateway does with it (#348, part b).

## What is built

- **Policy** (`conversation::application::AppCallPolicyEvaluator`, answered
  by Cedar in `nessa_conversation_stores::infrastructure::tool_policy::cedar`'s
  `apps.cedar`): an app reaches only its own server, and calls only that
  server's tools visible to apps. The rest is pure rules
  (`mcp_servers::domain::app_call`) over what the conversation's view says of
  the app and what its server's session listed: whether it is an app at all,
  whether the tool was listed, the arguments' size, and whether a destructive
  tool waits for a review.
- **The flow** (`conversation::application::service::tools::app_calls`): policy,
  then a review for a destructive tool, then the call, each step audited
  before its effect is reported. Each call runs on a task of its own, holding
  one of the gateway's 32 slots until that task ends.
- **Always allow this app** (`nessa_conversation_stores::infrastructure::trusted_apps`):
  a message review's `nessa.remember.allow` keeps the app's server in
  `trusted-apps.json`, and its later messages go unasked. Settings › Privacy &
  Permissions › Access lists them (`apps.trusted`) and revokes one
  (`apps.untrust`, written before it answers); a revoked app's next message is
  reviewed again. Both need `credential.manage`, as trust is gateway-wide.
  Each revoke is recorded in `conversations/audit/settings` as the caller's,
  before it changes anything and once it has; a revoke that cannot be
  recorded is refused, or answers a failure once applied.
- **Reviews** (`conversation::application::app_reviews`): gateway-owned,
  shown in the conversation's `permissions` beside the agent's with
  `origin: {kind: "app", server, tool}`, and answered through
  `conversation.answer` and `conversation.cancel`.
- **Audit** (`nessa_conversation_stores::infrastructure::mcp_app_audit`): one durable
  record per step, keyed by a call id the gateway mints. What outlives the
  command that caused it is written by a recorder of its own, stopped after
  the conversations: a ticket's unredeemed end (`audit_ticket_ends`), and a
  held context's drop (`nessa_conversation_stores::infrastructure::context_drops`,
  #390).
- **Resource tickets** (`mcp_servers::infrastructure::resource_tickets`) and
  `GET /mcp-resources` (`mcp_servers::entrypoint::http`).
- **The socket's app lane** (`product::socket`): 4 calls per socket —
  `mcp.callTool`, `mcp.readResource`, `mcp.sendMessage` and
  `mcp.updateModelContext` — at most 3 of them from one mount, and
  `mcp.releaseApp` on the control lane.
- **An app's messages and model context** (#390): the same flow and state,
  [below](#an-app-in-its-conversation-the-gateway-390).
- **The client** (`packages/nessa-client`, `client.mcpApps`).
- **The desktop** (`src/desktop/widgets/app/`): the `ui/*` bridge, the
  server and conversation ports over `client.calls.plugins`, a page's bytes
  over `client.files`, and the review and
  the label in the transcript (#390,
  [below](#an-app-in-its-conversation-the-desktop-390)).

## Who the app is

The app is the tool call whose UI it is (`executionId`, `toolId`), in the
conversation the authenticated caller names, and the host's own `instanceId`
for one mount of it. It is not authenticated beyond the caller's credential:
every step is recorded as the app's, on behalf of that caller. A session token
a stand-in presents is never taken as naming a conversation.

## Who ends what

Each step is recorded with who took it:

| Who | Initiator |
| --- | --- |
| the app | the app, on behalf of the caller of `mcp.callTool`, `mcp.readResource`, `mcp.sendMessage` or `mcp.updateModelContext` |
| the person who answered a review | that person, with their request |
| the caller of `mcp.releaseApp` | that caller, with their request |
| the person who closed or deleted the conversation | that person, with their request |
| a deadline, an automatic stop, the recovery of an approval-mode change that could not be applied, the gateway stopping | the system |
| a refusal or failure because the mount was released, or the opening ended, before the call was admitted, sent or held | the system: the release or the end was another command, recorded as its caller's when it ended anything |
| a submission's own task failing, and the contexts a refused message took going nowhere (`not_sent`) | the system |

## A conversation's apps

Each conversation's apps have one state, kept by the service for as long as
the gateway runs and the conversation is not deleted — not by its live
agent, so it is there before an opening finishes and after a close. Under
its one lock it holds the open reviews, the mounts released, and the
conversation's openings: each opening of its agent is a new epoch, and its
end ends that epoch.

- Every app call takes the epoch of the opening it resolved. It is admitted,
  a review opens for it, and a ticket is issued for it only under the lock,
  and only while that epoch is the current one and not ended, and its mount
  is not released.
- Releasing a mount takes the lock, marks it released for the life of the
  conversation's state — across a close and a reopening — and lets go of its
  reviews and tickets. A release that comes before the conversation is open
  is kept all the same.
- Ending an opening takes the lock, ends that epoch, and lets go of every
  review and ticket.

An app call keeps only its conversation's apps and the epoch of the opening
it was admitted in — never the live agent, so a call that runs a minute
holds neither the conversation's history nor its reopening or deletion. It
is checked once more just before it is handed to the session: a release or
end that lands before that last check stops it — it is not sent, to that
opening's session or a later one's. One that lands after it finds the call
sent, as it finds any call already sent: the check and the send are not one
step, and between them the call may wait for room in the session's queue,
which the agent's own calls share, so that window is as long as that wait.
The session was chosen before it, so the call never reaches a later
opening's session. Its `Admitted` is
on record before the last check, so the evidence of a release can come
between them.

So nothing is admitted, opened or issued for a mount or an opening once it
has ended, whatever the interleaving, and nothing is sent once its last
check finds it ended. A deleted conversation's apps are kept as that —
deleted, ended, and holding nothing — once its agent's stop has been
tried, so a release or an opening racing the delete finds them deleted and
cannot build them afresh. A
conversation remembers its last 1024 released mounts. A mount released
longer ago than that is forgotten: a host gives each mount a fresh
`instanceId` and never asks in a released one's name, so only a host that
does can open work for it again. An opening whose close was asked for and
failed is ended for its apps all the same: they take no more work until it
is opened again.

## States

### A tool call

| State | Event | Next | Effect, and what is recorded |
| --- | --- | --- | --- |
| — | 32 calls already running on the gateway | — | `temporarily_unavailable`; nothing recorded, nothing asked |
| — | this mount already holds 3 of its socket's 4 app slots | — | `temporarily_unavailable`; nothing recorded |
| — | the app is no MCP tool call with a UI in this conversation | — | `Refused(mcp_app_unknown)` |
| — | another server than the app's | — | `Refused(mcp_server_mismatch)` |
| — | no open session of that server | — | `Refused(mcp_session_unavailable)` |
| — | its mount released, or the opening it resolved ended (checked after the rows above) | — | `Refused(mcp_cancelled)`, by the system |
| — | the tool is not listed, or its `visibility` excludes `app` | — | `Refused(mcp_tool_not_for_app)` |
| — | the call policy could not be evaluated | — | `Refused(mcp_server_mismatch)` when asking about the server, `Refused(mcp_tool_not_for_app)` when asking about the tool; logged at error. The bundle is validated at startup, so this is not expected |
| — | arguments past 32 KiB | — | `Refused(mcp_request_too_large)` |
| — | arguments that are not one JSON object | — | `Refused(invalid_request)` |
| — | admitted, not destructive | Sending | `Admitted`; the arguments sent as parsed |
| — | a request the schema refuses — a name, identity or URI past its bound, a malformed reference | — | `invalid_request`, before the service; nothing recorded, as nothing names a call |
| — | admitted, destructive (`readOnlyHint` not true and `destructiveHint` not false) | Waiting | `ApprovalRequested`, then the review is shown, its arguments the canonical encoding of what will be sent |
| — | admitted, destructive, its review past 16 000 bytes encoded | — | `Refused(mcp_request_too_large)`; no review |
| — | admitted, destructive, the open app reviews already hold 16 000 bytes, or 16 reviews | — | `Withdrawn(RequestCancelled)` by the system; `temporarily_unavailable` |
| — | admitted, destructive, its mount released or its opening ended meanwhile | — | `Withdrawn(AppTornDown)` or `Withdrawn(ConversationEnded)`, by the system; `mcp_cancelled` |
| Waiting | the person allows | Checking | `Approved`, by that person and their request |
| Waiting | the person denies, or cancels the review | — | `Denied`, by that person; `mcp_approval_denied` |
| Waiting | `x-mcpAppCallTiming.reviewDeadlineMs` with no answer | — | `Expired`, by the system; `mcp_approval_expired` |
| Waiting | the caller goes (its socket closes) | — | `Withdrawn(RequestCancelled)`, by the app; `mcp_cancelled` |
| Waiting | `mcp.releaseApp` for its mount | — | `Withdrawn(AppTornDown)`, by the releaser; `mcp_cancelled` |
| Waiting | the conversation is closed or deleted | — | `Withdrawn(ConversationEnded)`, by that person; `mcp_cancelled` |
| Waiting | the conversation's agent is stopped otherwise — by the desktop, or to recover an approval-mode change that could not be applied — or the gateway stops | — | `Withdrawn(ConversationEnded)`, by the system; `mcp_cancelled` |
| Waiting | an answer and the deadline at once | — | whichever ended the review first; an answer is never lost to the expiry |
| Checking | the tool is still listed, for apps, and as destructive as it was | Sending | — |
| Checking | its mount released or its opening ended since it was admitted, before its last check | — | `Refused(mcp_cancelled)`, by the system; nothing sent |
| Sending, before its last check (not destructive) | its mount released or its opening ended since it was admitted | — | `Refused(mcp_cancelled)`, by the system; nothing sent |
| Sending, past its last check | its mount released or its opening ended | Sending | nothing of it ended: it may still reach the server, and its own `Completed` is recorded |
| Checking | it is not | — | `Refused(mcp_tool_not_for_app)`; nothing sent |
| Sending | the session cannot take another request now; nothing is sent | — | `Refused(temporarily_unavailable)` |
| Sending | the server answers within 56 KiB, measured as the JSON string the wire carries | — | `Completed(Answered{isError, bytes})`; the answer, re-encoded |
| Sending | past 56 KiB so measured | — | `Completed(Failed(mcp_result_too_large))` |
| Sending | a JSON-RPC error | — | `Completed(Failed(mcp_remote_error))`; its code, if within ±(2^53−1), and message as details |
| Sending | an answer that is no MCP answer | — | `Completed(Failed(mcp_remote_error))`, no details |
| Sending | no answer within `x-mcpAppCallTiming.callTimeoutMs` | — | `Completed(Failed(mcp_timed_out))` |
| Sending | the session ends | — | `Completed(Failed(mcp_session_unavailable))` |
| Sending | the caller goes | Sending | the call finishes on its own task and is recorded; the answer goes nowhere |
| any but Sending | a record cannot be written | — | `audit_unavailable`; the step it would have recorded is not taken |
| Sending | `Completed` cannot be written | — | `audit_unavailable`: the call was made, and its answer is withheld |

### A review

Its answer: `conversation.answer` with `allow` or `deny`, or
`conversation.cancel` (a denial). An answer to a review that has ended, or
with an option it did not offer, or naming another execution, is
`stale_permission` and changes nothing. An identity that names no open app
review is the agent's to answer, so an agent's review is never mistaken for
an app's, whatever it is named. An approval-mode change that is applied
leaves the conversation's apps as they are: the mode is trust in the agent,
not in an app.

An app review is shown only in a view whose transcript is confirmed
complete: the client refuses a view of unconfirmed history that offers any
control. The agent's own reviews and questions come first, exactly as the
view shows them with no app review open: an app's server must not be able to
hide or displace them. The oldest app reviews that fit beside them are shown,
at most 16 000 bytes together, room made out of the view's transcript, tool
calls and queue. From the first that does not fit on, they wait unseen and
expire if nobody answers them. The view says so where that notice fits beside
the agent's own and the view says nothing more specific of its own; the
notice's room, too, comes out of the transcript, tool calls and queue. The
view's revision, an opaque token, is replaced by a digest of it, of every app
review open, shown or not, and of how many are shown, no longer than the
revision it replaces: the same on every read of the same state, and changed by
any change in which are open or shown.

### A resource read

| Event | Effect, and what is recorded |
| --- | --- |
| refused as a tool call is (app, server, mount released, opening ended) | the same codes |
| a URI that is no `ui://` resource, or past 2048 bytes | `Refused(invalid_request)` |
| admitted | `Admitted`; the resource read |
| admitted, its mount released or its opening ended before its last check | `Refused(mcp_cancelled)`, by the system; nothing read |
| no open session, or it ends | `Completed(Failed(mcp_session_unavailable))` |
| read, and not an app's HTML | `Completed(Failed(mcp_app_unknown))` |
| no answer within `x-mcpAppCallTiming.readTimeoutMs` | `Completed(Failed(mcp_timed_out))` |
| the session cannot take another request now; nothing is sent | `Refused(temporarily_unavailable)` |
| read, its mount released or its opening ended meanwhile | `Completed(Failed(mcp_cancelled))`, by the system; nothing held |
| read, its URI, CSP and domain past 48 KiB encoded, more than a response carries beside them | `Completed(Failed(mcp_result_too_large))`; nothing held |
| read, no room to hold it: 16 MiB or 64 tickets per conversation | `Completed(Failed(temporarily_unavailable))` |
| read and held, pending | `Completed(Answered)`, then `TicketIssued{digest, size, sha256}`, then the ticket is made redeemable and answered |
| either record cannot be written | the pending ticket is discarded, unreported; `audit_unavailable` |
| released between `TicketIssued` and being made redeemable | `TicketEnded` with that cause and initiator; `mcp_cancelled` |

### A ticket

A ticket is pending from its issue until `TicketIssued` is on record: it
cannot be redeemed, and if it is let go meanwhile its end is not reported by
the store but by the read that issued it, after its issue — how and by whom
it ended, kept until the read asks, however long its records took. So no
ticket's end is ever on record before its issue. Its lifetime (`expiresInMs`) runs from its issue,
so the host has at most that long. An issuer that panics between holding its
ticket and recording its issue leaves its pending end kept until the
gateway stops; nothing reports it.

| Event | Effect, and what is recorded |
| --- | --- |
| `GET /mcp-resources` with it, within its lifetime (`expiresInMs`) of its issue | `TicketRedeemed`, by the app, recorded before the bytes are served |
| redeemed, and that cannot be recorded | `503`, nothing served, the ticket spent |
| redeemed again, expired, released, pending, never issued | the same empty `404` |
| its lifetime passes | `TicketEnded(Expired)`, by the system |
| its mount released | `TicketEnded(AppReleased)`, by the releaser |
| its conversation closed or deleted | `TicketEnded(ConversationEnded)`, by that person |
| its conversation's agent stopped otherwise, or the gateway stops | `TicketEnded(ConversationEnded)`, by the system |

### The gateway stopping

1. Every live conversation's apps are ended first, by the system: reviews
   withdrawn, tickets released.
2. The agents are stopped.
3. The gateway waits up to 10 s for every app call's task to end, so each
   records its last step.
4. The ticket ends are recorded before the ticket recorder stops, for up to
   10 s.

Anything still running after that is logged as such.

## An app in its conversation (#390)

An app may write the person's next message (MCP Apps' `ui/message`) and give
the model context (`ui/update-model-context`). #390 lands in four pull
requests: the SDK, then the gateway and protocol (with the client's view
agreement), then the client's API, then the desktop. This section is the
SDK's part: the values, how they are saved and sent, and which apps a
message may name. The gateway's part is
["An app in its conversation: the gateway"](#an-app-in-its-conversation-the-gateway-390)
below, the client's
["An app in its conversation: the client"](#an-app-in-its-conversation-the-client-390),
and the desktop's
["An app in its conversation: the desktop"](#an-app-in-its-conversation-the-desktop-390).

**Decisions.**

- **Who wrote it is part of the message.** `UserMessage` carries its
  `MessageSender`: the person, or an app (`McpAppSource`: the execution and
  tool call that drew it, and the MCP server and tool that call was to). A
  message is the person's until said otherwise. The sender is part of the
  message's equality, so a retry under a saved message's execution ID that
  changed it is another message under a used ID, and nothing of it is
  saved or sent: `invoke` refuses any ID a saved invocation holds
  (`InvalidInput`, "execution ID already belongs to a saved invocation"),
  and `enqueue`, `enqueue_steering` and `steer` return `SubmissionConflict`.
  The saved message keeps its writer.
- **What an app gave the model goes with a message, not in it.**
  `AppModelContext` is one app's context: its text, its structured content
  (the JSON text of one object), or both, and the identity of the host's
  update that gave it (`update_id`), so a host can join the turn that
  carried a context to its own record of the update. Neither part is no
  context (`Ok(None)`); an empty text is none. A message carries at most 4.
- **Bounds.** A context: 8 KiB of text and structured JSON together
  (`AppModelContext::MAX_BYTES`), so a turn carries at most 32 KiB of app
  context (`UserMessage::MAX_APP_MODEL_CONTEXTS`). An app's tool call
  identity and an update identity are bounded as an execution's is.
- **How it reaches the agent.** Claude, Codex and OpenCode are all ACP
  harnesses; each is given one leading `text` block: a fixed preamble, then
  the contexts as one JSON array of `{server, tool, toolCallId, text?,
  structuredContent?}` (`prompt_content.rs`). A text block is the one kind
  every ACP agent takes, and JSON encoding means nothing an app writes can
  end the block or pass for another app's entry. The structured content is
  sent exactly as held: `AppModelContext` (`is_json`) is the one judge of
  "one JSON object", and nothing parses it again. The block counts against
  the frame like the rest of the prompt. Who wrote the message is not told
  to the agent here; the message's text follows as the person's turn says it.
- **Saved with the invocation.** `InputAccepted`'s metadata gains
  `user_app` (`null` for the person) and `user_app_model_context` (empty
  when none), both required. Each part is rebuilt through the domain on
  read, so a value the domain refuses is `Corrupt`, not a message the agent
  is handed.
- **Records saved before this (#437).** A record with the current
  `schemaVersion` but missing either app field is `Corrupt` when its
  conversation is restored, and a record with no `schemaVersion` (including
  one saved before #390) or with an earlier `schemaVersion` is `AnotherVersion`. The version marker and a typed "another version" refusal for
  session record streams (ADR 202 rule 1) are #437's, not this slice's.
- **When a context is done with.** The SDK gives its caller one fact:
  admission returns only once the turn's `InputAccepted` is saved. The rule
  the coordinator settled on #390 is that a host lets a context go once the
  turn carrying it is admitted and persisted; a turn that then fails loses
  that context, and the app may send it again. The SDK keeps nothing about
  contexts beyond the message that carried them.

### The app a message names

Every app a message names — its writer, and the giver of each context it
carries — is an MCP tool call recorded earlier in the session: the tool call
`tool_id` of an earlier turn `execution_id`, observed with an MCP identity
whose server and tool are the app's. The app names that identity as the
session observed it, in the harness's spelling (`rows_get` for a call
Claude's harness made to the listed `rows.get`): it is the one fact the
session holds about the call, and it is compared exactly, so the listed
spelling of a renamed call is `DifferentMcpTool`. A host that resolves an
app from a transcript carries the observed spelling. The SDK session owns
the rule (`sessions::app_sources`). It is asked at admission, under the
session's evidence lock, against the turns already saved (`begin_record`,
which every immediate, queued and steered submission goes through); and of
every restored snapshot (`validation::continuation`) and replayed record log
(`InputAccepted` in `records`), against the turns before the message,
through each earlier turn's index of its MCP tool calls. That index is
built as its observations are validated and taken back with a unit that
fails, so a long history is not scanned once per app. A turn's own tool
calls come after its message, so an app of the message's own turn is this
rule's case too. A per-record decode cannot see the history and does not
ask it. Refused, it is the typed `AgentError::UnknownApp(UnknownApp)`, kept
as itself in a saved error; on restoration, `StorageError::Corrupt`.

| # | State | Event | Next | Effect |
| --- | --- | --- | --- | --- |
| A1 | an earlier turn's tool call observed as MCP `server/tool` | a message from that app, or carrying its context | admitted | as any message |
| A1b | a running turn whose tool call was observed as MCP `server/tool` | a message from that app is steered into that turn | injected | as any steered message |
| A1c | a message steered natively into running turn `T2`, with offset `k` | it names an earlier turn `T1`'s call, observed at any index of `T1` | admitted | the offset bounds only `T2`'s calls, on all three paths |
| A2 | — | an app naming a turn the session has no record of | — | `UnknownApp(NoMcpToolCall)`; nothing saved, queued or sent, at every entry |
| A3 | the turn recorded, no such tool call in it | as A2 | — | `UnknownApp(NoMcpToolCall)` |
| A4 | the tool call recorded, with no MCP identity | as A2 | — | `UnknownApp(NoMcpToolCall)` |
| A5 | the tool call recorded as MCP `server/tool` | an app naming another server, or another tool | — | `UnknownApp(DifferentMcpTool)` |
| A6 | — | an app naming the message's own turn | — | `UnknownApp(NoMcpToolCall)` |
| A7 | a recorded writer | one carried context's app not recorded | — | refused as A2–A5; not admitted |
| A8 | a restored snapshot, built-in or custom storage | an invocation naming an app not recorded before it. That means none, another server or tool, its own turn, a later turn, or, for a message steered into a running turn, a call that turn observed at or after the message's `target_event_offset` | — | `Corrupt`, and nothing is restored |
| A9 | a replayed record log | an `InputAccepted` naming an app not recorded before it, or recorded only by a unit that failed | — | `Corrupt` |
| A10 | — | a person's message carrying no context | admitted | nothing looked up |
| A11 | a restored snapshot or replayed log | a saved invocation with a steering target and no offset, or an offset and no target | — | `Corrupt`, the same on both paths |

Restoration checks the order of the turns, which is what a snapshot keeps,
and for a message steered natively into a running turn, its
`target_event_offset`: the count of that turn's events saved when the
message was admitted, so only a call of that turn observed before the offset
was recorded before the message (`app_sources::validate_saved`, which a
replayed record log asks too; there the turn's observations end at the
offset). The target and its offset are read from a saved invocation in one
place, `sessions::steering_position`, which refuses either half without the
other (A11); restoration, replay and `validate_saved` take the position it
returns, and admission saves the offset through it, refusing a target that is
not a saved turn. Each path still bounds the offset against the target
history it holds: at most the target's preceding events on restoration,
exactly its events so far on replay
(`a_steering_offset_is_bounded_by_the_target_history_each_path_holds`). A
replayed injection takes no bound of its own: replay's admission bound is
exact (restoration's holds for a message restored before it), and a target's
events only grow while the message is saved, as a failed unit takes back its
facts last first, the target's later events before the message
(`a_replayed_injection_holds_after_a_failed_unit_takes_back_its_targets_later_events`).
This is the one statement of that reason; the code points here. The
saved position is also the provider correlation a history holds, read through
the same owner (`a_saved_steering_position_needs_a_recorded_provider_context`).
Restoration cannot tell whether an
*earlier* turn's tool call was observed before a later message was admitted
when the two turns overlapped (a recorded limit). Admission checks that it
was.

### The values, saved and sent

| # | Input | Outcome |
| --- | --- | --- |
| V1 | an app's tool call identity past `MAX_TOOL_ID_BYTES` | `ValueTooLong`; exactly at it, taken |
| V2 | a context with neither part, or only an empty text | `Ok(None)`: no context |
| V3 | structured content that is not the JSON text of one object | `InvalidStructuredContent` |
| V4 | text and structured content together past `MAX_BYTES`, in UTF-8 bytes | `ValueTooLong`; exactly at it, taken |
| V5 | a blank update identity, or one past `MAX_UPDATE_BYTES` | `EmptyValue` / `ValueTooLong` |
| V6 | more than 4 contexts on one message | `TooManyValues` |
| V7 | a message built without a sender | the person's; another sender, or other contexts, is another message |
| P1 | a message from an app, carrying contexts, saved and read back | the same message |
| P2 | a saved part the domain refuses (a name, an identity, structure, a bound) | `Corrupt` |
| P3 | a saved context with an empty text, or with either part's key missing | `Corrupt`, not read as none |
| P4 | more than 4 saved contexts | `Corrupt`, before a fifth is built |
| P5 | a saved message without `user_app` or `user_app_model_context` | a current record, which has the current `schemaVersion`, is `Corrupt`, for that conversation only; another opens. A record with no `schemaVersion` (including one saved before #390) or with an earlier `schemaVersion` is `AnotherVersion` |
| P6 | an `UnknownApp` failure saved and read back | the same variant |
| P7 | a message's writer and contexts | counted in the session's retained bytes, every byte |
| B1 | a message carrying contexts, sent | one leading text block: the preamble, then the JSON array in order; then the message |
| B2 | a message carrying none | no block: sent as before |
| B3 | context text that would close the array or repeat the preamble | stays one string of its own entry |
| B4 | structured content `is_json` takes that a parser might not (a number past a double, a lone surrogate escape, deep nesting) | sent as held |
| B5 | a context past the frame with the message | `MessageTooLarge`; the count is at least the encoded size |
| B6 | a configured model without text input, and a message carrying app contexts, even with no text of its own | refused as a message with text is (`InvalidInput`): the contexts are a leading text block |

## An app in its conversation: the gateway (#390)

`mcp.sendMessage` puts an app's text into its conversation as the person's
turn, written by the app; `mcp.updateModelContext` holds what a mount gives
the model until a message carries it. Both run in the conversation service
(`service/tools/app_calls.rs`, with the submission path in `service/sending/submit.rs`), and what
a conversation's apps hold is `app_reviews.rs`'s, under its one lock. The
wire contract is [protocol/README.md](../../protocol/README.md#an-mcp-apps-calls).

**Decisions.**

- **Consent is asked per message.** Every `mcp.sendMessage` opens an app
  review (`ReviewAsk::SendMessage`, `origin: {kind: "app", server, tool}`),
  titled "The `<tool>` app on `<server>` asks to send a message as you", with
  `argumentsJson` = `{"text": …}` — what the person is shown is what is
  sent. It is answered with `conversation.answer` / `conversation.cancel`,
  whatever the approval mode. There is no consent set and no allowance
  between messages. The one exception: a retry whose turn the live agent
  already holds (`holds_turn`, read from the SDK snapshot) is not asked
  again, since a denial could not take it back.
- **One rule at the wire.** Every schema bound of both methods — a
  message's text, empty or past its bytes, and each part of a context — is
  `invalid_request` at the wire (`nessa-gateway-work/src/mcp_apps`, reading the
  generated `MIN_MCP_MESSAGE_CHARACTERS`, `MAX_MCP_MESSAGE_BYTES` and
  `MAX_MCP_CONTEXT_BYTES`), with nothing recorded. `mcp_request_too_large` is
  the service's answer, on record: past `max_input_bytes`, past
  `AppModelContext::MAX_BYTES` for both parts together, or past the review's
  room.
- **The order of the checks.** Both methods check the request's own content
  first — its app, its server, its text or context — and its liveness after:
  so a released mount sending bad content is answered `invalid_request`, not
  `mcp_cancelled`.
- **What a message is.** Text only. Empty is outside the schema's
  `minLength`, `invalid_request` at the wire with nothing recorded (M3).
  Blank — whitespace only — is within it, and is the conversation's own
  rule: `invalid_request`, on record (M3). Past the schema's 8192 bytes —
  held equal to `ConversationSendParams.text` by the generator, and published as the contract's `MAX_MCP_MESSAGE_BYTES`,
  which the gateway's configuration of `max_input_bytes` is held to too — it
  is `invalid_request` at the wire. Past the service's own `max_input_bytes`
  (never larger) it is `mcp_request_too_large`, on record. Both of the
  conversation's rules have one owner, which `submit_as` reads for every
  message and `app_message` asks early, so the app is told on record before
  anyone is asked: `blank_text` and `ConversationLimits::past_input_bound`
  (`service.rs`). A review that
  would not fit `MAX_APP_REVIEW_BYTES` is `mcp_request_too_large`, and no
  review opens.
- **One request at a time.** While a message is in review or being sent, the
  same derived execution — the same request from the same mount — is refused
  `temporarily_unavailable`, by the system (M6b): one request opens one
  review. The conversation's apps keep the executions in flight, each let go
  of by a guard however its call ends (answered, refused, its caller gone, a
  panic). Once the first settles, the same request is a retry (M6).
- **When it is refused.** Inside `submit_as`, under the per-conversation
  submission lock every submission takes, just before the enqueue: if the
  conversation is not idle — the predicate `setApprovalMode` already uses
  (`idle_for_approval_change`: nothing runs and nothing waits) — the app's
  message is refused `turn_running`. An app's message never queues and never
  fills the queue.
- **What M10 guarantees.** A message admitted in one opening is never sent
  into another, and its submission opens none. An app's call may itself open
  a closed conversation, as #348's calls do (#427); a message there still
  waits on its own review, since consent is per message.
- **How far a submission got.** `submit_as` answers how far the message got
  (`SubmitFailure`), and `SubmitFailure::reach` is the one reading of it, for
  the app's record and for the contexts the message took alike: not taken,
  unknown, or taken. Refused or failed before the agent was asked, nothing
  reached it. A release, an end, a delete or another opening (`mcp_cancelled`
  from the lock's recheck or from a conversation no longer live), or the
  gateway retiring (`SubmitFailure::Retired`, told apart by type: admission
  and the resolve answer `Halt::Retired`), is M10, by the system. So is any
  other refusal before the agent was asked when the message's own apps say
  its opening had ended or its mount been released (`apps.admit(epoch,
  mount)`, `Writer::opening_ended`, asked on the submission's own task as it
  is refused, not once its caller reads the answer): the stop or release
  came first, whatever refused it — a stop followed by an opening that
  failed among them. A release or stop that lands after the refusal leaves
  it as it was: a `turn_running` stays `turn_running`. Anything else is
  `MessageNotSent` (M13): a refusal while the message's own opening is still
  live. A desktop stop that lands after the recheck and before the enqueue
  waits for the submission lock the message holds (M13b, #528): the
  message is sent, and the stop then ends its opening. Only `submission_unresolved` (the
  agent's admission failing inside the enqueue), or the submission's own
  task failing once the agent was asked, is `MessageUnresolved` (M15):
  "unknown" is what the gateway knows of a task that failed after asking,
  and the SDK's own record of the turn settles it. A task that failed is
  nobody's command: its record is the system's.
- **Who wrote it.** `McpAppSource` is built from the conversation view's own
  `tools` entry for the app's tool call, so it carries the harness-observed
  spelling the SDK compares; it goes on the message with `sent_by`. The view
  projects it as an optional `app` on `ConversationMessage` and
  `ConversationPending`, and the client refuses a view whose pending entry's
  author differs from its message's (K10).
- **Holding contexts.** Each mount holds one `AppModelContext`. A new update
  replaces it (given last, so the held order is the order given) and an
  update with neither part, or only an empty text, clears it.
  `AppModelContext::new` is the one judge of "one object", "neither part"
  and the 8 KiB bound. At most 4 mounts hold one (`MAX_HELD_CONTEXTS`, which
  is `UserMessage::MAX_APP_MODEL_CONTEXTS`); a fifth is refused
  `temporarily_unavailable`. A conversation's updates take its one update
  lock (`AppReviews::one_update`, a `tokio::sync::Mutex`, across openings),
  held across the room check, the record and the hold: the recorded order is
  the held order, with no reservation and no sequence number.
- **Which message carries them.** Only a message admitted while the
  conversation is idle, the person's or an app's: it starts at once, so
  nothing ahead of it can reorder or remove it. An app's own message is
  always admitted idle. A message queued behind a running turn, or steered
  into one, carries none and leaves them held.
- **Taking.** Under the submission lock, past every refusal that takes
  nothing (M10's recheck, `turn_running`), a message admitted while idle
  takes the held contexts (`AppReviews::take_held`): they leave their mounts
  there and then, and free their room. Nothing is ever put back. Admitted,
  they went with the message; if the turn then fails they are lost, and the
  app may give them again (C13). What was taken is held by one owner, the
  `Taken` the submission's own task keeps: dropped before the agent was
  asked — refused, failed, its task unwinding or let go of — it reports each
  as `not_sent`, by the system (C11). Asking the agent disarms it
  (`Taken::asking`): from then on they follow the message, so a message
  whose fate is unknown (M15) — the agent could not say, or the task failed
  mid-ask — drops nothing, its `MessageUnresolved` covering them (C11b).
  Only the agent's own refusal re-arms it (`Taken::refused`, read by the one
  `Reach::of_asked` that `SubmitFailure::reach` reads too), and it reports
  as it goes. A native steer refused `revoked_after_save`, or left
  `unavailable_after_save` because the grant record could not be read, does
  not: the turn was saved with those contexts, and they are lost with it (C13). Nothing hands them back to a caller to record. A mount's newer update given meanwhile is held as any update is.
  A release, an opening's end, a new opening and a delete drop only what is
  still held, unsent: by the releaser, the person who closed or deleted, or
  the system on a stop or a gateway stop. A delete's drops are its
  deleter's, read once from its tombstone (`deleter`) and passed to
  `finish_deletion`, whether its agent's stop or the delete itself drops
  them — so a repeat under another request, or the finish at a gateway
  start, drops as the first deleter.
- **One owner of a drop's record.** A held context is the one MCP App
  artifact that outlives its call with no call to record its end, so it has
  an owner of its own, as a resource ticket's end has. Whatever removes a
  context — `release_app`, `end`, `begin`, `delete`, or a `Taken` that went
  nowhere — it is `AppReviews` that builds the `ContextDropped{cause}` record (the record of
  the update that held it, with the dropper as initiator) and reports it,
  synchronously and after its lock, to the injected `DroppedContexts` port —
  the twin of `TicketEvents`. Composition's implementation is an unbounded
  channel drained by `audit_context_drops`
  (`nessa-conversation-stores/src/infrastructure/context_drops.rs`), modelled on
  `audit_ticket_ends`: a biased select writes every drop sent before it is
  told to stop. Composition starts both recorders together
  (`McpComposition::start_recorders`) and the gateway's exit finishes them
  together, after the conversations, under one 10-second bound
  (`finish_recorders`, `RECORDERS_FINISH`), so the exit waits at most that
  long for both. A stop reports its drops as it
  ends the apps, before it first awaits the agent's close: no select, budget
  or panic around the stop can lose one, and none takes anything of the
  stop's budget. With no MCP servers there is no app, and the port is a
  logging no-op.
- **A drop's record that fails.** The recorder logs it, by conversation and
  call; the context is dropped all the same. No command answers for it: a
  release, close or delete answers its own result, and `audit_unavailable`
  keeps its one published meaning on `conversation.delete` — the deletion's
  own record (`DeletionFailures.audit`). The person's own transitions still
  fail visibly when they cannot be recorded: the SDK's `SessionClosed`
  record, and the deletion record. This is the limit #348 accepted for a
  ticket's end (C15b). The update's own call still answers for what it
  records itself: a context recorded and then not held (C17).
- **Retries.** An app's message's execution is `"app-"` and the first 32 hex
  digits of a SHA-256 over the length-prefixed conversation, app execution,
  tool call, mount and `requestId`. The same request from the same mount is
  the same turn, not asked again, and the SDK settles it: the same text
  answers the first delivery, other text is `submission_conflict`. A retry
  carries what its saved record holds, never what is held now.
- **Audit.** Phases `MessageSent { executionId, code? }` (`code` when its
  admission evidence failed, M14), `MessageNotSent { executionId, code }`,
  `MessageUnresolved { executionId, code }` — `code` the answer's, by the one
  mapping of conversation errors to codes (`application/error_code.rs`,
  which the wire answers by too) — `ContextHeld { bytes }`,
  `ContextCleared` and `ContextDropped { cause }` (`released`,
  `conversation_ended`, `not_held`, `not_sent`); asks `send_message` and
  `update_model_context`; the code `turn_running`. Why a held context was
  never sent is read from the update that replaced or cleared it, its own
  `ContextDropped`, or the record of the turn that carried it; the gaps
  left are C13, a turn that failed after it carried contexts, and C11b, a
  message whose fate is unknown, which the turn's own record and the
  message's `MessageUnresolved` cover.
- **R1-8.** `AgentError::UnknownApp(_)` is `invalid_request` on the wire
  (`application/error_code.rs`), as any other invalid input. The gateway's own
  messages name apps resolved from the transcript, so it does not meet it.

### A message

| # | State | Event | Next | Effect / record |
|---|---|---|---|---|
| M1 | — | the 32 gateway slots, the socket's 4, or this mount's 3 of those 4, are full | — | `temporarily_unavailable`; nothing recorded |
| M2 | — | the app is not an MCP tool call with a UI here, or names another server | — | `Refused(mcp_app_unknown / mcp_server_mismatch)` |
| M3 | — | empty text / blank text (whitespace only) | — | `invalid_request` at the wire (the schema's `minLength`), nothing recorded / `Refused(invalid_request)`, on record (the conversation's `blank_text`) |
| M4 | — | text past the schema bound / past `max_input_bytes` | — | `invalid_request` at the wire, nothing recorded / `Refused(mcp_request_too_large)` |
| M5 | — | the mount was released, or its opening ended | — | `Refused(mcp_cancelled)`, by the system |
| M6 | — | the derived execution is a turn the live conversation holds (a retry) | Sending | `Admitted`; no review |
| M6b | a message with this execution id in review or sending | the same request again | — | `Refused(temporarily_unavailable)`, by the system |
| M6c | — | Cedar's `app.sendUnreviewed` permits it: the conversation's approval mode is `full` (`app.message_full_access`), or the person chose "Always allow this app" for the app's server (`app.message_trusted_app`, kept in `<conversations>/trusted-apps.json`) | Sending | `Admitted`; no review |
| M7 | — | otherwise, and the review fits | Waiting | `ApprovalRequested{permission_id}`; a message offers Allow, Always allow this app (`nessa.remember.allow`), Deny |
| M7b | — | the review does not fit 16 000 bytes | — | `Refused(mcp_request_too_large)`; no review |
| M7c | — | 16 app reviews open, or 16 000 bytes held | — | `Withdrawn(RequestCancelled)` by the system; `temporarily_unavailable` |
| M8 | Waiting | the person allows (once, or always for this app: the app's server is kept trusted before it is sent; a trust that cannot be kept is logged and only this message goes) | Sending | `Approved{permission_id}`, by that person; for always, then `AppTrusted{permission_id, kept}`, by that person |
| M9 | Waiting | denied or cancelled / deadline / caller gone / release / close, delete, stop or gateway stop | — | `Denied` → `mcp_approval_denied` / `Expired` → `mcp_approval_expired` / `Withdrawn(cause)` → `mcp_cancelled` |
| M10 | Sending, under the submission lock | the mount was released; the opening ended, was deleted, or the gateway stopped or retired it before the recheck; or another epoch; or the submission is refused before the agent was asked, and the writer's own apps say, as it is refused, that the opening had ended or the mount been released (`apps.admit(epoch, mount)`) | — | `Refused(mcp_cancelled)`, by the system; not sent; no opening started; nothing taken. Only a refusal while the message's own opening is still live is M13; a release or stop after the refusal leaves its code as it was |
| M11 | Sending, under the lock | a turn runs or input waits (not for M6) | — | `Refused(turn_running)`; nothing taken |
| M12 | Sending, under the lock | idle; the enqueue returns (`InputAccepted` saved) | — | carries the contexts it took (C9); `MessageSent{execution_id}`; answered `{executionId}`; the transcript shows the person's turn with `app` set |
| M13 | Sending | the submission is refused while its opening is live (deadline, storage, invalid, conflict, …), or its task failed before the agent was asked | — | `MessageNotSent{execution_id, code}`, by the app — by the system for a task that failed; that code; what it took is C11 |
| M13b | Sending, past the recheck | a desktop stop comes after the recheck and before the enqueue | — | the stop waits for the submission lock the message holds (#528): `MessageSent{execution_id}`, by the app, answered `{executionId}`. The stop then ends the opening, and the message settles on the stopped agent: it ran, or the close cancelled it or cut it short. Nothing is opened again for it. A message that takes the lock after the stop is M10 |
| M14 | Sending | taken, admission evidence failed | — | `MessageSent{execution_id, code}`; the evidence failure's code |
| M15 | Sending | `SubmissionUnresolved` (the agent's admission failed inside the enqueue), or the submission's own task failed once the agent was asked | — | `MessageUnresolved{execution_id, code}`, by the app — by the system for a task that failed; that code; what it took is C11b. Of a task that failed once the agent was asked, the gateway knows only that it asked: "unknown" is literally true, and the SDK's own record of the turn settles it |
| M16 | before the send | a record cannot be written | — | `audit_unavailable`; the step not taken |
| M16b | sent | `MessageSent` cannot be written | — | the agent has the turn; `audit_unavailable`; `executionId` withheld |
| M17 | — | the same `requestId` from the same mount again, also after a reopening | M6 | the same execution; the same text gives the original delivery, other text `submission_conflict` |
| M18 | Sending, past the lock's check | a release lands | Sending | sent all the same, as a call past its last check is; what it took goes with it, and the release drops none of it |

### A context

| # | State | Event | Next | Effect / record |
|---|---|---|---|---|
| C1 | — | the 32 gateway slots, the socket's 4, or this mount's 3 of those 4, are full | — | `temporarily_unavailable` |
| C2 | — | the app is unknown / another server / released / its opening ended | — | as M2, M5 |
| C3 | — | a part past the schema bound / both parts together past `AppModelContext::MAX_BYTES` | — | `invalid_request` at the wire, nothing recorded / `Refused(mcp_request_too_large)` |
| C4 | — | structured content that is not one JSON object | — | `Refused(invalid_request)` |
| C5 | none / held | an update with content; this mount holds one, or fewer than 4 other mounts do | held | `ContextHeld{bytes}`; replaces the mount's context; its `update_id` is this call's id |
| C6 | none | 4 other mounts hold one | none | `Refused(temporarily_unavailable)` |
| C7 | any | neither part, or only an empty text | none | `ContextCleared` |
| C8 | — | two updates in one conversation at once | — | one at a time under the conversation's update lock; the last one recorded stands |
| C9 | held | a message admitted while idle (the person's or an app's) reads them under the submission lock | taken | they leave the mount at once and free its room; on the message, in the order given. Admitted: they went with the turn, and nothing more is recorded |
| C9′ | taken | the mount gives a newer update during the admission | held | held as any update is; nothing removes it |
| C10 | held | a message queued behind a running turn, or steered into one | held | carries none |
| C11 | taken | that submission is refused, or fails before the agent was asked | — | lost. The submission task's `Taken` reports `ContextDropped{not_sent}` for each as it goes, by the system, to the drop recorder — however the task ends, a panic among them; the app may send them again. A refusal before the read (`turn_running`, M10) takes nothing, so they stay held |
| C11b | taken | that submission's outcome is unknown (M15) | — | they follow the turn, with no drop record; the message's `MessageUnresolved` covers it (recorded limit) |
| C12 | held | a retry of an execution the agent has | held | carries what its saved record holds |
| C13 | carried | the turn fails, or never reaches the agent | — | lost: it went with the turn; the app may give it again (recorded limit) |
| C14 | held | `mcp.releaseApp` for its mount | none | dropped unsent. The apps report `ContextDropped{released}`, by the releaser. The release answers its own result. A taken context belongs to its message (M18) |
| C15 | held | the opening ends (close, delete, stop, gateway stop), or another begins | none | everything still held is dropped before the stop's first await after it has the conversation (for a desktop stop, once it holds the submission lock, so after any message being admitted has taken what it took). `ContextDropped{conversation_ended}` for each, by the person who closed it, the deleter (read once from the tombstone), or the system. Nothing can lose it. A taken one belongs to its message |
| C15b | — | a drop's record can't be written | done | the recorder logs it. Cleanup is already done, and no command answers for it (recorded limit, as for a ticket's end) |
| C15c | held, the agent's opening not yet live | a delete's stop waits for it, and gives way to retirement before it reached the apps | none | the delete itself ends its apps for good: one `ContextDropped{conversation_ended}`, by the deleter its tombstone names; the gateway's own stop finds nothing more to drop |
| C16 | any | the record cannot be written | unchanged | `audit_unavailable`; nothing held or cleared |
| C17 | — | a release or end between the record and the hold | none | not held; `ContextDropped{not_held}`, by the system, recorded by the update's own call. That call has an owner, so it answers `audit_unavailable` if the record fails; otherwise `applied: true` |

```mermaid
sequenceDiagram
    participant App as App host
    participant Svc as Gateway conversation service
    participant Apps as Conversation app state
    participant Audit as MCP app audit
    participant Rec as Drop recorder
    participant Person
    participant SDK as SDK agent
    App->>Svc: mcp.updateModelContext(app, text, structuredContentJson)
    Svc->>Apps: under the update lock, room for 4 mounts
    Svc->>Audit: ContextHeld or ContextCleared
    Svc->>Apps: hold in place of the mount's, or clear
    Svc-->>App: applied
    App->>Svc: mcp.sendMessage(app, text)
    Svc->>Audit: ApprovalRequested
    Person->>Svc: conversation.answer allow
    Svc->>Audit: Approved by that person
    Svc->>Svc: under the submission lock, opening and mount still live, else mcp_cancelled
    alt a turn runs or input waits
        Svc-->>App: turn_running
    else idle
        Svc->>Apps: take held contexts (they leave the mounts, room freed)
        Svc->>SDK: enqueue the message sent by the app, with the contexts
        alt admitted, InputAccepted saved
            SDK-->>Svc: receipt
            Svc->>Audit: MessageSent
            Svc-->>App: executionId
        else refused
            SDK-->>Svc: error
            Svc->>Svc: the refusal re-arms the task's Taken, which goes
            Svc-)Rec: ContextDropped{not_sent} per taken context, by the system
            Rec->>Audit: record it (a failure is logged)
            Svc->>Audit: MessageNotSent
            Svc-->>App: that code
        else unknown
            SDK-->>Svc: submission_unresolved
            Svc->>Audit: MessageUnresolved (no drop record)
            Svc-->>App: submission_unresolved
        end
    end
    Person->>Svc: conversation.delete (or close, release)
    Svc->>Apps: end the apps, by the person
    Apps-)Rec: ContextDropped{conversation_ended} per context still held
    Svc->>SDK: close the agent (may be cut short by retirement)
    Rec->>Audit: record each drop (a failure is logged)
    Svc-->>Person: the command's own result
```

**Recorded limits.**

- A context carried by a turn that then fails, or never reaches the agent, is
  lost (C13); the app may give it again.
- A person's message queued behind a running turn, or steered into one,
  delivers no app context (C10); it waits at most one turn.
- If the person allows an app's message after sending one of their own, the
  app is answered `turn_running`.
- Two mounts of one tool call look the same to the agent.
- A context's drop whose record fails is dropped all the same, and only
  logged, by the recorder (C15b): no release, close or delete answers for
  it, as no command answers for a ticket's end. A drop still unwritten when
  the recorders' one 10-second bound at shutdown passes is lost, said by a
  warning.
- A message whose fate is unknown (M15) keeps no record of the contexts it
  took beyond its own `MessageUnresolved` (C11b).
- A stop that ends a message's opening before it is refused is M10 whatever
  then refused it, a failed reopening among them: the message's own apps
  are asked, as it is refused. A desktop stop takes the submission
  lock to mark the opening's owner as stopping, so it never ends an opening
  between the recheck and the enqueue: one that comes then waits for the
  enqueue (M13b), and a message that takes the lock after the mark is
  refused before the agent is asked, which is M10, since the stop ended its
  opening first (#528, `docs/design/conversation-admission.md`). A submission task that panicked before the agent was asked
  stays M13, by the system, even if its opening also ended: a fault, not a
  refusal.

### Tests (gateway)

Each row has at least one test, named after it.

- `crates/nessa-conversation/tests/conversation/app_messages.rs`:
  - M1, C1 `m1_c1_messages_and_contexts_take_one_of_the_gateways_app_call_slots`
  - M2 `m2_a_message_from_no_app_or_for_another_server_is_refused_on_record`
  - M3 (blank, on record), M4 (the service's bound) `m3_m4_a_blank_message_or_one_past_the_input_bound_is_refused`; M3 at the wire: `gateway.rs` below
  - M5 `m5_a_released_mount_sends_nothing_and_asks_nobody`
  - M6, M17 `m6_m17_the_same_request_again_is_the_same_turn_and_nobody_is_asked_again`, and after a reopening `m17_a_retry_of_a_sent_message_after_a_reopening_is_not_asked_again`
  - M6b `m6b_the_same_request_while_it_is_in_flight_is_refused` (and M6 once it settled), `m6b_a_request_whose_caller_went_is_free_to_be_sent_again`
  - M7, M8, M12 `m7_m8_m12_a_message_asks_and_allowed_lands_as_the_persons_turn_written_by_the_app`; every message asks: `m7_every_message_asks_and_allowing_one_allows_no_other`
  - M6c `m7_always_allowing_an_app_sends_its_later_messages_unasked`; the policy, full access included: `app_message_full_access_a_message_goes_unasked_with_full_access`, `app_message_trusted_app_a_message_goes_unasked_for_an_always_allowed_app`
  - M7b `m7b_a_message_whose_review_does_not_fit_is_refused_and_no_review_is_opened`
  - M7c `m7c_with_the_reviews_full_a_message_is_withdrawn_and_unavailable`
  - M9 `m9_a_denied_message_is_not_sent_and_the_next_asks_again`, `m9_a_message_nobody_answers_expires_and_is_not_sent`, `m9_a_message_whose_caller_went_is_withdrawn_on_record`, `m9_a_message_waiting_on_its_review_is_withdrawn_by_the_mounts_release`, `m9_a_message_waiting_on_its_review_is_withdrawn_by_a_close`
  - M10 `m10_a_release_before_the_submission_lock_refuses_the_message`, a stop then an opening that failed (G3-3) `m10_a_stop_that_ended_the_messages_opening_before_the_enqueue_is_m10_by_the_system`, `m10_a_release_while_the_message_waits_for_the_lock_stops_it`, `m10_a_release_after_the_person_allowed_it_and_before_it_is_sent_stops_it`, `m10_a_close_that_took_the_lock_first_refuses_an_allowed_message_and_opens_nothing`, `m10_a_message_admitted_in_one_opening_is_not_sent_into_another`, `m10_a_gateway_stop_after_the_person_allowed_it_sends_nothing_and_is_not_unresolved`, `m10_a_delete_that_took_the_lock_first_refuses_an_allowed_message`; read as it is refused, so a release after a refusal keeps its code (G4-2): `m10_a_release_after_a_turn_running_refusal_keeps_turn_running`
  - M11 `m11_an_apps_message_waits_for_nobody_it_is_refused_while_a_turn_runs`, `m11_an_apps_message_is_refused_while_the_persons_admitted_input_has_not_reached_the_agent`
  - M13 `m13_a_message_the_conversation_refuses_is_on_record_as_not_sent` (and its code, in M6's conflict), `m13_a_message_whose_submission_task_failed_before_the_agent_was_asked_is_not_sent` (by the system)
  - M13b `m13b_a_desktop_stop_past_the_messages_check_waits_for_it_and_the_message_settles`; a message after the stop's mark is M10, `m10_a_message_after_a_desktop_stops_mark_is_refused_and_opens_nothing`; a person's message in the same place, and with the SDK's scheduler lock held by a mode change made on the agent directly, in `tests/conversation/desktop_stop.rs`
  - M14, C13 `m14_c13_a_message_taken_without_its_evidence_is_sent_and_what_it_carried_is_lost`
  - M15, C11b `m15_c11b_a_message_whose_enqueue_failed_once_the_agent_was_asked_is_unresolved` (inside the enqueue: the "asked" boundary), `m15_a_message_whose_submission_task_failed_once_the_agent_was_asked_is_unresolved` (by the system)
  - M16 `m16_a_message_whose_step_cannot_be_recorded_is_not_sent_or_shown`
  - M16b `m16b_a_message_whose_sending_cannot_be_recorded_is_the_agents_and_its_turn_withheld`
  - M18 `m18_a_release_past_the_locks_check_finds_the_message_sent`
  - C2 `c2_a_context_from_no_app_another_server_or_a_released_mount_is_refused`
  - C3, C4 `c3_c4_a_context_past_its_bound_or_with_structure_that_is_no_object_is_refused`
  - C5, C9 `c5_c9_the_latest_context_goes_with_the_next_idle_message_once_and_names_its_update`; an app's own message: `c9_an_apps_own_message_carries_the_context_too`; a release during the admission drops none of it: `c9_a_message_takes_the_contexts_and_a_release_meanwhile_drops_none`; C9′ `c9_a_newer_update_given_during_the_admission_is_held_afterwards`
  - C6 `c6_at_most_four_mounts_hold_a_context_and_a_message_frees_their_places`, room freed at the take: `c6_the_room_is_free_once_a_message_takes_the_contexts`
  - C7 `c7_an_update_with_neither_part_or_an_empty_text_clears_what_the_mount_held`
  - C8 `c8_two_updates_at_once_are_recorded_in_the_order_they_are_held`
  - C10 `c10_a_message_queued_behind_a_turn_carries_no_context_and_leaves_it_held`, `c10_a_message_steered_into_a_turn_carries_no_context`
  - C11 `c11_a_refused_submission_drops_what_it_took_on_record`; a refusal before the read takes nothing: M11's `turn_running`, `m10_a_release_while_the_message_waits_for_the_lock_stops_it`
  - C12 `c12_a_retry_of_a_message_the_agent_has_carries_what_its_record_holds`
  - C13 `c13_a_context_carried_by_a_turn_that_then_fails_is_lost`, `c13_a_saved_steer_refused_after_save_does_not_drop_the_contexts_it_carried`, `c13_a_saved_steer_unavailable_after_save_does_not_drop_the_contexts_it_carried`
  - C14 `c14_a_mounts_release_drops_its_context_unsent`, `c14_a_release_whose_drop_cannot_be_recorded_completes`
  - C15 `c15_the_openings_end_drops_every_context_unsent` (close, stop, gateway stop, delete), a stop during an admission drops none of what it took: `c15_a_stop_during_an_admission_drops_nothing_the_message_took`; the deleter on the delete's own drops: `c15_a_delete_drops_what_is_still_held_as_the_deleters`; a delete cut short by retirement mid-close (G3-1): `c15_a_delete_cut_short_by_retirement_records_each_drop_once`; the deleter read from the tombstone, not the caller (G3-5): `c15_a_delete_finished_by_a_repeat_drops_as_the_first_deleter`, `c15_a_delete_finished_at_a_gateway_start_drops_as_its_deleter`; a close whose stop runs past its budget, where nothing else would end the apps, drops once as the closer's (G4-1, cited by `stop_slot`): `c15_a_close_whose_stop_runs_past_its_budget_drops_once_as_the_closers`
  - C15b `c15b_a_close_or_delete_whose_drops_cannot_be_recorded_answers_its_own_result`, and the recorder's log (below)
  - C15c `c15c_a_delete_giving_way_before_its_stop_reached_the_apps_drops_once_as_the_deleters`
  - C16 `c16_an_update_that_cannot_be_recorded_changes_nothing`
  - C17 `c17_a_release_between_the_record_and_the_hold_holds_nothing`
- `crates/nessa-conversation/tests/conversation/app_reviews.rs`: `ReviewAsk::SendMessage`
  (`a_message_review_says_what_it_asks`,
  `every_message_is_its_own_review_and_allowing_one_allows_no_other`); the
  held contexts (`c5_c7_…`, `c6_a_fifth_mount_finds_no_room_…`, `c8_one_context_update_…`,
  `c9_a_take_empties_the_mounts_frees_their_room_and_leaves_a_release_or_an_end_nothing`,
  `c14_c15_contexts_are_dropped_with_their_mount_the_openings_end_a_new_opening_and_a_delete`,
  which also holds each drop, as reported to the `DroppedContexts` double,
  to the update that held it and to its dropper; `not_sent` in `c9_…`,
  `c17_an_update_whose_mount_was_released_…`); a `Taken` that is dropped
  before the agent was asked, or unwound through, reports `not_sent`, one
  the agent was asked for reports nothing, and one the agent refused
  reports once
  (`c11_what_a_message_took_is_reported_dropped_as_it_goes_unless_the_agent_was_asked`); the executions in flight
  (`m6b_a_messages_turn_is_in_flight_once_until_its_call_ends`).
- `crates/nessa-conversation-stores/tests/conversation/context_drops.rs`: the drop
  recorder writes every drop reported before it stops, in order
  (`a_stopping_recorder_writes_every_drop_already_reported_in_order`,
  `a_recorder_ends_once_every_sender_is_gone_having_written_what_they_sent`),
  and logs a drop reported once it stopped, by its conversation and call
  (the same test), and logs a failed record by its conversation and call,
  and writes the next
  (`a_drop_whose_record_fails_is_logged_by_its_call_and_the_next_is_written`).
- `crates/nessa-server/tests/composition/mcp_servers.rs`: the recorders as
  composition starts them write a drop reported to the sink it hands the
  conversation service, before the exit's finish returns
  (`a_composed_gateways_apps_drops_are_written_to_its_audit_before_it_exits`);
  a context the service itself drops, on a close, reaches that audit through
  the `McpAppPorts` that `local_auth` wires (`mcp_app_ports`), by the closer
  (`a_composed_gateways_dropped_context_is_written_by_its_recorder`);
  and the exit finishes both under the one bound, not one after the other
  (`recorders_finish_together_under_one_bound`). The order — recorders after
  the conversations — is `passive_cleanup`'s, by reading.
- `crates/nessa-conversation-stores/tests/conversation/mcp_app_audit.rs`: the new phases
  (`every_phase_of_one_request_is_its_own_record`), each drop's cause and
  each message outcome's code
  (`each_context_drop_keeps_its_cause_and_each_message_outcome_its_code`),
  and asks
  (`an_apps_message_and_its_context_record_what_they_asked_and_turn_running`).
- `crates/nessa-conversation/tests/conversation/agreement.rs`: the bounds the
  schema states
  (`an_apps_message_and_context_schemas_state_the_bounds_the_gateway_keeps`).
- `crates/nessa-conversation/tests/conversation/error_code.rs`, beside
  `application/error_code.rs`: R1-8
  (`a_message_naming_an_app_the_session_never_saw_is_an_invalid_request`),
  and each app refusal on the wire by the `ConversationErrorCode` audit names
  it with (`each_app_refusal_is_on_the_wire_by_the_code_audit_names_it_with`).
- `crates/nessa-gateway/tests/mcp_servers/gateway.rs`: M3 at the wire, an
  empty message refused with nothing recorded and a blank one on record
  (`m3_an_empty_message_is_refused_at_the_wire_and_a_blank_one_on_record`);
  both methods on the
  app lane, M1 and C1 at the socket, M4 at the wire, C3 at the wire for each
  part past its schema bound — a multibyte part at exactly 8192 bytes
  applied, one byte over refused with nothing recorded — and on record for
  both together past the service's, and the transcript's `app` on the wire
  (`an_apps_messages_and_contexts_travel_on_its_lane_and_land_as_its_own`).
- `packages/nessa-client/src/protocol/conversation-validate.test.ts`: K10,
  the client's view agreement (below).
- `protocol/product/fixtures.json` and `pnpm protocol:check`: the new shapes.

## An app in its conversation: the client (#390)

`client.mcpApps.sendMessage` and `client.mcpApps.updateModelContext`
(`packages/nessa-client/src/presentation/mcp-apps-api.ts`) send the two
requests; what they may carry is `mcpAppRequestProblem.message` and
`.context` (`protocol/mcp-app-validate.ts`), which read the generated
`minMcpMessageCharacters`, `maxMcpMessageBytes`, `maxMcpContextBytes`,
`maxMcpNameBytes` and `maxExecutionIdBytes` rather than restating them. The
client refuses early only what the schema refuses at the wire; blank text,
both parts together and the structure's shape stay the gateway's (M3, C3,
C4). Both wait `mcpAppDeadlines.callToolMs`. Whether a refusal is certain is
the gateway's `applied` (SESSAREA-016), which the client reads whatever the code
(CALL-011): `turn_running` and `mcp_cancelled` are certain, and
`mcp_cancelled` from either method means nothing was sent or held.

**Recorded limit.** No published deadline covers opening a closed
conversation before an app's request; what the deadlines cover and what they
do not is stated once, in the description of `x-mcpAppCallTiming`
(`mcpAppCallTiming` in `scripts/generate-product-protocol.mjs`). The decision
recorded here is to add no deadline for that opening (gate 16): a host that
gives up first gets the uncertain outcome a lost answer always is, as
`callTool` already did.

| # | Event | Effect | PR |
| --- | --- | --- | --- |
| K1 | `sendMessage` text not a string, empty (the schema's `minLength`), past `MAX_MCP_MESSAGE_BYTES`, or ill-formed | `TypeError` before any request; the byte bound is checked first, and the minimum counts no further than itself, so a text far past the bound is not read character by character (`K1: refuses a text far past its bound without reading it`), and a lone-surrogate text past it is refused for its bytes (`K1: refuses a lone-surrogate text past its bound for its bytes, the bound checked first`) | 2b |
| K2 | a context `null`, not an object, an array, or no plain object; one made with no prototype (`Object.create(null)`) is plain | `TypeError` before any request; a context with no prototype is sent | 2b |
| K3 | a context with an own key other than `text` / `structuredContentJson` (symbol or hidden ones too); a part it only inherits is not read (`Object.hasOwn`) | `TypeError` before any request | 2b |
| K4 | a part not a string, past `MAX_MCP_CONTEXT_BYTES`, or ill-formed | `TypeError` before any request; a part far past the bound is refused without being encoded (`K4: refuses a context %s far past its bound without encoding it`), and a lone-surrogate part past it for its bytes, the bound checked first (`K4: refuses a lone-surrogate context %s past its bound for its bytes, the bound checked first`); both together, and the structure, are the gateway's (C3, C4) | 2b |
| K5 | `{}`, or a part given as `undefined` | sent with neither part: a clear (C7); an empty text is sent as given | 2b |
| K6 | a server name outside 1 to `maxMcpNameBytes` UTF-8 bytes | `TypeError` before any request | 2b |
| K7 | a message answer without `executionId`, an empty one, one past `maxExecutionIdBytes`, one with a lone surrogate, or with an unknown field | `NessaMcpAppError{code: undefined, uncertain: true}` | 2b |
| K8 | a context answer acknowledging another `requestId`, or `applied: false`, which the gateway does not answer a context it took (`nessa-gateway-work/src/mcp_apps` builds its one success `applied: true`) | `NessaMcpAppError{code: undefined, uncertain: true}`; other methods' `applied` is unchanged | 2b |
| K9 | `turn_running` | `NessaMcpAppError{code: turn_running, uncertain: false}`; each other code as the gateway's `applied` says | 2b |
| K10 | a view's `messages[].app` / `pending[].app` malformed, or a pending entry's author differs from its message's | view refused | 2a |

### Tests (client)

All in `packages/nessa-client/src/presentation/mcp-apps-api.test.ts`, under
"an app speaking in its conversation (#390)", each named after its row:

- K1 `K1: sends a message of one character, and of exactly its bound in UTF-8 bytes`, `K1: refuses a message that is %s before asking the gateway` (no string, undefined, empty, one byte past, a lone surrogate), `K1: says why a message is outside its bounds before a host sends it`, `K1: refuses a text far past its bound without reading it`, `K1: refuses a lone-surrogate text past its bound for its bytes, the bound checked first`, `K1: says a message that is %s is no string, as sendMessage refuses it` (a `String` object, an array, `null`), `K1: counts a message's characters no further than its minimum`
- K2 `K2: refuses a context that is %s before asking the gateway` (null, a number, a string, an array, an array carrying a part, a class instance), `K2: takes a context with no prototype, as {} is, and sends its parts`
- K3 `K3: refuses a context with %s before asking the gateway` (another field, a part beside another field, a symbol key, a hidden key), `K3: reads a context's own parts only, never one every object inherits`
- K4 `K4: sends each part at exactly its own bound, and both together for the gateway to judge`, `K4: refuses a context with %s before asking the gateway`, `K4: refuses a context %s far past its bound without encoding it`, `K4: refuses a lone-surrogate context %s past its bound for its bytes, the bound checked first`, `K4: checks and sends one read of each part, so a part that changes as it is read sends what was checked`
- K5 `K5: sends {} as an update with neither part, a clear, and an empty text as given`
- K6 `K6: refuses a server name that is %s before asking the gateway`, `K6: takes a server name of exactly its bound`
- K7 `K7: refuses a message answer with %s as uncertain` (a lone surrogate among them), `K7: takes a message answer whose turn is exactly its bound`
- K8 `K8: refuses a context answer acknowledging %s as uncertain` (`applied: false` among them)
- K9 `K9: is certain a message refused while a turn runs became no turn`, `K9: reports %s as certain for a message and a context`, `K9: reports %s as uncertain`, `K9: reports %s as uncertain for a context too` (`temporarily_unavailable`, `audit_unavailable`)
- The request and its deadline: `sends a message as the app, waits a call's deadline, and returns its turn`, and K5's

## An app in its conversation: the desktop (#390)

The window carries an app's `ui/message` and `ui/update-model-context` to
the gateway through the app's conversation port (`McpAppConversation`,
`src/desktop/widgets/app/application/ports.ts`), implemented over
`client.calls.plugins` by `app/adapters/gateway/app-messages.ts`. The bridge
answers the app; the transcript says which app wrote a message; the review
says what it asks. Whether the app may — consent, a turn running, the
bounds — stays the gateway's and the client's to say.

**Decisions.**

- **D-A. `ui/message` is text.** Only text blocks are read
  (`model/messages.ts`); a non-text block, no `role: "user"` or an empty list
  is `invalidParams` as the request is read. `contentText` is the one place
  blocks become a text: each block's text, a blank line between, empty
  blocks dropped. Blank but not empty text is the gateway's to refuse (M3).
- **D-B. Certainty first, then one table.** Both methods take the bridge's
  `AppAddress` and answer `ConversationAnswer`: the server port's
  `ServerAnswer` when the client is certain of it; `invalid` with the
  client's words when `mcpAppRequestProblem.message` / `.context` refuse it
  before anything is sent; or `uncertain`. Whether the gateway may have taken
  the request is the gateway's to say (`applied` on the client's `Refusal` and `CallFailed`), and the
  adapter asks it first: an uncertain error that the table would read as
  refused, busy or server-gone is `{kind: "uncertain", serverGone}`, never a
  refusal, so an app does not send again a message that may already be the
  conversation's turn. Only `temporarily_unavailable` (M15) and M14's codes
  (`audit_unavailable`, `conversation_storage_unavailable`,
  `agent_operation_failed`) can be answered after the agent may have the
  message; each of these, `conversation_closed` and `mcp_session_unavailable`
  too, is certain when the gateway says nothing happened (CALL-011): a full
  lane's `temporarily_unavailable` is a certain busy. Only
  then is a code read through `outcomes` in `mcp-app-server.ts`, by
  `answerFor`, the same table `tools/call` reads, for its words and for
  whether the server is gone; `turn_running` is `{refused: "turn-running"}`,
  "The conversation is busy". What the app is told:

  | answer | `ui/message` | `ui/update-model-context` |
  | --- | --- | --- |
  | ok | `{}` | `{}` |
  | invalid (client bounds) | `invalidParams`, the client's words | the same |
  | refused / busy / server-gone, certain | `{isError: true}`; nothing was sent for any of them; server-gone also shows the "server has stopped" notice | the refusal's words, as for `tools/call`; server-gone shows the notice |
  | uncertain | `internal` "The request failed"; the notice too when the table places the code as server-gone | the same |
  | failed (no code, an answer not believed, a fault) | `internal` "The request failed", logged | the same |

  So one code can be either, as the gateway says: `temporarily_unavailable`
  from a full lane is certain, and from a call under way it is not.
- **D-C. A context.** `text` from `contentText`, `structuredContentJson` as
  `JSON.stringify(structuredContent)`, absent parts left out: `{}`,
  `content: []` or only empty blocks send `{}`, a clear (C7). `{}` back means
  taken and recorded (C17).
- **D-D. One mount's updates in order, and only while they are asked.**
  The adapter keeps a queue per `instanceId`: the next update is sent once
  the one before has answered, whatever it answered. Updates from another mount
  are not held back; messages are not queued. Each update carries the signal the
  bridge gives its request (`settle` in `bridge.ts`), aborted once the
  bridge has answered the request — a timeout among those — or the mount is
  released — the view failing among those, not only its end. An update
  whose signal is aborted when its turn comes is dropped unsent, and the next
  goes in its place. So the sends are bounded, not the queue: an update given
  up on may still wait its turn in the chain, but what reaches the gateway is
  never more than the bridge had requests waiting (`pendingLimit`), nothing
  is sent after the app was told it timed out, and nothing after its mount
  was let go. Each request's abort listener on the mount's signal is removed
  once the request is settled, and a mount's queue entry once it drains, so
  neither grows with the requests a mount makes.
- **D-E. Routing** (`dependencies.ts`). `sendMessage` goes through the
  source's `appCall`, as `callTool` does, so the conversation is read each
  round while the message waits on its review (#436). `updateModelContext`
  asks nobody and starts no read.
- **D-F. Deadline.** Both wait `mcpAppDeadlines.callToolMs`
  (`McpAppConversation.within`).
- **D-G. Release.** A mount is released the first time its view fails or
  ends, if it asked its server anything. A view is live only once its
  resource was read through its server port, which marks it as having
  asked, so a mount that speaks to its conversation is always released, and
  the release withdraws its message in review (M9) and drops its context
  (C14). No second mark is kept for the conversation's requests: it could
  never be the one that decides (gate 13; the design comment's premise that
  such a mount was never released does not hold on today's bridge).
- **D-H. The label.** `Message.app` (`{server, tool}`) is set from a view's
  `messages[].app` and `pending[].app`. Above the person's bubble, a line
  "Sent by `<tool>`, from `<server>`" (`data-message-app`
  `<server>/<tool>`), plain text in reading order. The sentence flows as one
  item, so the caption does not insert a gap before the comma. It wraps
  rather than being cut, so both names are always whole and no `title`
  repeats them; each name is in its own `<bdi>` (`said.tsx`), so a name
  written right to left cannot reorder the line. A name cannot end its own
  isolation nor turn its letters round: `said.tsx`, the one owner of showing
  a name, shows every bidi control in it (U+202A–U+202E, U+2066–U+2069,
  U+200E, U+200F, U+061C) as U+FFFD before isolating it, in the label, the
  card's head, the overview row, and the gateway's title for the review
  (`approvalReason`: the card, the row, and the peek) alike.
  `data-message-app` keeps the names as they came. A waiting app message
  has the label and no delivery state.
- **D-I. The review says what it asks.** `ConversationPermission.ask` is
  `"tool" | "message"`, owned by the gateway's `ReviewAsk` (`review_of`);
  the agent's reviews are `"tool"`. The client refuses a view whose review
  has no `ask` or one it does not know. The desktop carries it as
  `Approval.ask`. A harness review with `ask: "message"` is a contradiction
  the client refuses, as it refuses an agent's review naming an app tool, so
  the card's head and the overview's row word only what can arrive
  (`approvalHead`, `approvalRequest`): the agent's command, an app's tool,
  or an app's message — "The `<server>` app wants to send a message as you",
  its command the app's tool and `{"text": …}`. The names in the head are in
  `<bdi>`, and in the row's accessible name between FSI and PDI; an app's
  tool command, in the row's accessible name and its visible command, is
  isolated the same way, its bidi controls shown as U+FFFD (D-H). On the
  card and in the peek the command isolates the tool's name the same way
  and shows the message's words after it as they will be sent. The gateway's
  title repeats the tool and the server; `approvalReason` isolates each.
  The answers' tooltips are worded by `ask` too (`answerTips`): "Don’t send it" and
  "Send it once" for a message.
- **D-J. Sample and fixtures.** The fixture app has `message` and `context`
  controls. Beside the sample workspace its conversation is
  `fixtureConversation`, which writes the message through
  `InMemorySource.appMessage` (refused `not-waiting` unless the session is
  idle) and refuses a context: "The sample has no model to give context to"
  (gate 7). The review path runs on the fake-gateway `app-review` fixture.

### The desktop's states

| # | State | Event | Next | Effect |
| --- | --- | --- | --- | --- |
| D1 | live, conversation port present | `ui/message` with text blocks; client bounds hold; the gateway admits it | — | `{}`; the next read shows a user message with `app` |
| D2 | live | a non-text block, no `role: user`, or an empty list | — | `invalidParams` when read; nothing sent |
| D3 | live | text empty after the join, past `MAX_MCP_MESSAGE_BYTES`, or a lone surrogate | — | `invalidParams`, with the client's words; nothing sent |
| D4 | live | `turn_running`, `mcp_approval_denied` / `_expired`, `mcp_cancelled`, `invalid_request`, `mcp_request_too_large`, `mcp_app_unknown`, `mcp_server_mismatch` | — | `{isError: true}`; nothing in the transcript |
| D5 | live | `temporarily_unavailable`, which the gateway could not call certain | — | `internal` "The request failed": the agent may have the message, so it is not told as a refusal |
| D6 | live | `conversation_not_found` / `_deleted` (certain); `conversation_closed` or `mcp_session_unavailable`, certain only when the gateway says so | — | certain: `{isError: true}`; uncertain: `internal` "The request failed"; either way the "server has stopped" notice |
| D7 | live | no code, an unbelieved answer, a fault | — | `internal` "The request failed", logged |
| D8 | waiting | `within` passes | — | `internal` "timed out". A review still open may still be allowed, and its message lands labelled without the app being told (recorded limit, as for `tools/call`) |
| D9 | message in review | each poll round while it waits | — | the card is drawn (origin app, ask message, `<tool> {"text":…}`). Allow → `{}`; Deny → `{isError: true}` |
| D10 | message in review, or context held | the view fails or ends (the first time) | gone | `release` is sent; the gateway withdraws the review and drops the context |
| D11 | live | `ui/update-model-context` with text and/or `structuredContent` | — | `{text?, structuredContentJson?}` sent; `{}` |
| D12 | live | `{}`, `content: []`, or only empty text blocks | — | `{}` sent (a clear); `{}` |
| D13 | live | a part past `MAX_MCP_CONTEXT_BYTES`, or a lone surrogate | — | `invalidParams`; nothing sent |
| D14 | live | `mcp_request_too_large`, `invalid_request`, `mcp_cancelled`, `mcp_app_unknown` (certain); `temporarily_unavailable`, `conversation_closed`, `mcp_session_unavailable` (certain only when the gateway says so) | — | certain: an error with the words, as for `tools/call`; uncertain: `internal` "The request failed", with the notice for a server gone |
| D15 | one update in flight for this mount | a second update, or a clear, from the same mount | queued | sent once the first answers, whatever it answered; dropped unsent if, when its turn comes, the bridge has answered it (a timeout too) or the mount is released; another mount's goes at once |
| D16 | no conversation port | either request | — | `methodNotFound`; capabilities omit both |
| D17 | — | a view message or pending entry with `app` | — | the label "Sent by `<tool>`, from `<server>`"; the person's own messages carry none |
| D18 | idle, not polled | `sendMessage` | polled | read each round until it settles; `updateModelContext` starts no read |
| D19 | — | a review whose `ask` is `message` | — | head and row: "The `<server>` app wants to send a message as you", the server's name isolated; the tooltips "Don’t send it", "Send it once"; `ask` missing or unknown, or `message` on the agent's review → the view is refused (client) |

```mermaid
sequenceDiagram
    participant App as App frame
    participant Bridge as Bridge for one mount
    participant Conv as app-messages adapter
    participant Src as Gateway source poll
    participant GW as Gateway
    participant Person
    App->>Bridge: ui/message text blocks
    Bridge->>Conv: sendMessage(address, content)
    Conv->>Conv: contentText then mcpAppRequestProblem.message
    alt invalid
        Conv-->>Bridge: invalid with reason
        Bridge-->>App: error invalidParams
    else sent through appCall
        Conv->>GW: mcp.sendMessage
        Src->>GW: read each round while it waits
        GW-->>Src: view with the review, ask message
        Src-->>Person: card, the app wants to send a message as you
        Person->>GW: conversation.answer allow
        alt idle
            GW-->>Conv: executionId
            Bridge-->>App: result {}
            GW-->>Src: view with the message, app set
            Src-->>Person: bubble labelled Sent by tool, from server
        else turn running, denied or cancelled, certain
            GW-->>Conv: code
            Bridge-->>App: result isError true
        else the client is not certain it was not taken
            GW-->>Conv: code, uncertain
            Bridge-->>App: error internal, the request failed
        end
    end
```

**Recorded limits.**

- D8: a message that timed out at the bridge, whose review is allowed later,
  still lands.
- Blank text is refused by the gateway (M3), and the app sees `isError`.
- The overview's peek and the session's title show a message's text without
  its label.
- A message as long as the gateway takes makes a tall card (5,785 px at
  280 px wide, in Chromium and WebKit alike), taller than the pane; its
  answers stay reachable by scrolling, which `app-review.mjs --only
  message-card` measures.
- The real gateway's browser check for a message is #550: the test server's
  app needs message controls and a second scripted turn. This slice checks
  the sample workspace and the fake-gateway fixture, in Chromium and WebKit.

### Tests (desktop)

Each row has at least one test, named after it.

- `src/desktop/widgets/app/application/bridge.test.ts`, "an app in its
  conversation (#390)": D1, D2, D3 and D13, D4 with D9, D6, D5 with D6 and
  D14 (uncertain: the request failed, never `isError`, the notice for a
  server gone), D7, D8, D10 with D-G, D11 with D12, D14, D16; D15 and D-D
  with the gateway's adapter behind the bridge (the signal aborted on an
  answer, a timeout and a release; a release mid-queue sends nothing more; a
  view that fails mid-queue sends nothing more; a timed-out update is not
  sent; a flood of timed-out updates sends no more than were live; settled
  requests leave no abort listener on the mount's signal).
- `src/desktop/widgets/app/adapters/gateway/app-messages.test.ts`: D1, D3,
  D4 (each code), D5 (`temporarily_unavailable` uncertain), D6 (each code,
  certain and uncertain), D7, D-B (certainty first: every certain code is
  the outcome a `tools/call` gets, every uncertain one never a refusal), D11,
  D12, D13, D14 (each code, certain and uncertain), D15 (the order, going on
  after a refusal or a failure, an aborted update dropped and the next
  sent; a drained mount leaves no queue entry), D-F.
- `src/desktop/widgets/app/fixture/fixture-plugin.test.ts`: D1 and D3 for
  the sample's conversation, which asks `appMessageText`
  (`application/app-message.ts`), the check the adapter asks too, so it
  draws no message a gateway would refuse.
- `src/desktop/widgets/app/adapters/gateway/mcp-app-server.test.ts`: the
  shared table is total, `turn_running` among the refusals.
- `src/desktop/widgets/app/model/messages.test.ts`: D-A (`contentText`).
- `src/desktop/dependencies.test.ts`: D18 (a message read each round until
  answered; a context, its answer held open while time passes, starts no
  read), D-J (the fixture app's conversation beside the sample workspace).
- `src/desktop/workspace/adapters/gateway/gateway-views.test.ts`: D17 (a
  turn's and a pending entry's `app`), D19 (`ask` carried).
- `src/desktop/workspace/ui/transcript/transcript.test.tsx`: D17 (the label:
  no `title`, `data-message-app` `server/tool`, each name in a `<bdi>`), D19
  (the head over every combination the client lets through, its names in
  `<bdi>`), D-H's bidi controls (the reviewer's names, a stray PDI then an
  embedding and an override, shown as U+FFFD in the label, the head, and
  the gateway's title; the tool's name at the start of the command, the
  message's words after it kept).
- `src/desktop/workspace/ui/overview/overview.test.tsx`: D19 (the row, its
  server isolated; the row's and the peek's tooltips by `ask`), D-H's bidi
  controls (the row's accessible name and visible command, the app's command
  isolated, the gateway's title on the row and in the peek).
- `packages/nessa-client/src/protocol/conversation-validate.test.ts`: D19
  (`ask` a closed set; missing or unknown refuses the view; the agent's
  review asking `message` refuses it).
- `crates/nessa-conversation/tests/conversation/app_reviews.rs`: D19, from
  `ReviewAsk` (`a_review_is_shown_with_its_app_origin_and_ends_as_answered`,
  `a_message_review_says_what_it_asks`);
  `crates/nessa-projection/tests/projection.rs`: the agent's
  reviews ask a tool (`a_review_says_what_each_offered_option_decides`).
- In a browser (Chromium and WebKit, both layouts): `mcp-apps.mjs --only
  message` (D1, D4, D17, D-J) and `app-review.mjs --only
  message,message-card,message-overview,message-label,message-bidi` (D9,
  D17, D18, D19, the long message's card at 280–900 px, the label with the
  longest names whole in a 280–900 px column and an 800×480 window, and the
  reviewer's bidi names drawn in order in the label, the head and the row);
  their contracts
  are in
  [`verification/desktop/CHECKLIST.md`](../../verification/desktop/CHECKLIST.md).

## Lanes

App calls have 4 slots on each socket, and one mount holds at most 3 of them
(`one_mount_cannot_fill_the_app_lane`). A fourth call from that mount —
`mcp.callTool`, `mcp.readResource`, `mcp.sendMessage` or
`mcp.updateModelContext` — is refused `temporarily_unavailable` before it
takes a slot, so another mount can still use the lane. A refusal because the
lane itself is full does not leave the mount at that cap
(`a_lane_refusal_does_not_stick_to_the_mount`). The mount that is counted is
the one dispatch accepts: a canonical conversation id and the app reference
(`counted_mount`). A frame that does not name that is not charged to a mount.
A destructive call holds its
slot while it waits, so held calls can fill a socket's lane, but never the
lanes `conversation.read` and `conversation.answer` use, and their responses
have room of their own in the socket's response queue. `mcp.releaseApp` is a
control, so it still runs while the lane is full, and it fences a call that
is still recording its admission
(`a_release_during_admission_opens_no_review_and_issues_no_ticket`,
`a_release_on_the_control_lane_fences_a_call_still_in_admission`): that call
opens no review, and a read in the same window is issued no ticket. A socket
that goes aborts its app calls; each call's own task then withdraws its
review on record, or finishes a call already sent. The 32 gateway-wide slots
are held by those tasks, not by the socket, so a caller that reconnects
cannot start calls past them. They are not shared out by person: a gateway
serves its one owner, whose apps they all are.

The refusal lane holds one frame, and the writer sends a control frame before
a refusal. A call past the app lane, and a call past one mount's cap, each
wait for a place on that lane. While one waits, the socket still reads: a
control frame is admitted, and a further app call is held until that place is
free. A second capped call does not close the socket
(`a_mount_cap_refusal_waits_and_keeps_the_socket`). A stalled refusal does not
leave a release unread.

| # | In flight | What arrives | Effect |
| --- | --- | --- | --- |
| L1 | 4 app reads, their `mcp.releaseApp` being written | 4 further reads | each further read is `temporarily_unavailable`; each release is answered; the socket stays up |
| L2 | the same, with further reads still unread ahead of releases | those releases, and more reads than the lane | the reads are refused; the releases are answered; the socket stays up |
| L3 | one app refusal waiting because the writer is inside a control frame, and a further read is held behind it | `mcp.releaseApp` | the release is admitted before the refusal is sent; the further read is not |

## Tests

Each row above has a test, named after it:

- Policy, one per row: `crates/nessa-conversation/tests/mcp_servers/app_call.rs`
  for the pure rules, and `crates/nessa-conversation-stores/tests/conversation/app_call_policy.rs`
  for each Cedar policy id.
- Reviews: `crates/nessa-conversation/tests/conversation/app_reviews.rs`.
- The flow, each row of "A tool call" and "A resource read":
  `crates/nessa-conversation/tests/conversation/app_calls.rs`.
- Audit records: `crates/nessa-conversation-stores/tests/conversation/mcp_app_audit.rs`.
- Tickets and the route: `crates/nessa-conversation/tests/mcp_servers/resource_tickets.rs`,
  `http.rs`, and `gateway.rs` (a redeemed ticket in no log line or trace).
- Lanes over the socket: `mcp_app_lane` in
  `crates/nessa-gateway/tests/mcp_servers/gateway.rs`.
  L1 `a_burst_of_reads_and_releases_refuses_the_rest_and_keeps_the_socket`.
  L2 `releases_behind_a_burst_of_refused_reads_are_still_answered`.
  L3 `a_release_is_admitted_while_an_app_refusal_waits`.
  A second call past one mount's cap, while the writer is inside a release:
  `a_mount_cap_refusal_waits_and_keeps_the_socket`.
- Bounds and codes the schema states again:
  `crates/nessa-conversation/tests/conversation/agreement.rs` and `error_code.rs`.
- The client: `packages/nessa-client/src/presentation/mcp-apps-api.test.ts`;
  an app in its conversation, K1–K9, under
  ["Tests (client)"](#tests-client) above.
- An app in its conversation, the gateway's rows: listed under
  ["Tests (gateway)"](#tests-gateway) above; the desktop's under
  ["Tests (desktop)"](#tests-desktop).
- An app in its conversation, the SDK's rows: "The app a message names",
  each row asked by admission, restoration and a replayed record log alike,
  in `crates/nessa-agent-ports/tests/application/agent_execution/sessions/app_sources.rs`
  (A1c among them); the saved steering position in `sessions/steering_position.rs`:
  A11 (`a11_a_steering_target_and_offset_are_saved_together_or_not_at_all`,
  and round 3's repro of a steered snapshot stripped of its offset,
  `a11_a_steered_snapshot_without_its_offset_cannot_name_a_later_call`), each
  path's offset bound, the position as provider correlation, and a replayed
  injection after a failed unit;
  admission against saved turns in `sessions/manager.rs`
  (`admission_takes_only_an_app_an_observed_mcp_tool_call_drew`,
  `admission_keeps_a_calls_first_mcp_identity`, and A11's admission side,
  `admission_saves_a_steering_target_with_its_offset_or_refuses_it`), at
  every entry in `agents/messages.rs` (refused, admitted, and a retry that
  changed the writer), and at every steering entry while a turn runs in
  `scheduling.rs`, where A1b is a valid app steered natively into the turn
  that drew it (`an_app_a_running_turn_drew_is_injected_into_that_turn`);
  that no durable history holds one call as two MCP tools, so the rule has
  nothing to disagree on, in
  `no_durable_history_holds_one_call_as_two_mcp_tools`; V1–V7 in
  `crates/nessa-agent-domain/tests/domain/agent_execution/user_messages.rs`; P1–P5
  in `snapshot/semantic.rs` (P5's current-record `Corrupt`, and a record
  main wrote with no `schemaVersion` as `AnotherVersion`), and P5's other
  conversation opening in the tests of
  `crates/nessa-session-store/src/record.rs`
  (it plants the record with `append_encoded_batch`); P6 in
  `snapshot/errors.rs`, P7 in `session_storage/transcript.rs`; B1–B5 in
  `crates/nessa-acp/tests/acp/executions/prompt_content.rs`;
  B6 in `crates/nessa-agent-ports/tests/application/agent_execution/providers/session.rs`,
  and at every entry, as a text message is refused, in `agents/messages.rs`
  (`an_image_message_carrying_a_context_is_refused_by_a_model_without_text_at_every_entry`).
