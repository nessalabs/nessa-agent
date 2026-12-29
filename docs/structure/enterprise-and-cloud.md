# Codebase structure: Enterprise, cloud, and workspaces

Back to [Codebase structure](../codebase-structure.md).

## Cloud development preparation

[`scripts/cloud-startup.sh`](../../scripts/cloud-startup.sh) owns Cloud setup and
maintenance. Setup runs `bash scripts/cloud-startup.sh setup "$PWD"` and installs
that recipe plus the canonical native installer and UI preparation module into
`/opt/nessa-cloud`.
Maintenance runs `bash /opt/nessa-cloud/bootstrap.sh maintenance "$PWD"` against
the task checkout; the cached executable survives a branch that predates its
source. Installed artifact hashes are checked against their setup record.
The recipe verifies the owned Node 24 and
repository pnpm, stable Rust, the UI revision and concrete declared package entries, offline
pnpm/Cargo dependencies and installed Playwright executables before fetching missing
capabilities. The native
package list and installed-package check remain with
[`install-linux-build-deps.sh`](../../scripts/desktop/install-linux-build-deps.sh).
Its [startup fixture](../../scripts/cloud/startup.test.mjs) exercises cold preparation,
warm reconciliation, clean login/child shells, missing components and failed receipts.

It also owns `just` (pinned by `just_version`, built from crates.io into the
cloud root), which the public launch recipes and `scripts/launch-order.test.mjs`
run, and sets `NESSA_BROWSER_CHANNEL=bundled` so the desktop checks use
Playwright's Chromium without `--channel bundled`: no Google Chrome is installed.

Where the network refuses Playwright's download hosts (`cdn.playwright.dev`,
`playwright.download.prss.microsoft.com`), the recipe falls back to the Chromium
the sandbox already ships in `PLAYWRIGHT_BROWSERS_PATH`: it links that build under
the revision this checkout's Playwright expects in `<cloud root>/browsers`,
points `PLAYWRIGHT_BROWSERS_PATH` there through `<cloud root>/browsers.sh` and
records `browsers=sandbox-chromium`. WebKit has no stand-in, so WebKit checks
(`pnpm eval --engine webkit`) need those hosts
allowed. Only a download refused with a 403 falls back; a stall, an apt failure
or any other install error fails preparation. Once a run gets both of
Playwright's browsers, it removes the links and `browsers.sh`.

Claude Code cloud sessions with only this repository run the recipe from the
SessionStart hook in `.claude/settings.json` (`.claude/hooks/session-start.sh`),
which hands `env.sh` to the session. A session with several repositories loads
no repository hooks; its cloud environment's setup script runs the recipe
instead, against the attached checkout:

```bash
#!/bin/bash
for repo in /home/*/nessa-agent "$HOME/nessa-agent" "$PWD"; do
  [ -f "$repo/scripts/cloud-startup.sh" ] && break
done
bash "$repo/scripts/cloud-startup.sh" setup "$repo" || echo 'Nessa cloud setup failed' >&2
```

The sandbox runs as root, so the tests that assert a refused permission or a
foreign owner fail there and pass in CI; that is not a missing tool.

The bootstrap persists the selected PATH in one owned helper. It records a
container-minted identity, preexisting identity/previous receipt, actual entry
mode, task source, provisioning source/hashes and per-step reuse in
`/opt/nessa-cloud/preparation.json` only
after successful verification. A repeated setup can reuse capabilities too;
`mode=setup` is never relabeled as maintenance. Correlating the identity between
actual platform invocations distinguishes reused owned state from a fresh run;
these receipts do not promise that the platform will resume a cache. Toolchain
updates beyond the required Node line, stable Rust channel and packageManager pin
are explicit provisioning work rather than an unconditional update on each chat.

Preparation has these ownership and failure boundaries; the bootstrap's colocated
tests hold the observed outcomes rather than inferring readiness from file presence.

| Starting state | Owner and transition | Evidence after the attempt |
| --- | --- | --- |
| No prepared state | Repository recipe installs its runtime artifacts, verifies capabilities, then mints the successful state identity | Setup receipt names the task and provisioning source plus actual outcomes |
| Verified tools and dependencies already exist | Same recipe checks capabilities and uses offline dependency resolution | Same identity, a new timestamp and recorded reuse; the entry mode stays the mode actually invoked |
| Task branch predates bootstrap source | Setup-installed, hash-checked bootstrap/native/UI owners supply maintenance; task checkout supplies its pin and manifests | Provisioning identity stays separate from the task commit |
| One tool, dependency or browser capability is missing | Its existing owner repairs it; Playwright owns both browser executables and their Linux dependency closure | A success receipt follows the capability check, including actual browser launch and local page assertion |
| Node 24/npm version probes succeed but npm lacks an install-only dependency | Node capability check executes offline, script-free dry-run install and uninstall commands in an isolated empty package before reuse and after extraction | Repair precedes pnpm replacement; failed repair preserves prior success |
| A private npm/pnpm/Rust probe cannot be allocated or materialised | Fixture setup exits the bootstrap directly; it does not return a missing-capability result to a repair caller | Fixture errors do not initiate tool replacement and previous success stays unchanged; actual tool-command failures retain the existing repair path |
| Rust metadata lists installed components but compiler, Cargo, formatter or Clippy is unusable | Stable Cargo checks, format-checks and lints an isolated dependency-free crate offline; a failed capability resets and reinstalls the stable toolchain, then repeats the same checks | Only actual capability success records Rust reuse or installation; failed repair preserves the prior receipt |
| pnpm reports the pinned version but its import worker is missing | Owned pnpm must install a tiny local tarball offline into a private package/store and the imported module must return its known value; failure uninstalls/reinstalls pnpm through owned npm and repeats the probe | Version-only and zero-exit-without-import cases cannot count as reuse or successful repair |
| Cloud startup sees a ready borrowed UI checkout or vendor parent | Installed canonical UI owner checks `requireOwned`; its one borrowed-root classifier also drives existing preparation, which detaches a checkout link or refuses a borrowed parent | Private readiness is verified again before success; default read-only checks can still inspect borrowed frozen input without effects |
| Pinned UI checkout lacks a declared package entry file, or that file is empty/not a regular file | UI preparation owner derives required files from package manifests; its offline check refuses reuse and its existing preparation builds them | `ui=prepared` only after the final owner check passes; no arbitrary content-integrity claim |
| A package declares wildcard exports or typesVersions targets | The concrete-file check skips patterns, retains required direct entries and preserves typesVersions fallback groups | Patterns are not treated as literal files; no wildcard-output completeness claim |
| A typesVersions substitution lists concrete fallback alternatives | Its ordered alternatives form one requirement; the first existing nonempty regular target satisfies it, while mappings with patterns remain outside the concrete-file check | A valid later target is accepted; a fully concrete group with no ready target is rejected |
| Browser repair stalls | Bootstrap bounds the Playwright-owned repair to 45 minutes with a 30-second forced-stop grace | Timeout exits unsuccessfully and preserves the prior success receipt |
| A warm install runs the UI preinstall hook with a missing vendored dependency | Offline configuration is inherited by nested pnpm; missing dependencies force the explicit online fallback | A fetching attempt records `dependencies=fetched`, including nested UI resolution |
| Checksum, dependency operation or readiness fails | Bootstrap exits unsuccessfully before publishing another success | Earlier receipt keeps its own timestamp; changed tool files are not claimed to be rolled back |
| UI readiness is lost during dependency preparation | Final check calls the installed UI owner again | No new success receipt; the earlier timestamp remains |
| Installed recipe or UI owner no longer matches setup hashes | Installed-artifact check refuses maintenance | No new preparation success; setup is the owner that can publish a replacement recipe |
| A prior receipt lacks an observation field | Receipt projection records that field as unknown; capability checks still decide preparation | Available prior facts are retained; only verified completion publishes a new receipt |
| Platform invokes setup again | Idempotent setup performs the same capability checks | Reused identity/assets and `mode=setup` remain distinct facts; no maintenance or platform cache claim is invented |

## Nessa Cloud formats

- `crates/nessa-cloud-contract`: the generated copy of the contract in nessa-pages
  (types and test values). `generated/` is never edited; `tests/copy.rs` holds it to
  its digest.
- `crates/nessa-cloud-sealing`: the bytes of locks, sealed parts, signatures and
  approval numbers, held to the contract's test values by `tests/vectors.rs`. Its
  README maps each file to the library it uses.
- `crates/nessa-cloud-client-core`: after each try of a call, try again, wait or stop,
  and whether the change may have happened; when a socket pings and when silence ends it.
  No I/O. `*_proofs.rs` hold the Kani proofs.
- `crates/nessa-cloud-client`: the one client for Nessa Cloud, for a gateway and a phone.
  `domain/` has the token, addresses and what a device signs; `application/client.rs`
  tries, `signed_in.rs` calls for one sign-in and renews its token, `signing_in.rs` and
  `devices.rs` are the device routes, `socket.rs` is a socket that ends with its sign-in,
  `socket_worker.rs` keeps it open, `ports.rs` names what a caller supplies. `infrastructure/http.rs` and `web_socket.rs`
  send (feature `http`), `stand_in/` is the service in memory,
  which checks every signature and fails on demand (feature `stand-in`). Rules:
  [cloud-client.md](../../design/features/gateway/cloud-client.md).
- `crates/nessa-account-key-core`: what a device decides about the account key, with no
  I/O: letting a device in, which record to believe, the next upkeep step. Each
  `*_proofs.rs` holds the Kani proofs of the file beside it. Rules:
  [account-key.md](../../design/features/gateway/account-key.md).
- `crates/nessa-account-key`: runs those decisions. `application/keys.rs` keeps the key,
  `approvals.rs` lets devices in, `upkeep.rs` and `lock_again.rs` finish what a change
  left, `artifact_keys.rs` makes and shares artifact keys, `ports.rs` names what a caller
  supplies. `infrastructure/cloud.rs` calls the key service through `nessa-cloud-client`; `stand_in.rs` is one in memory
  that can fail on demand (feature `stand-in`). `application/signed_in.rs` is the
  one owner of "this sign-in still counts": work holds its pass, and signing out waits
  for it ([how](../state/services/gateway/sign-in-door.md)). `keeper.rs` runs the background work and the app's changes;
  `infrastructure/sqlite.rs` keeps the device's encrypted database and `vault_codes.rs`
  its recovery code. Its README says how to use it.
- `crates/nessa-gateway-cloud/src/nessa_cloud/account_key`: device names, and the adapters from
  the gateway's sign-in, history and clock. `methods/account_key/` answers the app,
  `nessa-server/src/composition/account_key.rs` composes it. Rules:
  [account-key-connection.md](../../design/features/gateway/account-key-connection.md).

## Publishing pages

- `crates/nessa-publish-core`: the decisions of a publish and the bounds of a page's
  name and note, with no I/O. `publish_proofs.rs` holds the Kani proofs.
- `crates/nessa-publish`: publishing, going back, access and take-down for pages on
  Nessa pages. `application/` has the steps and ports, `infrastructure/` the calls
  through `nessa-cloud-client`, the SQLite ledger and a stand-in for the service; `tests/pages/` runs over
  both.
- `crates/nessa-gateway-cloud/src/nessa_cloud/publish`: the signed-in account, artifacts,
  audit files and the agent's question. `methods/pages/` answers the app, and
  `crates/nessa-server/src/composition/pages/composing.rs` builds it.
- `crates/nessa-conversation/src/application/agent_pages.rs` is the port behind the
  `publish_page` tool; `service/publishing/publish_page.rs` asks the person.

## Channel workspaces

`crates/nessa-gateway-machines/src/workspaces/` owns Boat connection settings and VM
allocation receipts: `domain` contains values and failures; `application` orders
allocation through Settings, Assignments, Provider and RecoveryAudit ports in
`application/workspaces.rs`; `infrastructure`
implements encrypted vault settings, private receipt files, and the Boat
provider adapter `infrastructure/boat.rs` over workspace-sdk `BoatMachines`
(create, admission checks, ready, stop, roll back) with the SDK workspace
connection behind `infrastructure/ssh.rs`. `domain/workspace.rs` owns legal
receipt histories. `domain/environment.rs` owns immutable environment identity,
the environment name Nessa admits (`EnvironmentIdentity::admits`) and bounded
refusal evidence; the SDK checks provider state and VM receipts, and the
adapter maps its refusals into these values. `assignments.rs` retains proof and terminal
refusals in private histories, while old receipts are read only as Unverified.
Tests live in `tests/workspaces`; real-provider
verification lives in `scripts/workspaces`. Composition maps recovery evidence into the
existing durable EnvironmentAudit store; failed receipt publication retains its
VM target independently of the assignment writer and initiating observer.

Ordinary VM lifetime preferences use the existing gateway `config.json`, through
the `RuntimeSettings` port and the Boat-specific `ConfigBoatRuntimeSettings` adapter
in `boat_runtime_settings.rs`. The adapter shares
`ConfigJson` publication and locking with other settings editors; only Boat
credentials use the vault. Requested/outcome records in `boat-runtime-audit`
retain the scoped choice and publication result. Runtime settings and their
audits participate in the existing configuration and environment-audit backup cuts.
The pure `crates/nessa-conversation/src/settings.rs` rule resolves typed
choices from broadest to most specific: an absent choice inherits its parent,
while a present choice wins
even when its value is explicitly nullable. Storage schema, scope identity,
authorization and publication remain with each setting's owning feature.

Conversation placement and main-agent identity remain in `conversation`.
Its platform-neutral placement contract owns the workspace retention bound;
the operational catalogue and Unix cache consume that same definition.
Its lifetime values identify the global or channel target and use the shared
inheritance rule for the current default and channel override. A future parent
scope supplies another ordered choice when its identity exists; the resolver
does not invent a project hierarchy. `workspace_runtime_config.rs` reads the pair from
one document. The shared channel store resolves membership before allocation;
the Boat adapter applies the selected lifetime on VM creation and archived resume.
`application/artifact_channels.rs` is the port
for artifact streams. `channels.sql` owns the current schema; its two forward
migrations preserve Local defaults and add the main replacement journal.

The desktop composes a narrow Boat settings gateway into `BoatRow`; the shared
`boat-runtime-control` edits the global default there and per-channel overrides
from `workspace/ui/channel-settings`, the project settings window: one file per
page, with Where it runs inside General. Its Model and Who does what rows use
the chat's own `ui/catalogue-model-picker.tsx`. Channel draft
placement is a projection sent to the gateway, and navigation uses the gateway's
current main conversation ID. See [ADR 1160](../adr/todo/1160-boat-workspaces.md) and
[lifetime settings](../adr/todo/1168-boat-vm-lifetime.md).

## Building one app together

Several people publish one app from their own computers through
[`nessa-builders`](../../crates/nessa-builders/src/lib.rs). Its rules are
[building one app together](../../design/features/gateway/page-builders.md); its
charts are [Build one app together](../state/services/gateway/page-builders.md) and
[Test one draft together](../state/services/gateway/page-draft.md).

| Where | What it owns |
| --- | --- |
| `crates/nessa-builders-core` | With no I/O: whether a version has a release in it, what taking the live version in does, when a merge waits, and when a draft may go live |
| `crates/nessa-builders/src/domain` | Page links without their name, the one file of a page, digests and request ids, and the problems |
| `crates/nessa-builders/src/application` | `PageBuilders`: standing, taking in, copies, drafts, people and saves. The ports are in `ports.rs` |
| `crates/nessa-builders/src/infrastructure` | The contract's requests and answers over `PagesWire`, the SQL record of releases and of requests, the audit files, and `stand_in` with faults a test can order |
| `crates/nessa-gateway-cloud/src/methods/pages/people.rs`, `builds.rs` | The `pages.*` requests of builders, mapped to `PageBuilders` |
| `crates/nessa-gateway-cloud/src/methods/pages/refusals.rs` | What a page refusal tells the app: which limit was reached, whether the pause is for everybody, and whether the change may have happened |
| `crates/nessa-gateway-cloud/src/methods/pages/building.rs` | Opens one sign-in for each request and gives it to every part the request uses: the wire, the shelf, the release maker, the keys and the page views |
| `crates/nessa-gateway-cloud/src/nessa_cloud/builders` | The builders' ports in the gateway: `shelf.rs` over the artifact store, `wire.rs` over the signed-in account, `maker.rs` over publishing, `keys.rs`, and `gate.rs`, where publishing asks whether a version may go live |
| `crates/nessa-server/src/composition/pages/composing.rs` | Puts publishing and `PageBuilders` together, over the leader's `page-builders.sqlite3` |

```text
page_people, page_builds      publishing
       │ call                     │ may_go_live, made, who_published
       ▼                          ▼
application::PageBuilders ──decides with──▶ nessa-builders-core
       │ asks
       ▼
application::ports
  Pages           ◀── infrastructure::WirePages ──▶ PagesWire ◀── OneSignIn, StandInPages
  Shelf           ◀── ArtifactShelf, StandInShelf
  ReleaseRecords  ◀── infrastructure::SqlReleaseRecords
  KeptRequests    ◀── infrastructure::SqlReleaseRecords
  PageKeys, KeyTurn ◀── shared_docs::BuilderKeys, PageKeysNotReady, StandInKeys
  ReleaseMaker    ◀── PublishedReleases, StandInMaker
  BuildersAudit   ◀── infrastructure::DurableBuildersAudit
```

`PageBuilders` as the server makes it belongs to nobody: what needs a sign-in in
its wire, shelf, maker and keys is refused. A request gets its own from
`PageBuilding::for_one_sign_in`. Publishing asks through the gate, which puts in
only the wire of the sign-in publishing already has. The keys of private pages
look the sign-in up themselves, so `KeysOfOneSignIn` holds the request's pass
while they work. Signing out waits for it, refuses new work meanwhile, and stops
a read that takes too long ([KEYRUN-013](../../design/features/gateway/account-key-connection.md)).

Which artifact is a page's is publishing's record; the shelf asks it and keeps
no copy. The methods answer `not_supported` on a gateway that has no Nessa
Cloud or could not open its records, and publishing puts nothing live while the
gate has nobody to ask. The keys of private pages come from shared documents;
when those could not start, `PageKeysNotReady` refuses what needs a key.

## Keys of cloud machines

[`nessa-machine-keys`](../../crates/nessa-machine-keys/src/lib.rs) keeps which keys
of cloud machines were given up, in SQLite on one computer and Postgres for a
team. It is the `IRetiredKeys` that workspace-sdk's `CloudMachines` asks. The server
opens it for Cloud Boxes. Its
rules are [keys of machines that were given up](../../design/features/gateway/machine-keys.md).

[`nessa-cloud-box-core`](../../crates/nessa-cloud-box-core/src/lib.rs) decides, with
no I/O, what each answer of the cloud means for a Cloud Box (`life.rs`), and
whose each machine on an account is (`whose.rs`). `workspaces/application/cloud_boxes`
in `nessa-gateway-machines` saves and carries out what it decides: making and waking
(`bring_up.rs`), sleeping, removing, and the sweep of each account. Its rules are
[the machines of Cloud Boxes](../../design/features/gateway/cloud-box-machines.md).

## Threads on other machines

[`nessa-away-core`](../../crates/nessa-away-core/src/lib.rs) decides, with no I/O, the
next step of a thread whose turns run on another machine: where its files are and
whether its machine is held. [`nessa-away`](../../crates/nessa-away/src/lib.rs) carries
the steps out. `application/aways.rs` admits a thread and runs a turn, `steps.rs`
performs one step, `far_turn.rs` sends the turn to the other gateway and reads it
back, and `keeper.rs` looks at every such thread after a turn and after a restart.
Its adapters are the thread's git worktree (`worktrees.rs`), the folder move of
workspace-sdk (`carrier.rs`), and the lease and agent port (`environment.rs`,
`provider.rs`), so that the conversation service runs such a thread as any other. `nessa-conversation`'s
`application/other_machines.rs` is the port it is asked through, and
`nessa-server/src/composition/away.rs` puts them together, with the machines of
`CloudBoxes` (`away/box_machines.rs`). `nessa serve-folder` is
the other end of a folder move. Its rules are
[threads on other machines](../../design/features/agents/away-threads.md).

A whole chat that moves is in the same crate, since it carries its files the same
way. `application/chats/moves.rs` is the side of the computer where the chat began,
and `copies.rs` that of the box. `wire.rs` turns their calls into typed answers,
`presentation/` answers `sessionPlaces.*` and `sessionCopies.*`, and `chat_records.rs` keeps
where each chat runs. The next step is
[`nessa-away-core`'s](../../crates/nessa-away-core/src/chat.rs) `ChatPlace::next`.
`moved_chats.rs` is what the conversation service asks before it opens a chat and
what it tells that one was deleted, which `ChatMoves::forget` then finishes. The service lets a chat go and takes it back in
`service/moving/leaving.rs` and `arriving.rs`, and `nessa-session-store` packs and
unpacks a history (`history_copy.rs`, `history_file.rs`). Its rules are
[moving one chat to the cloud and back](../../design/features/agents/chat-move.md).

A chat on this computer that was asked to work in its own copy uses the same worktrees.
`application/own_copies.rs` makes the copy before the chat is, keeps a record of it
(`copy_records.rs`) and clears it when no chat came or the chat was deleted.
`infrastructure/working_copies.rs` is how `nessa-conversation` asks, through the port in
`application/working_copies.rs` there. Its rules are
[a chat that starts from a branch](../../design/features/gateway/chat-base.md).

A chat that is handed to another person uses the same record and the same file.
`domain/chats.rs` names the two kinds, handed off and received, which no order between
machines changes, and `unpack_history_as` in `history_file.rs` takes a history in under
an ID of the receiver's own. [`nessa-handover-core`](../../crates/nessa-handover-core/src/lib.rs)
decides, with no I/O, the next step of each side from how the invitation stands, and its
tests try both computers in every order. `parcel.rs` in `nessa-cloud-sealing` is what a
parcel is sealed and signed as, and `parcels.rs` in `nessa-account-key` locks, signs and
opens one with the people's account keys. `application/chats/handovers.rs` in
`nessa-away` does the steps, `parcels.rs` there seals and sends a packed history, and
`presentation/handovers.rs` is what the window calls, `handovers.*`. How the invitation
stands is asked of Nessa Cloud each time, through `InvitationDesk` in
`handover_ports.rs`, which
[`composition/away/invitation_desk.rs`](../../crates/nessa-server/src/composition/away/invitation_desk.rs)
connects. Its rules are
[handing a chat to a person and back](../../design/features/agents/handover.md).

A chat on a box uses a folder on this computer through `application/folders/`:
`calls.rs` on the box holds what its chats want, `runs.rs` here fetches it and answers,
and `presentation/folder_calls.rs` is the call between them, `folderCalls.*`. What may
be done is decided and done in `nessa-conversation`
(`application/service/tools/linked_folders.rs`), over the same folder access that a
paired peer's folder has. The agent's tool is `mcp_servers/linked_folder_tool.rs`, and a
person links folders through `nessa-gateway-people`'s `folders/links.rs`. Its rules are
[linked folders](../../design/features/agents/linked-folders.md).

In the window, `src/desktop/workspace/model/chat-place.ts` says which gateway runs a chat,
`model/chat-rows.ts` makes one row and one conversation from what this computer and the box
say of it, `adapters/gateway/chat-places.ts` reads where chats are, `adapters/store/chat-move-commands.ts`
moves one with the steps in `cloud-steps.ts`, which a project's switch uses too, and
`ui/chrome/chat-place.tsx` and `cloud-sign.tsx` show it.

A chat handed to a person is `model/handover.ts` there: who may write, what is offered and
what is said. `adapters/gateway/handovers.ts` reads what is handed over and who asks, over
the same `followed-list.ts` as the places, and `adapters/store/handover-commands.ts` gives
the orders. `ui/handover/` is the bar, the dialogs and the menu items, and
`src/desktop/handovers/` the Handoffs of a project, a tab of its
New tab, with a sidebar row for the layouts that have no New tab.
