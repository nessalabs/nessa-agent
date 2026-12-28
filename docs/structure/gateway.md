# Codebase structure: Gateway providers, webhooks, follows, and issues

Back to [Codebase structure](../codebase-structure.md).

## Issue provider discovery

The [work area](../../crates/nessa-gateway-work/src/issues/trackers.rs) answers the
[provider probe](../../protocol/providers/README.md#gateway-probe). The gateway's
[check](../../crates/nessa-gateway/src/product/provider_probe.rs) admits it again before
the provider's program runs and before its answer goes out.
The [provider host](../../crates/nessa-gateway/src/providers/mod.rs) validates the
handshake. Its local adapter and the local team host start their programs
through one port, [local programs](../../crates/nessa-agent-ports/src/local_programs.rs),
which nessa-server answers with the
[process scope agent programs run in](../../crates/nessa-server/src/infrastructure/local_programs.rs).
The [socket tests](../../crates/nessa-gateway/tests/product/socket/subscriptions/provider_probe.rs)
launch a synthetic child and exercise admission and revocation.

### GitHub as an MCP issue provider

`crates/nessa-github-provider/` is GitHub as the built-in issue provider of
[the MCP provider contract](../../protocol/providers/mcp/README.md) (#2283), served
as `nessa issue-provider github` on stdio and composed in
[github_issue_provider.rs](../../crates/nessa-server/src/composition/github_issue_provider.rs)
from the one directory the gateway gives it (`NESSA_PROVIDER_DATA`). It replaced
the opt-in v1 GitHub adapter and the in-gateway GitHub mirror's scan (#2283 P6): the gateway starts it per owner from [github_host.rs](../../crates/nessa-gateway/src/providers/github_host.rs), hands it the token of the app's GitHub connection (`HandedSignIn`), and saves what it lists as provider mirrors; [the cutover](../state/services/gateway/provider-cutover.md) keeps the ids of the old mirrors. An item carries only its latest comments: the last 100 (one GraphQL page, so reading an issue is one request); when GitHub's answer is over the 4 MiB GraphQL bound the read asks again for the last 10, then none (a listing first drops to one issue a page, so it picks the same window as a read of that issue), trimmed further to keep its content under 320 KiB serialized, so no thread can push a scan past the call deadline or a reply past the bound below; a reaction on an older comment answers `gone`. Every tool reply is measured whole, as the serialized JSON-RPC message, against the 1 MiB bound; a reply over it answers `unavailable`. Labels are read up to 100 and assignees up to 20 (GitHub allows 10 assignees); more labels than that are cut.

| Path | Owns |
| --- | --- |
| `domain/scope.rs` | A scope is one repository by numeric id, `repository-<id>`, so a rename or transfer of the repository keeps it. |
| `domain/sync/cursor.rs` | Where a scope's sync stands: a full listing from a null cursor, then passes of the issues updated since the last pass began less five minutes; a new repository name restarts as a full listing; after 96 passes the cursor expires so the gateway runs the full scan that is its only evidence of a deleted or transferred issue ([provider-scopes](../state/services/gateway/provider-scopes.md)). |
| `domain/intent.rs` | The record that makes a repeated comment intent the same action: none posts, `sending` is uncertain and never posts again, `posted` answers the same comment ([provider-writes](../state/services/gateway/provider-writes.md#on-the-providers-side)). |
| `domain/issue.rs`, `domain/reaction.rs` | An issue as GitHub shows it, and the eight GitHub reactions under their contract keys. |
| `application/provider.rs` | The seven `provider_*` tools over the ports: every item shareable, `gone` for one issue deleted or moved out while the repository still reads, `revoked` when the repository does not, `conflict` for a read at another version. |
| `application/content.rs`, `application/cursor_codec.rs` | The contract issue, `native`, and the version (a digest of everything returned, reactions included); the bookmark as an opaque base64url cursor, anything undecodable expired. |
| `application/sign_in.rs` | The device-flow sign-in through `nessa-github`'s `GithubApi`, saved with its refresh token before it returns, and only if no sign-in or sign-out finished since it started (else it ends `Cancelled`). What each poll and account answer means is `nessa-github`'s (`application/device_flow.rs`), shared with the gateway's own sign-in. |
| `infrastructure/github.rs`, `graph_queries.rs` | GraphQL reads and writes (node-id handles, cursor paging, `reactionGroups`), REST `/repositories/{id}` for the scope; GraphQL errors by type: only `NOT_FOUND`/`FORBIDDEN` is missing (revoked for the listing, gone for a write, re-checked against the repository for a read), `RATE_LIMITED` rate limited. Each provider operation reads the store's sign-in generation once when it starts and every request of it, token refresh included, goes ahead only under that generation, so a write is made as the account that started it or not at all, and a sign-out stops a running provider; a refused token is refreshed once when a refresh token is held. |
| `infrastructure/intent_files.rs` | One file per intent under `intents/`: claimed with create-new before the post, so two processes on one directory cannot both post, then replaced by the posted record; an empty claim reads as sending. |
| `infrastructure/sign_in_store.rs` | The token in the OS credential store, one entry per data directory; nothing in plain text. Every read and write holds `sign-in.lock` in the data directory. The store owns a generation (`sign-in/generation`, beside the lock and outside the secret, so a sign-out cannot reset it) that every sign-in and sign-out bumps; a device-flow save is a compare-and-set on it and a refresh is saved only under it, so a sign-out or new sign-in in another process is never overwritten. This is the provider's own sign-in identity, not the gateway vault's unlock generation (`GithubAccess`). A refresh that GitHub refuses is revoked; one that gets no answer is unavailable. Model: [provider sign-in](../state/services/gateway/provider-sign-in.md). |
| `infrastructure/mcp.rs`, `contract.rs`, `issue_details.html` | Newline JSON-RPC within the 1 MiB bound, every tool input and result checked against the built-in contract, and the `issue.details` slot page (no network, host styles). |

[tests/synthetic.rs](../../crates/nessa-github-provider/tests/synthetic.rs) runs the
provider through the real GitHub client against a synthetic GitHub on loopback;
[tests/conformance.rs](../../crates/nessa-github-provider/tests/conformance.rs) runs the
contract's conformance kit against it.

### The GitHub crates the gateway and the provider share

`crates/nessa-github/` is GitHub in Nessa's own words: accounts, tokens, repository
requests, the device flow's steps, the app's public facts, the ports
`GithubApi` and `GithubAppApi`, and the variables the gateway hands its sign-in to
the provider in. It does no I/O and names none of our crates.
`crates/nessa-github-https/` answers both ports over HTTPS; only nessa-server and
tests name it. `crates/nessa-keychain/` keeps one named secret in this computer's
credential store, with a missing entry distinct from a failure of the store.
`crates/nessa-github-access/` owns the person's sign-in in the gateway, the team's
GitHub App with its installation tokens, and the ports they need.
`crates/nessa-gateway-work/src/github/` answers the ports of the person's store, vault
access and audit, of the app's signature and of background work. nessa-server answers
the app's registry from its secrets, and the app's audit is nessa-mcp-authorization's.
The gateway's own `github` module only passes these
names on to `github_relay`. The provider names none of the gateway.

## Outbound webhook foundation

The outbound [webhook foundation](../design/webhook-delivery-implementation.md)
is the `crates/nessa-webhooks` crate: immutable delivery and destination
values in `domain/value_objects`, message/transport ports, registrations and the
outbox port in `application`, and JSON, HMAC, DNS, HTTPS and the private outbox
in `infrastructure`. Its tests use the same layer names under the crate's
`tests/`. The parts that meet the conversation context live in
`crates/nessa-webhook-delivery/src/webhooks`: admission, the principal share, the
canonical record source and the runtime. There, `application/admission.rs` combines current credential
effect holds, principal grant revision holds, checked conversation metadata and
the existing conversation Cedar evaluator. Credential mutation fences live in
the auth registry; principal/resource fences remain in the grant store.
`application/outbox.rs` publishes the persistence port and limits.
`infrastructure/outbox` owns the private database: `store` owns the lifetime lock
and bounded physical operations; `schema` publishes and validates every owned SQLite definition against its one SQL schema; `stored` validates restored
identity and scope; `cursor` decodes complete cursor values for startup and live
reads; `audit` owns closed typed historical records and validates transitions
through the domain owner; `codec` owns the current serialized values; `capacity` owns
accounting; `queue` advances source cursor and delivery together; `journal` owns
state/audit commits, source-change context and retirement; `publication` writes
immutable audit files and exact acknowledgements; `restoration` exhaustively
correlates every audit variant with retained facts and owns delivery-history
validation before effects; `retirement` retains bounded secret-free original
identity/stop facts and the exact retirement audit identity through lost
acknowledgement; `source_reset` owns immutable original reset facts and first-capture
membership (`source_reset/store.rs`) and bounded reference retention; `registry`
persists installation target facts. `infrastructure/outbox/stop.rs` is the single
bounded retained stop codec shared by live, retired and audit state.
`application/registration_stop.rs` consumes the actual held Auth fact and derives
the lifecycle projection; it grants no delivery permission and is not a command
supervisor. Auth owns retained revocation decoding separately from its
current-credential binding. `application/registration.rs` asks the
existing auth owner to issue and correlates the returned credential/transition,
then installs under a current credential hold. `infrastructure/outbox/intents.rs`
retains bounded immutable private proposal/configuration facts across uncertain
auth and installation acknowledgements; they supply no permission verdict.
The installed registration references that original intent, and transactional
retirement deletes the private configuration together with the registration. Tests are
the crate's `tests/infrastructure/outbox.rs`, with shared reset ownership cases in
`tests/infrastructure/outbox/source_reset.rs`.
`composition/webhooks.rs` loads private registration configuration;
the server's `webhooks/infrastructure/runtime.rs` owns public issue/revoke/grant commands and shutdown.
`runtime/delivery.rs` composes canonical principal reads, contiguous durable
queueing, fresh dispatch admission and signed HTTPS. It finds the chats a
registration may deliver through `ShareGrants::principal_conversations`, a
bounded list of candidates and not permission to read them: each one is admitted
afresh before its records are read. `composition/root.rs` starts
that worker after fallible startup and joins it through product cleanup.
The server's `tests/webhooks/infrastructure/product{,_delivery}.rs` exercises public product
commands with disposable authorities and an isolated TLS recipient. Whole-feature
review, source-matched platform CI, browser and conversation stress qualification
remain incomplete; mounted fixtures alone do not establish readiness. The outbox
does not supply permission or open a listener.

## GitHub webhook ingress and relay

`packages/github-webhooks` owns the hosted receiver and authenticated delivery
boundary: feature-first `webhooks/` and `relay/`, each with domain, application
ports and infrastructure. `composition/worker.ts` wires GitHub, Cedar/WASM, D1,
clock, crypto and hibernating Durable Object adapters. Migrations own the atomic
inbox, expiry watermarks and bounded audit metadata. Tests run the bundled Worker
with real local D1 and Durable Objects.

The native `crates/nessa-gateway-work/src/github_relay` context mirrors its own feature
vocabulary: domain identities/order, application catch-up and ports, and
infrastructure adapters for the existing `GithubConnections` token owner,
HTTPS/WebSocket and encrypted SQLite. `application/catch_up.rs` obtains the
existing zeroizing credential for each page request; `transport.rs` owns bounded
success/refusal bodies and protocol-sized WebSocket frames/messages. `infrastructure/vault.rs` obtains the inbox key through the injected `VaultSecret` of `nessa-vault`; `nessa-gateway-work/src/github/token_vault.rs` uses a separate vault entry for sign-in. `nessa-keychain` holds this computer's vault key and is the legacy import adapter. `nessa_data::local::open_encrypted` owns SQLCipher and the atomic plaintext upgrade. `application/live_events.rs` coordinates opt-in
and `infrastructure/selection.rs` commits selection changes and cleanup evidence.
`nessa-gateway-work/src/github/standing.rs` serializes enable/disable with sign-out;
`settings/ui/github-row.tsx` presents that state. Composition
owns optional lifecycle and CLI output. Tests under `crates/nessa-gateway-work/tests/github_relay` exercise
real SQLite, failures, competing consumers, identity isolation and reconnect
fencing. No provider DTO chooses a conversation or actor.

The packaged host retains build-stage ownership. The compiled public stage table
and shared bounds are `protocol/defaults/github-relays.json` and
`github-relay-contract.json`; the Worker deployment map supplies isolated configs.
[The runbook](../../packages/github-webhooks/README.md) and
[ADR 1117](../adr/todo/1117-github-relay.md) describe limits and operations.

The optional `crates/nessa-gateway-cloud/src/nessa_cloud` context owns signing in to
Nessa Cloud, taking incoming webhooks from its inbox there, this computer's row in the account's
list of devices and phone introductions
([contract](../design/nessa-cloud.md)). `domain/` has the account and the sign-ins the
gateway keeps, `application/connections.rs` signs in and out through
`nessa-cloud-client`, `sign_ins.rs` hands the sign-in to those who work under it, and
`webhooks/` owns the webhook addresses, how far this gateway is in the inbox and what was set aside. `infrastructure/` has
the vault entries
`nessa-cloud.sign-ins` and `nessa-cloud.device` (`vault_store.rs`),
and one `nessa-cloud.webhook-inbox.<account>` for each account
(`webhooks/infrastructure/vault_hooks.rs`), opening webhooks with this device's own
key through `nessa-cloud-sealing`, constant-time provider signature verification and `<= 16 KiB` extraction,
`ResumeSession` + `EventBinding::admit` turn delivery,
`directory/{domain,application,infrastructure}` (`NessaCloudDirectory`, which
keeps this computer's name and address in the account's list of devices, and
`DeviceRemover`, which ends another device's sign-in),
`usage/` (`CloudUsageReader`, which reads Nessa Cloud's record of
the signed-in account and keeps nothing,
[rules](../../design/features/gateway/nessa-cloud-usage.md)),
`infrastructure/phone_introduction.rs` (the phone
introduction verifier and audit native pairing binds; a phone that signs with its
own key is looked up through the directory's `AccountDevices` port), ephemeral
`/nessa-cloud/callback` listener, and durable private audit records under
`<namespace>/conversations/audit/nessa-cloud`. The crate's `methods/account.rs` and
`methods/webhooks.rs` answer `cloud.*` and `webhooks.*` without exposing
stored tokens or keys;
`nessa-server/src/composition/nessa_cloud.rs` composes them; and
`src/desktop/settings/{adapters,ui}/` renders the sign-in dialog
and `Settings › Connections › Webhooks`.

The app contract for Library items, live docs, pages, copies, the account key
and usage ([feature file](../../design/features/gateway/nessa-cloud-app-contract.md))
has one handler file per area in `product/`: `artifacts.rs`, `docs.rs`,
`publish.rs`, `page_people.rs`, `page_builds.rs`, `copies.rs`,
`account_key.rs` and `cloud_usage.rs`; `folders.*`, `mcpServers.*` and `github.*` are in `nessa-gateway-work`. Until an area is built its file answers
through `not_available.rs`; `tests/product/socket/not_available.rs` holds one
row per method.

The phone's side is `crates/nessa-client-core/src/nessa_cloud`
([rules](../../design/features/gateway/phone-cloud-account.md)): `NessaCloud` signs
in through the website's device page, lists and removes the account's devices
and introduces the phone, all over `nessa-cloud-client`. `domain/record.rs`
(`PhoneRecord`) decides what each step does to the phone's one keychain item, and
`application/book.rs` (`Book`) is the only one that reads or writes it. Tests are
its `tests/nessa_cloud/`.
`pairing/client.rs::introduce` sends the signed introduction over TLS pinned
to the gateway's native key (`tests/pairing/introduce.rs`), and
`retained::dial_pinned` dials a gateway known only by its relay.
`crates/nessa-device-client/src/native_nessa_cloud.rs` is the UniFFI surface
(`NativeNessaCloud`, `NativeCloudComputer`), with
`NativeDeviceSession::introduce` (`tests/session/introduce.rs`).

## Following changes

- `crates/nessa-gateway-follows`: the one engine that tells a caller what changes, and
  `Followed`, the port a thing implements to be followed. `contract_tests.rs` holds the
  tests every such thing passes. Rules: [following.md](../../design/features/gateway/following.md).
- `crates/nessa-gateway/src/product/following`: what puts the engine on a socket. `access.rs`
  asks for permission and meters reads (`AreaFollowAccess`, `MeteredFollowSource`), `outlet.rs`
  writes, and `connection.rs` handles `follows.stop` and dispatches every `*.follow` method
  through registered `FollowOpeners` (`WorkFollows` in `nessa-gateway-work`, `SessionFollows`
  in `nessa-gateway-sessions`, `AgentsFollow` in `nessa-gateway-machines`, and `GrantsFollow`
  in `nessa-gateway-people`). `asker.rs` says who asks: a person's connection or one with a
  plugin's key.
- `crates/nessa-gateway/src/product/app_session/`: a connection with a plugin's key.
  `serving.rs` runs its calls one at a time beside its follows, `following.rs` asks its
  rights for them, and `socket/app_writer.rs` writes both. `missing.rs` works out which
  right a refused call lacks.
- `crates/nessa-issues/src/domain/asked.rs`: the ids that a request gives to an issue or
  a comment, so that a repeat finds it. Rules:
  [managed-work.md](../../design/features/gateway/managed-work.md).
- `packages/nessa-client/src/application/following.ts` is the loop a caller reads, and
  `connection-follows.ts` keeps all of a connection's follows for it. `gateway-follows.ts`
  builds both for a program and for a plugin's page. `answer.ts` reads the follow of one
  message to its end. Rules: [answer.md](../../design/features/gateway/answer.md).
- `src/desktop/installed-apps/model/frame-follows.ts` decides what the window carries of a
  page's follows.

## Issues

[nessa-agent#1540](https://github.com/nessalabs/nessa-agent/issues/1540).
Durable pieces of work in a project, each with one lead thread and any number
of helpers, and an append-only timeline. The statechart is
[issue-lifecycle](../state/services/gateway/issue-lifecycle.md), backed by
`docs/state/tla/services/gateway/IssueLifecycle.tla`. Everything lives in
`crates/nessa-issues/`, layered as the other crates are: `domain/` (values,
ids, `external.rs` for outside trackers, `issue.rs` for every move an issue
can make, `entry.rs` for the timeline), `application/` (the `IssuesService`
and the ports it needs), and `infrastructure/` (`LocalIssueStore` over
`issues.sqlite3` beside the conversations, the Cedar policies that decide what
a thread may write, and the wall clock). Every write names the version it was
based on and the store refuses it, in the same transaction, when the issue
moved on; a thread's post is written only while it still holds an open
assignment.

`crates/nessa-issues-wire/` turns issues into what a caller is sent and back; the
issue tools of an agent use it too.

The rest of the gateway reaches issues in a few places:
`crates/nessa-gateway-work/src/issues` (every `issues.*` method except
`issues.follow`), `nessa-gateway`'s `product/issue_access.rs` (whose issues a caller
reaches), `product/tracker_access.rs` (a tracker's program: its pages, its board and
closing its items) and `nessa-server`'s
`composition/issues.rs`, which opens the store and leaves the methods
answering `unavailable` when it cannot. Removing the feature is removing
those, the crate, and the `issues.*` entries in `protocol/product/`.
