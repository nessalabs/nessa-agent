# Nessa TypeScript SDK

`@nessa/client` connects to the Nessa gateway from a browser or a JavaScript
runtime with a WebSocket implementation. Within this repository the package is
linked directly. The package is currently private and is not published to npm.

## How the pieces work together

`connect(options)` checks the configuration, opens a WebSocket, checks the
challenge's protocol range, and sends credential evidence for the product profile.
It answers once authentication has succeeded, with a client that has every call of
the gateway [by topic](#calls-by-topic). All of them share that one connection. Each
call sends a typed request and checks its answer.

`NessaClientConfig` holds immutable timeout and retry settings. After an eligible
failure the client opens a new connection by itself, and the same client goes on
over it. Read `connectionState` and subscribe to its changes to show recovery in a UI.

The authentication types describe relationships: a `ProductPrincipal` acts through
a `ProductMembership` in an organization. A credential authenticates that principal
for a gateway audience. Each `ProductGrant` limits an action to a `ProductResource`.
For example, `machines.read` is the policy action checked for `gateway.getHealth`; it is
not itself an RPC method. Grants and session snapshots do not replace the server's
per-command check of current membership, credential validity, and policy.

`ProductCredentialMetadata` contains no secret. The first issuance returns an
`IssuedCredentialResult` with secret evidence; a duplicate request returns an
`CredentialsIssueResult` without that secret. Pass your own `requestId` when you
may have to repeat an uncertain one.

The generated symbol pages below explain the current methods and individual fields.

## Calls by topic

`connect` answers with every call of the gateway, by topic:

```ts
import { connect, isRefusal } from "@nessa/client"

const client = await connect(options)
const { channels } = await client.projects.list({})
try {
  await client.sessions.rename(
    { sessionId, title: "Release notes" },
    { signal, timeoutMs: 10_000 },
  )
} catch (error) {
  if (isRefusal(error, "sessions.rename")) console.log(error.code, error.applied)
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
- `notAllowedDetails(error)` says why a program with a plugin's key was turned down:
  `{ missing: "issues.change" }` names the right to ask the person for, and
  `{ closed: true }` means that no key opens the call. `connection.get` answers with the
  methods the connection may call now.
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
- `client.chat` has what a chat needs besides single calls. `send` takes a message that was prepared once with its own IDs, `setModel`,
  `setAgent` and `addNote` take a request ID, and all four remember an earlier try
  that may have happened. `readReview` and `readQuestion` put together what comes in
  ranges. `answerReview`, `cancelReview` and `answerQuestion` take what
  `permissionTargets` and `questionTargets` captured from a view.
- The parameters and answers still have the gateway's names of today, such as
  `sessionId`.

- `client.sessions.follow`, `followView`, `followTurnView` and `followList`, `client.agents.follow`,
  `client.artifacts.follow` and `followKeptPages`, `client.issues.follow`, `client.projects.followRules`, `client.window.followAgentTabs`, `client.window.followBookmarks`, `client.window.followReminders`, `client.workflows.followList`,
  `followRunList` and `followRunView` and, with a plugin's key,
  `client.records.follow` follow what changes. Each is a
  loop: a turn gives `{ start, changes }`. The loop comes back by itself after a lost
  connection, throws only a refusal, and ends when it is left or its `signal` aborts.
  `onState` says when it is live.

The full rules are in [The client's groups](../../design/features/client/groups.md)
and [Calls through the client](../../design/features/client/calls.md).

## Follow one session's events

`client.sessions.follow` follows the events of one session. Authority comes from the
authenticated session; the gateway checks ownership and grants for each action.

```ts
const sessionId = crypto.randomUUID()
const turnId = crypto.randomUUID()
await client.sessions.create({ sessionId })
await client.sessions.send({
  sessionId,
  turnId,
  text: "Check the build",
  attachments: [],
  files: [],
})
const { outcome, text } = await client.sessions.answer({ sessionId, turnId })
console.log(outcome, text)
```

`sessions.answer` waits until nothing of the message goes on, also after a lost
connection, a restarted gateway or a usage limit, and gives the whole of what the agent
said after its last tool call. `outcome` is `completed`, `output_limit`, `request_limit`,
`refused`, `cancelled` or `failed`. `turnId` is the turn that gave the answer, which is
another one when the message went on in a new turn. `onState` tells `working` and
`waiting_for_person`, when the agent needs a person to allow or answer something. It sends
nothing, so it can be asked again at any time, for any turn of the session. When the client
gives up reconnecting, the wait ends with an error: ask again, or raise
`reconnect.maxAttempts` for a program that should wait out a restart. An aborted
`signal` ends only the wait; `sessions.stopTurn` stops the turn. `sessions.followTurnView`
is the same as a loop. The rules are in
[Get an agent's answer](../../design/features/gateway/answer.md).

```ts
const events = client.sessions.follow(sessionId, { from: "first" })
for await (const { start, changes } of events) {
  if (start) console.log("from the beginning")
  for (const event of changes) console.log(event.kind, event.turnId)
  if (changes.some(event =>
    event.kind === "turn.ended" && event.turnId === turnId
  )) break
}
```

- `sessions.send` queues a message. `sessions.steer` asks the provider to steer, and
  its receipt says `disposition: "queued"` when it was queued instead.
- `sessions.addNote` saves a note under its writer's name. It starts no turn and
  arranges no delivery to the model.
- A receipt says what was admitted or stored, not what the model has read or done.
- `sessions.getActiveTurn` names the turn that runs, without opening a provider.
  `sessions.stopTurn` stops the turn it is given. A newer turn never takes its place,
  and the agent stays open.

`sessions.follow` tells each saved event once and in order, for as long as
the loop runs, and opens no agent. It begins with the events saved from now on, or
with the session's first one with `from: "first"`. `kinds` tells only those kinds. A lost
connection, a restarted gateway and a slow loop are handled below the loop: it goes on after
the last event it took. `start` says that the events begin afresh, which happens once at
first and again only when the gateway no longer has that place. Each step has the
`place` after it: keep it once the step is handled, and give it as `after` to go on in
another process. A `break`, or an aborted
`signal`, stops the follow. What cannot be followed is thrown as a `Refusal` with a
`code`, such as `session_not_found` or `events_unsupported`. A turn that was cut
off by the gateway going down gets no `turn.ended`: it is told as `state.changed` with the
status `cancelled`, and what goes on after it is a turn with an id of its own. `onState` tells
`opening`, `live`, `catching up` or `waiting`.

The rules, and the tests that hold each ordering, are in
[Following changes](../../design/features/gateway/following.md).

## Connect

Initialize local access and provision the surface using the repository's
[local-auth guide](../../docs/guides/local-auth.md). In Node, import from
`@nessa/client/node`: its `connect` loads the assigned private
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
  connect, NessaClientConfig, ConnectionProfile,
  ClientRole, SurfaceKind, ClientPlatform, Stage,
} from "@nessa/client/node"

async function run() {
  const client = await connect({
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
    console.log(await client.connection.getGatewayHealth())
  } finally {
    client.close()
  }
}
```

Product authentication is mandatory, including local development. `role`,
`surface`, and `client` describe the client; they do not grant permissions.
The handshake sends `surface.kind`, `surface.instance`, and `client.id`.
Local credentials have no expiry by default. Issuance accepts optional future
`expiresAtSeconds`; session and credential metadata use `null` for no expiry.

Use `ClientPlatform.Node` for Node.js, `Browser` for browsers, or `Macos`, `Linux`,
`Windows`, and `Other` for host-specific clients. IDs, instance names, versions,
URLs, credentials, resource names, and extensible policy action names remain
strings. Closed vocabularies have named constants: `ClientRole`, `SurfaceKind`,
`ClientPlatform`, `Stage`, `PrincipalKind`, `MembershipRole`, `MembershipState`,
`Scope`, and the shortcut enums. Their values are also accepted as literal strings.

## Conversation read tools

`createConversationReadTools` optionally exposes two framework-neutral model
tools over the client's `sessions.list` and `sessions.get`. It supplies
JSON Schema descriptors and a dispatcher; the host translates them into its
model framework's tool format. This is a client adapter, with no MCP server or
remote endpoint to install.

| Call outcome | Adapter behavior | Next call |
| --- | --- | --- |
| Idle | Holds the injected calls and frozen descriptors; opens no connection. | Validate arguments, then make one call. |
| Success | Returns the call's typed answer unchanged. | Calls again; no cached result. |
| Invalid name or arguments | Rejects with `TypeError` before a call. | Valid calls remain available. |
| Authorization refusal or revocation | Propagates the original `Refusal`. | Uses the client's current authorization state. |
| Offline or reconnecting | Propagates the client's `CallFailed`. The client repeats a lost read by itself; the adapter repeats nothing. | Can succeed after host/client recovery. |

The adapter adds no lifecycle state, retries, authentication or policy. Configure
the trusted gateway endpoint and authenticate the client in host composition
using the [Connect prerequisites](#connect) above. Current `sessions.list`
and `sessions.get` require the existing **`sessions.read`** permission;
these tools do not enable credentials limited to read-only grants. Each gateway
request still checks current access. `sessions.get` may open or restore
provider state, including recovery of a pending approval-mode change; these are
the existing endpoint semantics, not a passive retained-record read. Model
arguments contain only the list filter or conversation identity; credentials and
endpoints belong to the host.

```ts
import { createConversationReadTools } from "@nessa/client"

// `client` is already connected and authenticated by trusted host composition.
const conversationTools = createConversationReadTools({
  sessions: client.sessions,
})

// Register these descriptors using your model framework's tool format.
const descriptors = conversationTools.tools
const listed = await conversationTools.call("nessa_conversations_list", {})
const archived = await conversationTools.call("nessa_conversations_list", { archived: true })
const current = await conversationTools.call("nessa_conversation_read", { sessionId })
// A host receiving a model tool call passes its name and decoded JSON arguments
// to conversationTools.call(name, args), preserving typed errors for its caller.
```

List results retain `complete`, including `false` when the bounded list or stored
data could not provide the whole set. Reads retain the bounded replacement
`SessionView`, including `truncated`, `transcriptState`, lifecycle and pending
permission evidence. Returned conversation text is untrusted content for the host
to present to its model. Neither result proves permission to make a later request.

The code is `src/presentation/conversation-read-tools.ts`. Its boundary tests live
beside it, and `src/entrances/conversation-read-tools.test.ts` runs it over a real
socket.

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
  const sessionId = crypto.randomUUID()
  await nessa.client.sessions.create({
    sessionId,
    projectId: nessa.context?.projectId,
  })
  await nessa.client.sessions.send({
    sessionId,
    turnId: crypto.randomUUID(),
    text: "Check the build",
    attachments: [],
    files: [],
  })
  await nessa.open({ kind: "session", sessionId })
})
```

| Member | What it does |
| --- | --- |
| `client` | The calls a plugin may make, [by topic](#calls-by-topic), ready at once. `records` keeps the plugin's own data; `records.set` for a key at another revision than `ifRevision` is refused `revision_moved`. `files` puts a file's bytes into a chat (`upload`) and reads them back checked (`read`), as the app's own client does. |
| `refusal` | The code a call was refused with, whichever error it rejected with. Undefined when nothing refused it. |
| `context`, `onContext` | The page's view, place and project; `projectId` is absent until the window has read the plugin's setup. A subscriber is given the current one, then each change. |
| `onCommand` | A command of the plugin's that the person picked. One picked before anyone listened goes to the first listener. |
| `open` | Shows something in Nessa's window, while the page has the keyboard or once after a picked command. Otherwise refused `not_focused`. |
| `pick` | Asks the person for a folder (`{ kind: "folder", asks, start, here }`; `here` offers only the computer the plugin runs on), a model (`{ kind: "model", value }`), a connected account (`{ kind: "account", service }`, one of `boat`, `modal`, `lambda`) or access on their Mac (`{ kind: "access", to: "messages" }`, for a plugin that may read messages) with Nessa's own window, after a press in the page. Resolves with the choice, or null when they closed it. A folder is a computer and a path; it gives no access by itself. A model comes with its name and the agent that runs it, as `sessions.create` takes them. An account that is connected already is answered at once; otherwise Nessa signs the person in, and the page never sees the key. Access opens System Settings with what the person drags in, and is refused `unavailable` where Nessa's Mac app can't ask. |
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
const file = { digest, mediaType: text.type, size: text.size }
const { artifacts, files, sessions } = nessa.client
const begun = await sessions.beginAttachmentUpload({ sessionId, ...file })
const upload =
  begun.ticket === null
    ? begun
    : await files.upload({ ticket: begun.ticket, mediaType: text.type, bytes: text })
if (upload.digest === null || upload.size === null) throw new Error("Nothing was kept")
await artifacts.addVersion(
  {
    sessionId,
    artifactId,
    ifVersion,
    upload: { digest: upload.digest, size: upload.size },
    replace: false,
  },
  { requestId },
)
```

A call no plugin may make is not there, and does not compile.

A plugin follows with the same loops as any program, each with the permission that
reading needs: `sessions.follow`, `sessions.followView`, `sessions.followTurnView`,
`sessions.followList` (its own chats), `artifacts.follow`,
`issues.follow` (its own project's), `agents.follow`, `records.follow`,
`workflows.followList`, `workflows.followRunList` and `workflows.followRunView`.

```ts
const held = new Map()
for await (const { start, changes } of nessa.client.records.follow({ prefix: "todo/" })) {
  if (start) held.clear()
  for (const record of changes) held.set(record.key, record)
  draw([...held.values()])
}
```

Records written by the page, by another program with the plugin's key and by an agent in
its chats all arrive here. A deleted record is not told: the follow starts again without it.

A command that arrives while only context is subscribed is kept, the latest one, for
the first command subscriber (`src/entrances/page-client.test.ts`).

## Manage what a program made

The same calls serve Nessa's own apps, other programs and a plugin's page. Give a call
that makes something your own `requestId` when you may have to send it again: the second
one answers with what the first one made.

```ts
const { issue } = await client.issues.create(
  { projectId, title: "Experiment 4", startLead: {} },
  { requestId: "experiment-4" },
)
await client.issues.addComment(
  { issueId: issue.issueId, body: "Loss is flat after step 400." },
  { requestId: "experiment-4/flat" },
)
```

The same `requestId` with anything else in it is refused `request_reused`. When a create
with `startLead` ends in `session_not_started`, its chat is gone for good: ask again
under a new `requestId`. Read the revision with `issues.get` before a change, because
each change names the one it was made on. A program's comment stays on the issue's
timeline. To make an agent act, send its chat a message.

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
A transport also closes when the gateway is silent for about 20 seconds and then
does not answer the client's own `connection.get` within 10 to 15 more.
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

Pass `pinGatewayIdentity: true` to `connect` when the client owns state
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
`ConnectionCloseReason` provides discoverable reason constants. A network failure may
prevent the server's reason from arriving; the next authentication then checks
current authorization.

Event subscriptions that are still registered survive recovery.
A second subscription of the same function shares that registration: either
unsubscribe removes it, and recovery does not restore a registration that was
removed. The groups survive too. What happens to a call that was out when the
connection was lost is in [Calls by topic](#calls-by-topic).

`close()` cancels recovery, closes an in-progress reconnect socket, rejects pending
requests, and releases subscriptions. It is safe to call repeatedly.

## What some calls do

The groups list every call, and the types say what each takes. These are the ones
whose effect the types do not say.

- `client.window.openTerminal`, `listTerminals`, `writeTerminal` and `closeTerminal`
  work on the person's terminals. `client.window.getTerminalText({ terminalId, count })`
  answers a terminal's newest lines as text, or lines from `start` on. A plugin needs
  `terminals.read.everywhere` to list and read and `terminals.change.everywhere` for
  the rest; views are the window's alone.
- `client.voice.getStatus()` says whether voice is set up, and `client.voice.startCall`
  answers a short-lived pass to talk about one session. Pass `windowTools: true` only
  if you answer the voice's `end_call`, `open_browser_tab` and `open_place` calls;
  otherwise it is not told about them. A plugin needs
  `voice.read.everywhere` and `voice.change.everywhere`, and a call also needs a right
  to change the session it is about. The voice key and calls about decisions are the
  window's alone.
- `client.connection.getGatewayHealth()` reads authorized gateway health,
  `getGatewayReach()` the addresses it is reached at beyond the local network, and
  `getGatewayActivity()` how much is at work on it.
- `client.connection.get()` reads the current authenticated session, including every
  restriction on its credential. One that exceeds the frame limit is refused
  `too_large`.
- `client.organization.issueCredential` issues a scoped credential,
  `listCredentials` answers one page of credential metadata without secrets, and
  `revokeCredential` revokes one.
- `client.plugins.listMcpServers`, `saveMcpServer`, `deleteMcpServer`,
  `checkMcpServer`, `authorizeMcpServer` and `revokeMcpServer` manage the gateway's
  stored MCP servers. Variable values go out on a save and are never listed.
- `client.sessions.get` returns a bounded replacement view of live output, waiting
  input, tools and permissions.
- `client.sessions.followView(id, { signal, shown, onState })` follows that view. The
  last change of a turn has the newest whole `view` and its `cursor`. With `more`, the
  gateway is still reading a long history in. Pass the `cursor` of the last whole view on
  the screen as `shown`, and only whole views come. One behind it in the same history is
  not given: a turn without `changes` says that what is shown is still the newest the
  gateway can tell. Following never starts the session's agent. See
  [what a chat's view shows](../../docs/design/record-subscriptions.md).
- `client.sessions.list({ archived? })` lists the caller's sessions, closed ones
  included, newest first. Archived ones are listed only when asked for. It opens no
  provider. `client.sessions.followList({ archived? })` follows the same list. A change
  has `rows`, one `removed` ID, what runs (`live`) or what other gateways share
  (`shared`).
- `client.sessions.listAll({ archived?, after? })` reads one page of those summaries
  in creation order. Go on from `next` until `complete` is true. A page with
  `complete: false` is not every stored summary, including when it has no `next`.
- `archive` and `unarchive` hide and restore a session in that list. They answer
  `applied: false` when it was already so, and `archive` also when nothing was said
  in the session yet.
- `rename` gives a session the title every list shows from now on. A `title` is one
  line of 1–48 characters, without whitespace at either end or doubled inside, or it is
  refused `invalid_request`.
- `delete` deletes a session permanently. Its history, uploads and summary are erased,
  and the audit evidence is kept. Later calls on it are refused `session_deleted`
  to its owner and `session_not_found` to anyone else. `session_erase_incomplete`
  means that it was deleted and some stored data remains, and `audit_unavailable` that
  it was deleted and its record did not finish. For these two, delete it again; each
  start of the gateway tries again too. After any other code, list the sessions to see
  whether it is gone.

The server authorizes every call using current state.
`NessaProtocolCompatibilityError` reports incompatible version ranges before any
credential is sent.

## Agent conversations

```ts
const sessionId = crypto.randomUUID()
const turnId = crypto.randomUUID()
await client.sessions.create({ sessionId })
await client.sessions.send({
  sessionId,
  turnId,
  text: "Hello",
  attachments: [],
  files: [],
})
const view = await client.sessions.get({ sessionId })
```

A conversation ID is a canonical lowercase hyphenated UUID. Message text is limited
to 48 KiB of UTF-8, and execution and request IDs to 256 UTF-8 bytes. Text may be
blank only when the message carries a file or an image. An intentional new send has a
new `turnId`, even when its text is identical.

Nessa's own windows prepare a message once with `prepareSubmission`, from
`@nessa/client/internal`, and send it with `client.chat.send`. The prepared message
keeps its IDs, delivery mode, text and files, so sending it again always sends the same
message, and `prepared.target` names its turn before the gateway has answered.
`executionTargets(view)` names the turns of a whole view the same way. These values
are frozen and belong to this process. Spread and JSON copies are refused.

Read again one after the other while the surface is visible to show current output.
Each view replaces the previous one; `revision` is opaque, and `truncated` says that
history, text or whole interactions were left out. `interactionViewError` means that a
complete interaction cannot be shown safely.

A view only names its permission reviews and questions. Read one whole before showing
it, and capture the controls from what was read:

```ts
import { permissionTargets } from "@nessa/client"

const [waiting] = view.permissions
if (waiting) {
  const review = await client.chat.readReview({
    sessionId,
    review: waiting.review,
  })
  const [target] = permissionTargets({ sessionId, permissions: [review] })
  await client.chat.answerReview(target, review.options[0].id)
  // To dismiss a review that still waits instead:
  // await client.chat.cancelReview(target, "No longer needed")
}
```

A target holds the conversation, execution, review and offered choices together. It
is frozen and belongs to this process; an edited or copied one is refused before
anything is sent (`domain/permission-target.test.ts`). Make a new one from a new view
after a restart or an uncertain answer. A target gives no authority: the gateway checks
current access and whether the review still waits.

A question works the same way:

```ts
import { questionTargets } from "@nessa/client"

const [asked] = view.questions
if (asked) {
  const question = await client.chat.readQuestion({
    sessionId,
    question: asked.question,
  })
  const [target] = questionTargets({ sessionId, questions: [question] })
  // Render question.questions to collect its offered keys and values.
  await client.chat.answerQuestion(target, null) // decline the complete ask
}
```

It keeps the prompt and the offered choices it was captured with. A copied target, or
an answer that names another question's fields or options, fails before anything is
sent (`domain/question-target.test.ts`). Required fields, free text and how many may
be picked are the gateway's to judge. When an application waits before it sends an
answer, `captureQuestionChoices(choices)` keeps the choices as they were. Hold them
together with the target.

`client.sessions.close` closes the live provider context and keeps the saved history.
`client.close()` only disconnects this surface; the gateway goes on with accepted work.

`client.sessions.reorderTurns` replaces the whole waiting order at once, at most 64
different IDs. Include every waiting input, steering inputs too. Running work is left
out, and an ordinary message cannot move ahead of a steering one. `outcome` is
`applied`, `unchanged`, `queue_changed` or `priority_conflict`. The last two leave the
queue as it was: read the view again before choosing another order.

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
await client.sessions.create({ sessionId })
const begun = await client.sessions.beginAttachmentUpload({
  sessionId,
  digest,
  mediaType: "image/heic",
  size: bytes.size,
})
const stored =
  begun.ticket === null
    ? begun
    : await client.files.upload({ ticket: begun.ticket, mediaType: "image/heic", bytes })
const { digest: kept, mediaType, size } = stored
if (kept === null || mediaType === null || size === null) throw new Error("Nothing was kept")

// Storage keeps any file; a message names only images. This is that step.
const image = asImageAttachment({ digest: kept, mediaType, size })
if (image)
  await client.sessions.send({
    sessionId,
    turnId: crypto.randomUUID(),
    text: "What is in this picture?",
    attachments: [image],
    files: [],
  })
```

**Send the returned reference, never the digest you computed.** The gateway
converts, scales, and compresses each image to what the selected model takes, so
a HEIC, camera RAW, BMP, or very large PNG is stored as a smaller PNG or JPEG
under a different digest, media type, and size. Those limits live on the gateway
and nowhere in this client: the digest you compute only identifies the upload.

Storage takes any lowercase media type up to the 64 MiB upload cap. Whether a message
may refer to a stored file as an image is the separate step above:
`asImageAttachment(stored)` answers an `ImageAttachment` for one of the four image
encodings (`IMAGE_ATTACHMENT_TYPES`: PNG, JPEG, GIF, WebP) within the protocol's
5242880-byte image bound, and `undefined` for anything else.

The answer's `state` is `stored` when the conversation already holds the bytes, and
otherwise `upload_required` with a ticket: secret, single-use, short-lived, and bound
to exactly that digest, size, and conversation. Do not log it. An answer that mixes the
two is not handed over. `files.upload` sends one `PUT /attachments` to the gateway's own
HTTP origin, the session URL's host and port with `ws`/`wss` read as `http`/`https`. It
carries the ticket and no cookies, and a redirect is an error.

A message may refer to at most 10 images and 10 MiB of them in total, counted over the
stored references. Check `view.capabilities.imageInput` before offering images: it is
`false` until an agent has been opened for the conversation and whenever that agent
advertised no image input.

A refused upload is a `Refusal` whose `code` says why:

| `code` | Meaning | Ticket afterwards |
| --- | --- | --- |
| `busy` | Too many uploads at once (503). | **Not spent**: try the same ticket again shortly. |
| `ticket_invalid` | Unknown, expired, or already used (401). | Spent; begin again. |
| `size_mismatch`, `digest_mismatch` | Not the bytes the ticket was issued for (400, 422). | Spent. |
| `upload_interrupted` | The body stopped arriving (400). | Spent. |
| `attachment_not_kept` | The bytes were good, but the conversation let go of its files before they were kept (409). | Spent; begin again. |
| `upload_unresolved` | The gateway's own work on the upload stopped without an answer (503). | Spent; begin again. |
| `upload_timeout` | The transfer outlived the gateway's deadline (408). | Spent. |
| `unsupported_image` | Not an image format the gateway can read (415). | Spent. |
| `image_too_large` | It could not be brought under the model's limits (413). | Spent. |
| `image_input_unsupported` | The agent's model takes no images. | Spent. |
| `storage_unavailable`, `audit_unavailable` | The gateway could not keep or record it (503). | Spent. |

An upload without an answer is a `CallFailed`: `timed_out` after this client's own three
minutes, `cancelled`, `lost`, or `unreadable` for an answer this client does not know.
The ticket is then spent or of unknown state. An upload is never repeated for you. Except after
`busy`, to try again begin again: bytes that did arrive answer
`stored`.

After `attachment_not_found` on a send, the conversation no longer holds a named image:
upload the bytes again and send the new reference.

Views echo each message's and each waiting input's `attachments` as references.
`client.files.read` reads the bytes of one back.

### Permission answers that fail

A refused answer to a permission review says in its `details` whether the review still
waits, was already chosen before a later failure, or is not known. Read the view again
when it is not known, and choose again only when the review still waits.

### MCP Apps

An MCP App is the UI of one MCP tool call, named by an `McpAppReference`: the
call's `turnId` and `toolId`, and the host's own `instanceId` (a UUID) for
this mount of it. The host makes the app's calls for it:

```ts
const mountId = { turnId, toolId, instanceId: crypto.randomUUID() }
const about = { sessionId, mountId, server: "charts" }
const page = await client.plugins.getMcpAppResource({ ...about, uri })
const html = await client.files.readAppResource(page)
// …render `html` in a sandbox under page.csp and page.permissions…
const { resultJson } = await client.plugins.callMcpAppTool({
  ...about,
  tool: "delete_rows",
  argumentsJson: JSON.stringify({ rows: [1] }),
})
await client.plugins.releaseMcpApp({ sessionId, mountId })
```

`readAppResource` sends one `GET /mcp-resources` to the gateway's own HTTP origin, with
the ticket in the `x-nessa-resource-ticket` header and never in the URL. It hands back
the bytes only once their size and SHA-256 are the ones `getMcpAppResource` described.
Its refusals are `not_found` (the route's one refusal) and `unavailable` (the use of the
ticket could not be audited). After any failure, ask for the resource again for a new
ticket.

A destructive tool waits for the person's answer to a review with
`origin: {kind: "mcpApp", server, tool}`, and the call waits as long as the contract says
it may. What those deadlines cover, and what they do not, is the description of
`mcpAppCallTiming`. `argumentsJson` is at most 32 KiB (`MAX_MCP_ARGUMENTS_BYTES`), the
most a review shows. `mcpAppRequestProblem` says what is wrong with a tool's name, a
resource's URI, the arguments' text, a message or a context, so a host can refuse the
app's request itself. What the arguments decode to is the gateway's to judge
(`invalid_request`). A request whose frame is longer than the gateway takes
(`bounds.maxRequestFrameBytes`) is not sent, and ends as a `CallFailed` with the reason
`too_large`.

An app speaks in its conversation through two more calls:

```ts
await client.plugins.setMcpAppModelContext({
  ...about,
  text: "Showing April",
  structuredContentJson: JSON.stringify({ month: 4 }),
})
await client.plugins.sendMcpAppMessage(
  { ...about, text: "Plot May next to April" },
  { requestId },
)
```

`sendMcpAppMessage` puts the text into the conversation as the person's turn,
shown as the app's (`SessionMessage.mcpApp`), and answers the turn it
became. Every new message waits on its own review; while a turn runs or input waits it
is refused `turn_running`, never queued. The same `requestId` from the same
mount is the same turn, and is not reviewed again (the design's M6).
`setMcpAppModelContext` holds what a mount gives the
model in place of what it gave; no part, or only an empty text, clears it. The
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
part of a context at most `MAX_MCP_CONTEXT_BYTES`. Whether the two
parts fit together, and whether the structure is one JSON object, is the
gateway's to say.

`applied` on a refusal says whether the request may have taken effect: for a call,
whether it may have reached the app's server; for a message, whether it may have become
a turn; for a context, whether it may be held. With `mcp_remote_error`,
`error.details` is the server's own JSON-RPC error
`{code, message}` when it sent one.

### Physical record reads

`client.sessions.getRecordsHead` discovers the actual full scope and committed head
after fresh authorization. Save that scope and use it unchanged in
`client.sessions.listRecords`. `source_preparing` means that bounded validation is
incomplete; ask again with fresh authorization. It does not report a zero head.

The client checks the transport shape. It keeps opaque identity and page evidence for
the receiving process's core `validate_page`, before anything is stored or acted on. A
changed scope needs the receiver's explicit reset decision. The example Rust receiver
owns durable checkpoints; no native application shell is required.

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
