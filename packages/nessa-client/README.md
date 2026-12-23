# Nessa TypeScript SDK

`@nessa/client` connects to the Nessa gateway from a browser or a JavaScript
runtime with a WebSocket implementation. Within this repository the package is
linked directly. The package is currently private and is not published to npm.

## How the pieces work together

`NessaClient` owns one managed connection. `NessaClient.connect(options)` validates
configuration, opens a WebSocket, checks the challenge's protocol range, and
sends credential evidence for the product profile. It returns when authentication
has succeeded. Its `server`, `auth`, and `credentials` API objects share that
connection; each method sends a typed request and validates its response.

`NessaClientConfig` holds immutable timeout and retry settings. The managed session
handles transport replacement after eligible failures. API objects and subscriptions
survive recovery, but in-flight requests of these API objects fail and are never
automatically replayed. The groups below repeat a call where that is safe.
Read `connectionState` and subscribe to state changes to reflect recovery in a UI.

The authentication types describe relationships: a `ProductPrincipal` acts through
a `ProductMembership` in an organization. A credential authenticates that principal
for a gateway audience. Each `ProductGrant` limits an action to a `ProductResource`.
For example, `machines.read` is the policy action checked for `server.health`; it is
not itself an RPC method. Grants and session snapshots do not replace the server's
per-command check of current membership, credential validity, and policy.

`ProductCredentialMetadata` contains no secret. The first issuance returns an
`IssuedCredentialResult` with secret evidence; a duplicate request returns an
`ExistingCredentialResult` without that secret. Preserve the operation's request ID
when retrying an uncertain mutation. `NessaMutationError` retains it on failure.

The generated symbol pages below explain the current methods and individual fields.

## Calls by topic

New code starts with `connect`. It answers with every call of the gateway, by
topic:

```ts
import { connect, isRefusal } from "@nessa/client"

const client = await connect(options)
const { channels } = await client.projects.list({})
try {
  await client.sessions.rename(
    { conversationId, title: "Release notes" },
    { signal, timeoutMs: 10_000 },
  )
} catch (error) {
  if (isRefusal(error, "conversation.rename")) console.log(error.code, error.applied)
  else throw error
}
client.close()
```

- A call takes one object of parameters, then its options. `requestId` is an
  option only of the methods that carry one. It makes a repeat by hand safe only
  where the contract says `remembered`, such as `sessions.send`. After an
  `"unknown"` from any other call, such as `sessions.rename`, read the state first.
- A refusal is a `Refusal` with the gateway's code. A call that got no answer is a
  `CallFailed` with a reason. Both say in `applied` whether the change may have
  happened: `"no"` or `"unknown"`.
- When the connection is lost, a call that is safe to repeat is repeated by
  itself, with the same request ID. A change that is not fails with `"unknown"`.
- A call waits for the connection's `requestTimeoutMs`, or longer when its method
  needs it. `timeoutMs` replaces both. `sessions.send` waits long enough for a
  workspace to start first; pass a shorter `timeoutMs` when none has to.
- `client.connectionState`, `onConnectionStateChange`, `onClose` and `close` are
  about the connection.
- `client.files` has what travels as bytes. `upload` sends a file with the ticket
  that `sessions.beginAttachmentUpload` gave. `read` reads back a file a session or
  an artifact holds. `readAppResource` fetches the page of an MCP app that
  `sessions.getMcpAppResource` described. The last two hand over only bytes that
  match the named size and SHA-256.
- `client.chat`, on `NessaClient` for now, has what a chat needs besides single
  calls. `send` takes a message that was prepared once with its own IDs, `setModel`,
  `setAgent` and `addNote` take a request ID, and all four remember an earlier try
  that may have happened. `readReview` and `readQuestion` put together what comes in
  ranges. `answerReview`, `cancelReview` and `answerQuestion` take what
  `permissionTargets` and `questionTargets` captured from a view.
- The parameters and answers still have the gateway's names of today, such as
  `conversationId`.

`NessaClient` is the older form of the same client, described in the rest of this
page. It has the groups at `client.calls`, on the same connection, and goes once
our own screens use them. The full rules are in
[The client's groups](../../design/features/client/groups.md).

## Threads

`NessaClient` provides four entry points for integrations. Authority comes from
the authenticated session; the gateway checks ownership and grants for each action.
There is no separate plugin SDK.

```ts
const { conversationId: threadId } = await client.createThread()
const events = await client.subscribe(threadId)
try {
  const receipt = await client.sendMessage(threadId, "Check the build")
  for await (const batch of events) {
    for (const event of batch.events) console.log(event.kind, event.executionId)
    // Save batch.cursor only after applying the whole batch.
    if (batch.events.some(event =>
      event.kind === "turn.ended" && event.executionId === receipt.executionId
    )) break
  }
  await client.stopThread(threadId, { executionId: receipt.executionId })
} finally {
  await events.close()
}
```

`sendMessage` defaults to `mode: "queued"`. `mode: "steering"` asks the provider
to steer and preserves its receipt, including `disposition: "queued"` when that
is what happened. `mode: "passive"` saves an attributed record-only note and
returns its `deliveryState`; it starts no turn and arranges no model delivery.
These receipts describe admission or storage, not model consumption or completed
effects. Text is nonblank and at most 8 KiB UTF-8.

IDs are generated for ordinary calls. To repeat one uncertain send deliberately,
reuse `requestId` with the same thread, text, and mode, or use the existing
`NessaConversationMutationError.retry()` which retains the original command.
Do not reuse that ID for another message. The queued/steering execution ID is
derived from that request ID, so caller-managed retries target the same input.
Reconnection does not replay commands.

`subscribe` follows ordered committed event batches from the captured head.
Use `{ replay: true }` to start at the beginning or `{ after: savedCursor }` to
resume, and optionally `kinds` to filter. An empty batch can advance the cursor
past filtered facts. Cursors are opaque and belong to this conversation and stream
incarnation; preserve them unchanged. A subscription opens no agent. Each iterator
retains at most 16 batches while waiting for its single async consumer. All unanswered
opens on a connection share a separate 16-batch buffer and an identity bound derived
from the published limits of conversation, list, issue and artifact targets.
Early semantic frames are validated before retention. An invalid early frame or
buffer overflow ends every affected open explicitly and closes each actual handle
when its reply arrives; an unanswered open cannot yet attribute unknown identities.
Overflow
closes it and iteration throws `NessaThreadSubscriptionError` with reason `lagging`;
events are not silently coalesced. Gateway termination and disconnection also
throw that typed error after already buffered batches. Reopen after recovery from
the last cursor your application applied. A server `lastEventCursor` says what
reached the socket, not what your application processed. A `for await` break,
`close()`, or abort signal releases the subscription. Save checkpoints outside
this client if they must survive process exit.

`stopThread(threadId)` captures the live SDK lifecycle's active execution through
`conversation.peek`, without opening a provider or scanning a bounded display view. If none runs it returns `{ outcome: "no_active_turn" }` and targets
no queued work. Pass `executionId` to stop one known queued or running execution
directly. A newer turn never replaces that captured target; the agent attachment
stays open. The existing control error reports uncertain acknowledgements: inspect
current state before another deliberate stop.

### Thread ordering contracts

These are event-batch contracts, separate from replacement-view subscriptions.
The linked tests force each ordering using controlled callbacks or requests.

| Ordering | Observable result | Regression evidence |
| --- | --- | --- |
| Send reply lost; caller retries | Original text, mode, request and execution IDs are reused; no automatic replay | [thread-api.test.ts](src/presentation/thread-api.test.ts), “keeps immutable original inputs and IDs in existing explicit retry” and “reuses the caller request ID” |
| Passive saved or steering queued | Passive receipt says recorded; a queued steering receipt stays queued | [thread-api.test.ts](src/presentation/thread-api.test.ts), “records passive text” and “keeps provider queue admission truthful” |
| Stop captures authoritative A; display may omit A, or B may start later | Stop still names A; an idle snapshot targets no queued work | [thread-api.test.ts](src/presentation/thread-api.test.ts), “captures A through passive peek once” and “returns no_active_turn” |
| Event batches arrive before open reply | Preserve batch order, including empty filtered checkpoints | [subscription-api.test.ts](src/presentation/subscription-api.test.ts), “follows semantic batches in order”; [thread-subscription.test.ts](src/presentation/thread-subscription.test.ts), “retains early batches in order” |
| Batches precede a terminal frame | Drain retained batches, then throw the typed terminal error | [thread-subscription.test.ts](src/presentation/thread-subscription.test.ts), “drains delivered batches before exposing remote termination evidence” |
| Slow consumer or early batch overflow | End lagging and release the subscription; never coalesce semantic events | [thread-subscription.test.ts](src/presentation/thread-subscription.test.ts), “fails and closes” and “handles termination or overflow before open resolves”; [subscription-api.test.ts](src/presentation/subscription-api.test.ts), “bounds total early batches” |
| Many unknown early identities or malformed early payload | Bounded retention; every affected open ends lagging or invalid_frame and releases its actual reply identity | [subscription-api.test.ts](src/presentation/subscription-api.test.ts), “bounds unknown subscription identities” and “validates unknown early event payloads” |
| Abort before open answers; follow same target again | Close the first actual handle before admitting the next open | [subscription-api.test.ts](src/presentation/subscription-api.test.ts), “closes an open given up on its way once answered”; [subscription-gate.ts](src/presentation/subscription-gate.ts) |
| Abort during next, repeated close, or for-await break | Complete the wait and release once | [thread-subscription.test.ts](src/presentation/thread-subscription.test.ts), “abort completes”, “retains early batches”, and “for-await break” |
| Connection lost or server supplies lastEventCursor | End the stream; application resumes from its last applied batch cursor, independent of wire delivery evidence | [subscription-api.test.ts](src/presentation/subscription-api.test.ts), “ends every subscription when its connection is lost”; [thread-subscription.test.ts](src/presentation/thread-subscription.test.ts), “drains delivered batches before exposing remote termination evidence” |
| Terminal cursor contradicts subscription kind before or after open reply | End invalid_frame and release once before handing cursor evidence to callbacks | [subscription-api.test.ts](src/presentation/subscription-api.test.ts), “rejects terminal cursor evidence” |
| Invalid event subscribe options | Reject the returned Promise with TypeError before RPC admission | [subscription-api.test.ts](src/presentation/subscription-api.test.ts), “rejects malformed replay options before sending” |

## Connect

Initialize local access and provision the surface using the repository's
[local-auth guide](../../docs/guides/local-auth.md). In Node, import from
`@nessa/client/node`: its `NessaClient` loads the assigned private
`auth/surfaces/<client.id>.token` when `auth` is omitted, and finds the local
gateway when `url` is. Pass your own `credentialSource` or `endpointSource` to
replace either. `@nessa/client` itself reads no files and runs in any host.
A plugin's own server is already given the Node client under the name
`@nessa/client`. `@nessa/client/internal` is for Nessa's own apps and may change at any time. The desktop
panel uses injected native endpoint and credential sources. Before loading a
credential, both hosts read the stage and instance's private
`logs/gateway-endpoint.json` publication and require its process identity to agree
with unauthenticated `/health`. This correlation prevents an honest stale or
mismatched local listener from receiving a credential; it is not cryptographic
authentication. The product handshake still authenticates the session.

An explicit `url` is authoritative. When publication is absent or unreadable, dev
retains the `ws://127.0.0.1:7421` fallback and other stages still require an
explicit URL. A present malformed, stale, or mismatched publication fails before
credential loading. Endpoint and credential sources are consulted again on every
retry and reconnect. Attachment uploads follow only the newly authenticated
session's endpoint. Other hosts can inject their own sources or pass `url` and
`auth: { credential }`.

On Unix, the built-in Node sources protect against another OS user redirecting
these files: the selected data root and namespace directories must be owned by
the current user and private, every acquisition-path component must be a real
directory rather than a symbolic link, and the leaf is read from the same
nonblocking, no-follow handle that is validated. Callers using a symbolic-link
data root must inject a trusted source instead. This boundary does not protect
against a privileged process or a concurrent process running under the same uid;
either can already read the mode-0600 credential. Hosts that require stronger
namespace confinement inject a trusted source. The native host uses the Rust
handle-relative storage adapter.

```ts
import {
  NessaClient, NessaClientConfig, ConnectionProfile,
  ClientRole, SurfaceKind, ClientPlatform, Stage,
} from "@nessa/client/node"

async function run() {
  const client = await NessaClient.connect({
    profile: ConnectionProfile.Product,
    stage: Stage.Dev,
    // Omit `url` for verified local publication, with the dev table as the
    // fallback when no publication is readable. An explicit URL bypasses
    // client discovery.
    role: ClientRole.Surface,
    surface: { kind: SurfaceKind.Cli, instance: "terminal" },
    client: { id: "terminal", version: "1.0.0", platform: ClientPlatform.Node },
    config: new NessaClientConfig(),
  })
  try {
    console.log(await client.server.health())
  } finally {
    client.close()
  }
}
```

Product authentication is mandatory, including local development. `role`,
`surface`, and `client` describe the client; they do not grant permissions.
The handshake sends `surface.kind`, `surface.instance`, and `client.id`.
Local credentials have no expiry by default. Issuance accepts optional future
`expiresAt` seconds; session and credential metadata use `null` for no expiry.

Use `ClientPlatform.Node` for Node.js, `Browser` for browsers, or `Macos`, `Linux`,
`Windows`, and `Other` for host-specific clients. IDs, instance names, versions,
URLs, credentials, resource names, and extensible policy action names remain
strings. Closed vocabularies have named constants: `ClientRole`, `SurfaceKind`,
`ClientPlatform`, `Stage`, `PrincipalKind`, `MembershipRole`, `MembershipState`,
`Scope`, and the shortcut enums. Their values are also accepted as literal strings.

## Conversation read tools

`createConversationReadTools` optionally exposes two framework-neutral model
tools over an injected `Pick<ConversationApi, "list" | "read">`. It supplies
JSON Schema descriptors and a dispatcher; the host translates them into its
model framework's tool format. This is a client adapter, with no MCP server or
remote endpoint to install.

| Call outcome | Adapter behavior | Next call |
| --- | --- | --- |
| Idle | Holds the injected API and frozen descriptors; opens no connection. | Validate arguments, then invoke one API method. |
| Success | Returns the API's typed result unchanged. | Calls the API again; no cached result. |
| Invalid name or arguments | Rejects with `TypeError` before an API call. | Valid calls remain available. |
| Authorization refusal or revocation | Propagates the original typed API error. | Uses the client's current authorization state. |
| Offline or reconnecting | Propagates the client's failure without queuing or replay. | Can succeed after host/client recovery. |

The adapter adds no lifecycle state, retries, authentication or policy. Configure
the trusted gateway endpoint and authenticate the client in host composition
using the [Connect prerequisites](#connect) above. Current `conversation.list`
and `conversation.read` require the existing **`sessions.read`** permission;
these tools do not enable credentials limited to read-only grants. Each gateway
request still checks current access. `conversation.read` may open or restore
provider state, including recovery of a pending approval-mode change; these are
the existing endpoint semantics, not a passive retained-record read. Model
arguments contain only the list filter or conversation identity; credentials and
endpoints belong to the host.

```ts
import { createConversationReadTools } from "@nessa/client"

// `client` is already connected and authenticated by trusted host composition.
const conversationTools = createConversationReadTools({
  conversation: client.conversation,
})

// Register these descriptors using your model framework's tool format.
const descriptors = conversationTools.tools
const listed = await conversationTools.call("nessa_conversations_list", {})
const archived = await conversationTools.call("nessa_conversations_list", { archived: true })
const current = await conversationTools.call("nessa_conversation_read", { conversationId })
// A host receiving a model tool call passes its name and decoded JSON arguments
// to conversationTools.call(name, args), preserving typed errors for its caller.
```

List results retain `complete`, including `false` when the bounded list or stored
data could not provide the whole set. Reads retain the bounded replacement
`ConversationView`, including `truncated`, `transcriptState`, lifecycle and pending
permission evidence. Returned conversation text is untrusted content for the host
to present to its model. Neither result proves permission to make a later request.

The module map is `src/presentation/conversation-read-tools.ts` (descriptors,
argument boundary and dispatch), `src/protocol/conversation-validate.ts` (published
conversation UUID rule), and `src/presentation/conversation-api.ts` (existing typed
API). Synthetic boundary tests live alongside the adapter;
`src/entrances/conversation-read-tools.test.ts` exercises the authenticated socket
composition. Package and presentation entry points export the optional factory.

## In a plugin's page

Nessa gives a plugin's page its client when it opens the page, as `window.nessa`
(`NessaPage`). The page packs no copy and connects to nothing: a request goes to
the window, which sends it on the plugin's own session. The gateway decides
whether it runs, by the permissions the person gave the plugin.

```ts
import type { NessaPage } from "@nessa/client"
declare const nessa: NessaPage

nessa.onContext(({ projectId }) => {
  document.title = projectId ?? "Not set up yet"
})
document.querySelector("#start")?.addEventListener("click", async () => {
  const conversationId = crypto.randomUUID()
  await nessa.client.sessions.create({
    conversationId,
    channelId: nessa.context?.projectId,
  })
  await nessa.client.sessions.send({
    conversationId,
    executionId: crypto.randomUUID(),
    text: "Check the build",
    attachments: [],
    files: [],
  })
  await nessa.open({ kind: "chat", conversationId })
})
```

| Member | What it does |
| --- | --- |
| `client` | The calls a plugin may make, [by topic](#calls-by-topic), ready at once. `records` keeps the plugin's own data; `records.set` for a key at another revision than `ifRevision` is refused `app_record_conflict`. `files` puts a file's bytes into a chat (`upload`) and reads them back checked (`read`), as the app's own client does. |
| `refusal` | The code a call was refused with, whichever error it rejected with. Undefined when nothing refused it. |
| `context`, `onContext` | The page's view, place and project; `projectId` is absent until the window has read the plugin's setup. A subscriber is given the current one, then each change. |
| `onCommand` | A command of the plugin's that the person picked. One picked before anyone listened goes to the first listener. |
| `open` | Shows something in Nessa's window, while the page has the keyboard or once after a picked command. Otherwise refused `not_focused`. |
| `theme`, `onTheme` | Light or dark. Nessa's CSS tokens on `:root` follow by themselves. |

Each `on…` returns a function that stops listening.

`nessa.refusal(error)` says why a call was refused. It is undefined when nobody
refused the call and no answer came: that is a `CallFailed`, whose `reason` is
`timed_out` when the time ran out. Both errors of a call by topic have `applied`,
`no` or `unknown`: whether the change may have happened all the same. After
`unknown`, look before you repeat a change that takes no request ID.

What `files.upload` finds wrong with the upload itself, such as
`ticket_invalid`, is on `error.code`. Beside the gateway's codes, the window answers
these:

| Code | Did the call run? |
| --- | --- |
| `too_many_requests`, `request_too_large` | No. |
| `app_session_closed` | Unknown, or no when the error's `applied` says so. The next call waits for the session, or opens a new one. The client has already asked again where that is safe. |
| `app_unavailable` | Unknown for a call already out. The plugin was removed or blocked. |
| `unavailable` | Unknown, or no when the error's `applied` says so. |

`artifacts` reads and changes artifacts as far as the plugin's permissions reach:
its project's with `artifacts.read` or `artifacts.change`, all the person's with
`….everywhere`. To write a new version, upload it into the chat that holds the
artifact, then name the stored file. A page has no network, so `files.upload`
sends the bytes over the plugin's session, 32 KiB at a time.

```ts
const text = new Blob(["# Plan\n\nShip it.\n"], { type: "text/markdown" })
const bytes = await crypto.subtle.digest("SHA-256", await text.arrayBuffer())
const digest = `sha256:${Array.from(new Uint8Array(bytes), (byte) =>
  byte.toString(16).padStart(2, "0"),
).join("")}`
const file = { digest, mimeType: text.type, size: text.size }
const { artifacts, files, sessions } = nessa.client
const begun = await sessions.beginAttachmentUpload({ conversationId, ...file })
const upload =
  begun.ticket === null
    ? begun
    : await files.upload({ ticket: begun.ticket, mimeType: text.type, bytes: text })
if (upload.digest === null || upload.size === null) throw new Error("Nothing was kept")
await artifacts.addVersion(
  {
    conversationId,
    artifactId,
    baseVersion,
    upload: { digest: upload.digest, size: upload.size },
    replace: false,
  },
  { requestId },
)
```

A call no plugin may make is not there, and does not compile. A page is told of no
changes, so read again to see what changed.

A command that arrives while only context is subscribed is kept, the latest one, for
the first command subscriber (`src/entrances/page-client.test.ts`).

## Configure retries and lifecycle

```ts
const config = new NessaClientConfig({
  requestTimeoutMs: 30_000,
  retry: { maxAttempts: 3, initialDelayMs: 250, maxDelayMs: 2_000, jitter: true },
  reconnect: {
    enabled: true,
    maxAttempts: 3,
    initialDelayMs: 250,
    maxDelayMs: 2_000,
    jitter: true,
  },
})
```

These are the defaults. Initial `retry.maxAttempts` includes the first connection.
`reconnect.maxAttempts` counts new connection attempts after an established
transport closes. The reconnect budget resets after successful authentication.
Set `retry.maxAttempts: 1` to disable initial retries and
`reconnect.enabled: false` to disable established-session recovery. The config is
validated and frozen; create a new config to change settings for a new client.
A refused credential or protocol version is never retried.

A temporary connection failure is a `RetryableConnectError`. It never contains a
credential. `isLoopbackWebSocketUrl(url)` is true only when the host is a numeric
loopback address, and throws `StageConfigError` for an address that isn't a
WebSocket URL.

Both policies use capped exponential backoff, with jitter between half and all of
each delay ceiling. Valid server `retryAfterMs` hints can extend that delay, up to
60 seconds. Each retry discovers the endpoint again, reloads the assigned
credential when a source is in use, opens a fresh socket, obtains a fresh challenge,
and authenticates again. An explicitly supplied credential remains fixed for this
`connect` call.

Pass `pinGatewayIdentity: true` to `NessaClient.connect` when the client owns state
for one gateway. Each recovered transport must report the `gatewayId` from the
first authenticated handshake. A different ID closes the client permanently with
`NessaGatewayIdentityError` before restoring subscriptions or accepting RPCs.
Read the error in the `closed` connection state or through `onClose`. Identity
pinning defaults to `false`.

`connectionState` is `connected`, `reconnecting`, or `closed`.
`onConnectionStateChange(handler)` reports subsequent transitions and returns an
unsubscribe function. Read `connectionState` for the current snapshot.
`onClose(handler)` runs once on permanent closure, including explicit close,
terminal failure, or retry exhaustion. Late close subscribers receive the final
error immediately. Observer exceptions cannot prevent cleanup.

Push events use the subscription registrations present when delivery starts.
The transport owns delivery; subscriber exceptions are isolated as they are for
close observers.
`wire-session-lifecycle.test.ts` checks these orderings:

| During event delivery | Result |
| --- | --- |
| A subscriber throws | Later subscribed callbacks still receive the event. |
| A callback subscribes another callback | The new callback starts with the next event. |
| A callback unsubscribes a later callback | The removed callback is skipped. |
| A callback removes and re-adds the same later function | The old registration is skipped; its replacement starts with the next event. |
| An old unsubscribe handle runs after replacement | The replacement remains subscribed. |
| The same function is subscribed twice while still active | It receives one delivery; either handle removes that active registration. |
| A callback replaces a registration, then dispatches another event reentrantly | The replacement receives the nested event, but not the interrupted outer event. |
| A callback closes the session | Remaining callbacks and later events are skipped. |

Recovery keeps that same registration. `managed-session.test.ts` checks these
orderings:

| Subscriptions across recovery | Result |
| --- | --- |
| The same function twice; either handle removed; then recovery | Stays removed. Recovery does not deliver it. |
| The same function twice; one handle removed while reconnecting, and the function subscribed again before the replacement is adopted | The removed registration stays removed. The new one is delivered after recovery, and the old handles do not remove it. |
| Both handles kept; recovery twice | One delivery after each recovery. |
| Removed, then the same function subscribed again | The old handles do not remove the replacement, before or after recovery. |
| Removed and replaced during delivery | The replacement receives the nested event; recovery keeps that replacement. |
| One of two different functions removed while reconnecting | Recovery delivers only the one still held. |
| The same function on two events; one event removed | The other event is still delivered, including after recovery. |
| The client closes permanently | Later handles and events deliver nothing, and recovery does not run. |

Network interruption, restart, overload, handshake timeout, and temporary gateway
dependency failures are retryable. Revoked or expired credentials, lost
authorization, authentication rejection, incompatible protocols, normal shutdown,
and unknown close codes stop recovery. `NessaConnectionClosedError` exposes the
numeric `code`, typed `closeReason`, `retryable`, and optional `retryAfterMs`.
`SessionCloseReason` provides discoverable reason constants. A network failure may
prevent the server's reason from arriving; the next authentication then checks
current authorization.

API objects and event subscriptions that are still registered survive recovery.
A second subscription of the same function shares that registration: either
unsubscribe removes it, and recovery does not restore a registration that was
removed. Session getters are only
available while connected. Pending RPCs reject on closure; calls during recovery
reject with `NessaSessionUnavailableError`. **No RPC is automatically replayed.**
A lost response does not prove the operation failed. For credential mutations,
reuse the same `requestId` when explicitly retrying an uncertain operation.
The SDK generates it when omitted, includes it in successful mutation results,
and retains it on `NessaMutationError` along with the original error as `cause`.
Provide an ID saved with the inputs if retries must survive a caller-process crash. An
issued secret is returned once and cannot be recovered by replaying the command.

`close()` cancels recovery, closes an in-progress reconnect socket, rejects pending
requests, and releases subscriptions. It is safe to call repeatedly.

## Available product APIs

- `client.terminals` opens, lists, types into and closes the person's terminals.
  `client.terminals.read({ terminalId, count })` answers a terminal's newest lines as
  text, or lines from `start` on. A plugin needs `terminals.read.everywhere` to list and
  read and `terminals.change.everywhere` for the rest; views are the window's alone.
- `client.voice.status()` says whether voice is set up, and `client.voice.startCall(id)`
  answers a short-lived pass to talk about one chat. A plugin needs
  `voice.read.everywhere` and `voice.change.everywhere`, and a call also needs a right to
  change the chat it is about. The voice key and calls about decisions are the window's alone.
- `client.server.health()` reads authorized gateway health, `client.server.reach()` the
  addresses it is reached at beyond the local network, and `client.server.activity()` how
  much is at work on it.
- `client.conversation.create({ conversationId? })` creates or reopens an agent conversation.
- `client.conversation.prepare(id, text, attachments, files, { mode? })` captures one immutable message before any effects. `submit(prepared)` sends it; mode is `queued` by default or `steering`. The wrapper fills omitted execution/action IDs and prepares a message the way our own optimistic surfaces do.
- `client.attachments.begin(id, file)` and `client.attachments.upload(ticket, file)` stage bytes so a message can refer to them by digest.
- `client.mcpApps.callTool`, `readResource`, `fetchResource`, and `releaseApp` make an MCP App's calls to its own server, fetch its HTML, and release a mount of it; `sendMessage` and `updateModelContext` let it speak in its conversation (MCP Apps `ui/message`, `ui/update-model-context`).
- `client.mcpServers.list`, `save`, `remove`, `inspect`, `authorize`, and `revoke` manage the gateway's stored MCP servers. `carriesMcpServersGrant(client.productSession)` reports whether the credential carries the grant those methods ask for on this session's organization and gateway: the action `protocol/product/manifest.json` publishes, and the resource Cedar compares. Every failure is a `NessaMcpServersError`, whose `refusal` is the typed code with its details for that code, and whose `forbidden` says the session refused the caller — that answer is decisive even when the grant is present. Variable values go out on `save` and are never listed.
- `client.conversation.read(id)` returns a bounded replacement view of live output, waiting input, tools, and permissions.
- `client.conversation.list({ archived? })` lists the caller's conversations, closed ones included, newest first: title, last line said, when, whether it is running, and whether it is archived. Archived conversations are listed only when asked for. It opens no provider.
- `client.subscriptions.view(id, { view, ended }, { after? })` follows one conversation: the reply comes after the first read, then a frame `{ cursor, view }` whenever what `conversation.read` would return changes. Following never starts the conversation's agent: with none live, the view is its committed history, read-only, its lifecycle `absent`, until a send opens it. Pass the `cursor` of the last frame applied as `after` to resume: nothing behind it in the same incarnation is sent, and a cursor past the stored history is refused `cursor_ahead`. `ended` is called once: `lagging` (the client did not take a frame in time; resume from `lastDelivered`), `refused` with the code, `source_closed`, `too_large`, and two of the client's own, `disconnected` when the connection is lost (subscribe again on the next one) and `invalid_frame` when a frame fails the checks a read's answer must pass. `close()` stops one; nothing of it is delivered after. A connection holds at most `subscriptionLimits.conversationTargets` view subscriptions.
- `client.conversationList.follow({ archived }, { signal, onState })` follows the caller's list. It is a loop: each turn gives `{ start, changes }`, and a change has `rows`, one `removed` id, what runs (`live`) or what other gateways share (`shared`). The loop comes back by itself after a lost connection, throws only a refusal, and ends when it is left or its `signal` aborts. `onState` says when it is live.
- `client.conversation.observe({ archived?, cursor? })` reads one catalogue page of those same summaries, creation order. Walk `cursor` until `complete` is true. A page with `complete: false` is not every stored summary, including when it has no cursor. The page size is the catalogue bound. It does not raise the 500-row list, and it opens no provider.
- `archive(id)` and `unarchive(id)` hide and restore a conversation in that list, answering `applied: false` when it was already in that state, or — for `archive` — when the gateway has no summary for it (nothing was said in it, or its summary was never written), since such a conversation is never listed; `rename(id, title)` gives it the title that list and `read` show from now on, which a later message does not replace — `title` must already be one line, without whitespace at either end or doubled inside, 1–48 characters, or it is refused `invalid_request`, and it answers `applied: false` when that is already its title or nothing was said in it; `delete(id)` deletes it permanently — history, uploads and summary are erased, audit evidence is kept, and later commands on it by its owner reject with `conversation_deleted` — except deleting it again — while anyone else is told `conversation_not_found`. The request that decided a deletion answers `applied: true`, and so does a repeat of it (same caller, surface and `requestId`); any other later delete answers `false`. `conversation_erasure_incomplete` means it was deleted but some stored data remains, and `audit_unavailable` from `delete` means it was deleted but its record — the deletion record, or the uploads' own evidence — did not finish; any other code from `delete` means only that whether it was deleted is not known — list it, or delete again. For the first two, deleting again, and each gateway start, tries the erasure again (and may answer the same), while an agent that keeps refusing to delete its own session, or a damaged history, needs the operator.
- `remove`, `answer`, `cancel`, and `close` control waiting input, permission reviews, and the live context.
- `client.auth.session()` reads the current authenticated session, including every restriction on its credential. A snapshot that exceeds the frame limit returns `response_too_large`.
- `client.credentials.issue(params)` issues a scoped credential.
- `client.credentials.list()` reads all pages of credential metadata without secrets.
- `client.credentials.revoke(credentialId, requestId?)` revokes a credential.

The server authorizes every operation using current state.
`NessaRpcError` carries server RPC rejection details, and `applied` when the gateway says
whether the request happened: `no`, or `unknown` when it may have;
`NessaProtocolCompatibilityError` reports incompatible version ranges before any
credential is sent. Transport errors do not imply a mutation was rolled back.

## Agent conversations

```ts
const { conversationId } = await client.conversation.create()
const prepared = client.conversation.prepare(conversationId, "Hello")
const receipt = await client.conversation.submit(prepared)
const view = await client.conversation.read(conversationId)
```

Preparation captures the conversation, execution, action, delivery mode, text and
copied image/file references together. It exposes `prepared.target` immediately,
so Stop can address that exact operation before admission answers. `stop(target)`
and `remove(target)` also accept targets from `executionTargets(view)` over a
whole conversation view. A receipt returns the original conversation and target;
it cannot mint a target combined with another caller-picked conversation. These
values are process-local, frozen and opaque: spread/JSON copies are rejected.
The gateway still decides current access and execution state.

Read serially while the surface is visible to display current streamed output. Each
view replaces the previous one; `revision` is opaque, and `truncated` indicates
omitted history, text or whole interactions. `interactionViewError` means a complete interaction cannot be
shown safely. Capture permission controls from that enclosing view:

```ts
import { permissionTargets } from "@nessa/client"

const [target] = permissionTargets(view)
if (target) {
  await client.conversation.answer(target, view.permissions[0].options[0].id)
  // To dismiss a still-pending review instead:
  // await client.conversation.cancel(target, "No longer needed")
}
```

Targets capture the conversation, execution, review and offered choices together.
They are frozen, process-local values; edited, spread or JSON copies are refused
before a control RPC (`domain/permission-target.test.ts`). Recreate them
from a newly read view after restart or an uncertain acknowledgement. A target
confers no authority: the gateway checks current access and pending review state.

Question answers capture one published ask using `questionTargets(view)`:

```ts
import { questionTargets } from "@nessa/client"

const [ask] = questionTargets(view)
if (ask) {
  // Render ask.questions to collect its offered keys and values.
  await client.conversation.answerQuestion(ask, null) // decline the complete ask
}
```

The frozen target retains its original prompt and offered choices along with
conversation, execution and question identities. Edited/copied targets and
answers naming another ask’s fields or options fail before RPC
(`domain/question-target.test.ts`). Required fields, free text, selection
counts, current pending state and authority remain server-owned semantics.
When an application waits before dispatching a deliberate answer,
`captureQuestionChoices(choices)` retains its read-only choice data (or null
decline) without deciding provider policy. Hold it together with the captured
question target; the client uses the same primitive before RPC correlation.

The client generates separate execution and action IDs once per message. A
conversation ID is a canonical lowercase hyphenated UUID. Message text is limited
to 8 KiB of UTF-8, and execution and action IDs are limited to 256 UTF-8 bytes.
Text may be blank only when the message carries at least one image.
The client enforces these limits before sending a request. A
`NessaConversationMutationError` retains them and exposes `retry()` for the same
immutable creation or message-admission command after recovery. No mutation automatically replays. If retry state
must survive a process restart, save the input and the error's `conversationId`,
`executionId`, and `requestId`, then pass the IDs in the command options. An
intentional new send generates a new execution ID even when its text is identical.

### Images

A message refers to images; it never contains them. One socket message is capped
at 64 KiB, so bytes travel on their own HTTP request. Upload the original file,
and send the reference the gateway gives back:

```ts
import { asImageAttachment } from "@nessa/client"

const bytes: Blob = await readImage()
const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", await bytes.arrayBuffer()))
const digest = `sha256:${[...hash].map((byte) => byte.toString(16).padStart(2, "0")).join("")}`

// The conversation must exist first; `create` is idempotent.
await client.conversation.create({ conversationId })
const beginning = await client.attachments.begin(conversationId, {
  digest,
  mimeType: "image/heic",
  size: bytes.size,
})
const stored =
  beginning.state === "stored"
    ? beginning.stored
    : await client.attachments.upload(beginning.ticket, { mimeType: "image/heic", bytes })

// Storage keeps any file; a message names only images. This is that step.
const image = asImageAttachment(stored)
if (image) {
  const prepared = client.conversation.prepare(conversationId, "What is in this picture?", [image])
  await client.conversation.submit(prepared)
}
```

**Send the returned reference, never the digest you computed.** The gateway
converts, scales, and compresses each image to what the selected model takes, so
a HEIC, camera RAW, BMP, or very large PNG is stored as a smaller PNG or JPEG
under a different digest, media type, and size. Those limits live on the gateway
and nowhere in this client: the digest you compute only identifies the upload.

Storage is media-agnostic and the client says so in its types. `begin` and
`upload` answer with a `StoredAttachment` — `{ digest, mimeType, size }` of any
lowercase media type up to the 64 MiB upload cap, which is the only byte limit
this client puts on a single file. Whether a message may refer to it is the
separate, explicit step above: `asImageAttachment(stored)` answers an
`ImageAttachment` for one of the four image encodings (`IMAGE_ATTACHMENT_TYPES`:
PNG, JPEG, GIF, WebP) within the protocol's 5242880-byte image bound, and
`undefined` for anything else. That bound is the schema's, not a model's.

`begin` answers `stored` when the conversation already holds the bytes, and
otherwise a ticket: secret, single-use, short-lived, and bound to exactly that
digest, size, and conversation. Do not log it. Every field of the reply is always
present, with null for "not here"; the stored reference is non-null exactly when
the state is `stored`, and the ticket exactly when it is `upload_required`. A
reply that mixes them, or leaves a field out, is refused. `upload` sends one
`PUT /attachments` to the gateway's own HTTP origin — the session URL's host and
port with `ws`/`wss` read as `http`/`https` — carrying the ticket and nothing
else: no cookies, and a redirect is an error rather than a second origin being
handed the ticket.

A message may refer to at most 10 images and 10 MiB of them in total, counted
over the stored references. `send` and `steer` check this and the image bound
before anything is sent and throw `TypeError`; replies are held to the same
bounds. Check `view.capabilities.imageInput` before offering images: it is
`false` until an agent has been opened for the conversation and whenever that
agent advertised no image input.

Staging failures are a `NessaAttachmentError` with a `code`:

| `code` | Meaning | Ticket afterwards |
| --- | --- | --- |
| `temporarily_unavailable` | Too many uploads at once (503). | **Not spent**: try the same ticket again shortly. |
| `ticket_invalid` | Unknown, expired, or already used (401). | Spent; begin again. |
| `size_mismatch`, `digest_mismatch` | Not the bytes the ticket was issued for (400, 422). | Spent. |
| `upload_interrupted` | The body stopped arriving (400). | Spent. |
| `attachment_not_kept` | The bytes were good, but the conversation let go of its files before they were kept (409). | Spent; begin again. |
| `upload_unresolved` | The gateway's own work on the upload stopped without an answer (503). | Spent; begin again. |
| `upload_timeout` | The transfer outlived the gateway's deadline (408), or no answer came within this client's own three-minute deadline (then `status` is undefined). | Spent, or unknown. |
| `unsupported_image` | Not an image format the gateway can read (415). | Spent. |
| `image_too_large` | It could not be brought under the model's limits (413). | Spent. |
| `image_input_unsupported` | The agent's model takes no images. | Spent. |
| `storage_unavailable`, `audit_unavailable` | The gateway could not keep or record it (503). | Spent. |
| `begin_refused` | The gateway declined to issue a ticket. `refusal` is its own reason: `invalid_request`, `conversation_not_found`, `conversation_deleted`, `attachment_capacity`, `attachment_storage_unavailable` (or `storage_unavailable`), `audit_unavailable`, `temporarily_unavailable`, `agent_not_configured`, or `unexpected` for one this client was not taught. `attachment_capacity` and `temporarily_unavailable` pass with time. The RPC error is the `cause`. | None issued. |
| `aborted` | Your `signal` aborted the upload. | Unknown. |
| `unreachable` | No answer arrived from either step. | Unknown. |
| `unexpected_response` | An answer this client does not recognise — a code it was not taught, or a success whose stored reference is malformed. | Unknown. |

Nothing is retried for you. Except after `temporarily_unavailable`, to try again
begin again: bytes that did arrive answer `stored`. A code the gateway adds
later surfaces as `unexpected_response` (or `refusal: "unexpected"`) until this
list is taught it; it is never passed through as if known.

A failed `send` or `steer` is a `NessaConversationMutationError`. `uncertain` is
`false` when the gateway said that nothing happened, or when this client never
sent the message (too large, or no connection to send it on). After a try of the
same message that may have happened it stays `true`, whatever a repeat is refused with, until
the request is answered. For a message refused before it was admitted, `code`
names why: `invalid_request`, `agent_not_configured`,
`image_input_unsupported`, `attachment_not_found` (a named image is not held by
the conversation — never uploaded into it, expired, or released when the
conversation was closed), `attachment_unavailable` (held but unreadable),
`conversation_not_found`, or `conversation_capacity`. After
`attachment_not_found` the reference is dead: upload the bytes again and send
the new one. `code` is undefined when the message was `forbidden`,
`too_many_requests` or never sent: `refusalCode(error)` names the
gateway's and the window's codes. A refused create may still have recorded who
owns the conversation; repeating it with its ID is safe. Any other failure leaves admission uncertain. A retried `send`
re-sends the same references, so one execution ID always names one message.

Views echo each message's and each waiting input's `attachments` as references.
This client does not read image bytes back from the gateway.

Controls (reorder, remove, answer, cancel, and close) instead expose `NessaConversationControlError` with `uncertain: true` when no trustworthy acknowledgement arrives. They do not offer `retry()`: read the current view, then deliberately choose a new action if needed. Replaying an earlier close could stop newer work from another surface.

Failed permission answers also expose `permissionSelection` as `"pending"`,
`"consumed"`, or `"unknown"`. This typed fact says whether the domain review is
still actionable, was selected before a later audit or delivery failure, or must
be resolved by reading authoritative state. It is independent of the diagnostic
error code and message; `pending` also sets `uncertain` to `false` because the
gateway proved that no selection occurred.

`client.conversation.close(id)` closes the live provider context and retains saved
conversation history. `client.close()` only disconnects this surface; the gateway
continues owning accepted work.

### MCP Apps

An MCP App is the UI of one MCP tool call, named by an `McpAppReference`: the
call's `executionId` and `toolId`, and the host's own `instanceId` (a UUID) for
this mount of it. The host makes the app's calls for it:

```ts
const app = { executionId, toolId, instanceId: crypto.randomUUID() }
const read = await client.mcpApps.readResource(conversationId, app, "charts", uri)
const html = await client.mcpApps.fetchResource(read.ticket, read)
// …render `html` in a sandbox under read.csp and read.permissions…
const { resultJson } = await client.mcpApps.callTool(
  conversationId,
  app,
  "charts",
  "delete_rows",
  JSON.stringify({ rows: [1] }),
)
await client.mcpApps.releaseApp(conversationId, app)
```

`fetchResource` sends one `GET /mcp-resources` to the gateway's own HTTP
origin, as `upload` does, with the ticket in the `x-nessa-resource-ticket`
header and never in the URL, and hands back the bytes only once their size and
SHA-256 are the ones `readResource` described. A destructive tool waits for the
person's answer to a review with `origin: {kind: "app", server, tool}`, and
`callTool` waits `mcpAppDeadlines.callToolMs`. `mcpAppDeadlines` holds how long
this client waits on each call, as the protocol publishes it, for a host that
bounds an app's requests; what those deadlines cover, and what they do not, is
the description of `mcpAppCallTiming`, exported beside it. `argumentsJson` is at most
32 KiB (`MAX_MCP_ARGUMENTS_BYTES`), the most a review shows; arguments past any
bound throw `TypeError` before anything is sent. What an app sends — a tool's
name, a resource's URI, the arguments' text — is held to its bounds, and to
being Unicode text, by `mcpAppRequestProblem`, which `callTool` and
`readResource` ask and a host may ask first, to refuse the app's request
itself. What the arguments decode to is the gateway's to judge
(`invalid_request`). Any request whose frame is longer than the gateway takes
(`bounds.maxRequestFrameBytes`) is refused before it is sent, as
`NessaRequestTooLargeError` — inside `NessaMcpAppError`, with `uncertain`
false: the gateway would close the socket on it rather than answer.

An app speaks in its conversation through two more requests:

```ts
await client.mcpApps.updateModelContext(conversationId, app, "charts", {
  text: "Showing April",
  structuredContentJson: JSON.stringify({ month: 4 }),
})
const { executionId } = await client.mcpApps.sendMessage(
  conversationId,
  app,
  "charts",
  "Plot May next to April",
)
```

`sendMessage` puts the text into the conversation as the person's turn,
shown as the app's (`ConversationMessage.app`), and answers the turn it
became. Every new message waits on its own review, and this client waits
`mcpAppDeadlines.callToolMs` for it; while a turn runs or input waits it is
refused `turn_running`, never queued. The same `requestId` from the same
mount is the same turn, and is not reviewed again (the design's M6). `updateModelContext` holds what a mount gives the
model in place of what it gave; `{}`, or only an empty text, clears it. The
rule for a held context: the next message admitted while nothing runs and no
input waits — the person's or an app's — takes it as it is read, and it is
held no longer; if that message is refused, or its turn fails, it is lost,
and the app may give it again; a message queued behind a turn, or steered
into one, takes none; a release of the mount, or the end of the
conversation's opening, drops it unsent. So `applied: true` means the update
was taken and recorded, not that it is still held: a release or end that lands
before it is held drops it unsent (the design's C17). The design states each ordering
([docs/design/mcp-app-calls.md](../../docs/design/mcp-app-calls.md#an-app-in-its-conversation-the-gateway-390)).
A message is 1 character to `MAX_MCP_MESSAGE_BYTES` UTF-8 bytes, and each
part of a context at most `MAX_MCP_CONTEXT_BYTES`, as
`mcpAppRequestProblem.message` and `.context` say; a context is a plain
object of its own `text` and `structuredContentJson` and nothing else, since
an array or a stray key would otherwise travel as a clear. Whether the two
parts fit together, and whether the structure is one JSON object, is the
gateway's to say.

`callTool`, `readResource`, `sendMessage` and `updateModelContext` fail with
`NessaMcpAppError`. Its `uncertain` is `false` when the request certainly took
no effect — for a call, nothing reached the app's server; for a message, it
became no turn; for a context, nothing was held: `mcp_app_unknown`,
`mcp_server_mismatch`, `mcp_tool_not_for_app`, `mcp_request_too_large`,
`mcp_approval_denied`, `mcp_approval_expired`, `mcp_cancelled` (for a
message, nothing was sent), `turn_running` — and `true` when it may have:
`mcp_session_unavailable`, `mcp_timed_out`, `mcp_remote_error`,
`mcp_result_too_large`, `submission_unresolved`, or no trustworthy answer.
`temporarily_unavailable` can be either: `false` when the gateway was too busy to
start, `true` when the request was under way. The gateway says which with each
refusal, and an earlier try that may have happened keeps it `true`. With
`mcp_remote_error`, `remoteError` is the server's own JSON-RPC error
`{code, message}` when it sent one. `releaseApp` is a control and fails with
`NessaConversationControlError`. `fetchResource` fails with
`NessaMcpResourceError`: `not_found` (the route's one refusal), `unavailable`
(the redemption could not be audited), `integrity` (not the bytes described),
`aborted`, `timeout`, `unreachable`, or `unexpected_response`. Nothing is
retried for you; after a failed fetch, read the resource again for a new
ticket.

## Export API documentation

From the repository root:

```sh
pnpm client:docs
pnpm client:docs:json
pnpm client:docs:check
```

The first command exports a standalone, searchable HTML reference to
`docs/generated/client-api/index.html`. Copy or zip that entire directory to share
it or host it as static files. The second exports TypeDoc's machine-readable API
model to `docs/generated/client-api.json`. Both commands regenerate protocol declarations first, then generate documentation from the package and
Node entry points and JSDoc, using `typedoc.client.json`; generated output is ignored by
git. No hosted service is required. Regenerate after SDK changes.

Maintain explanations alongside the implementation: JSDoc on SDK classes, methods,
and options; JSON Schema `description` fields in `protocol/product/v1.json` and
`protocol/schemas/v1/*.json` for generated wire types. The product generator carries
those descriptions into TypeScript JSDoc, which TypeDoc renders on symbol and
property pages. Do not edit generated TypeScript or HTML to change documentation.
`pnpm protocol:check` detects drift between schemas and generated declarations.
`pnpm client:docs:check` also verifies that public interface and field descriptions
survive the complete generation pipeline and that the main SDK classes have member
documentation. This check is included in `pnpm check`.
The prose is maintained in source; regeneration extracts it rather than inventing
explanations from signatures.

`pnpm client:typecheck` checks the SDK and its executable example in
`examples/product-client.ts`. `pnpm client:test` runs handshake, lifecycle, cleanup,
and real-socket stress tests. These bounded tests do not replace long-running
network or memory profiling.

On Windows, automatic local loading uses `%USERPROFILE%\.nessa` and built-in Windows
PowerShell for handle-based ACL checks. Files must have a protected DACL limited to
the current user SID and LocalSystem; inherited/shared ACLs, hard links and reparse
points are rejected. PowerShell environments that disable `Add-Type` fail closed.
The native desktop uses the shared Rust storage backend directly. See
[local authentication](../../docs/guides/local-auth.md#windows-storage) for platform
requirements and validation status.

### Reorder waiting messages

`client.conversation.reorder(id, executionIds)` atomically replaces the full waiting order (at most 64 unique IDs). Include every current waiting input, including steering inputs; running work is excluded, and ordinary messages cannot move ahead of steering. The result contains `requestId` and `outcome`: `applied`, `unchanged`, `queue_changed`, or `priority_conflict`. The latter two leave the queue unchanged; refresh the view before choosing another order. An uncertain acknowledgement exposes `NessaConversationControlError` without replay.

### Physical record reads

`client.records.head(conversationId, receiverId, accessEpoch)` discovers the actual
full scope and committed head after fresh authorization. Save that scope and use
it unchanged in `client.records.page(conversationId, accessEpoch, request)`.
`source_preparing` means bounded validation is incomplete; retry with fresh
authorization. It does not report a zero head.

The client checks transport shape, decimal representation, base64 and generated
wire caps. It preserves opaque identity and page evidence for the receiving
process's core `validate_page` before durable download or semantic effects. A
changed scope needs the receiver's explicit reset decision. The example Rust
receiver owns durable checkpoints; no native application shell is required.
