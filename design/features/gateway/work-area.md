# Feature: The gateway's work area

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "the goal is to maximally
cover this decrease our build times and blat raidus for any change use DDD to
properly seperate concers and build hexagoanl design and dependency inversions
and such so we can maximally test everything as well"
([issue 2634](https://github.com/nessalabs/nessa-agent/issues/2634)).

The work area is what sessions work on: artifacts, issues, plugins and the
records plugins keep. Its handlers and the parts behind them sat in
`nessa-gateway`, so a small change to one compiled the whole gateway again.
Nothing a person sees changes. [One way into the gateway](gateway-call.md) owns
how a request reaches an area, and [Borders and build times](../tooling/borders.md)
owns which crate may name which.

## Requirements

- **WORKAREA-001**: What installing, updating, setting up and removing a plugin does is decided in `nessa-installed-apps`, which itself touches no file, database, telemetry or wire contract. The types of the package crate it uses still live beside that crate's store.
  Required scenarios: the-border-check
- **WORKAREA-002**: Work on the plugin store runs away from the async threads, in the run that asked for it. Work that breaks is answered as lost, and the caller is told that the store is unavailable.
  Required scenarios: keeps-its-run, breaks, never-ran
- **WORKAREA-003**: The sizes a transfer allows are the sizes the wire contract publishes.
  Required scenarios: the-build
- **WORKAREA-004**: Listing, making, renaming, moving and deleting a folder do what the Library's own rules say ([FOLDER-001 to 010](library-folders.md)), through a typed handler that asks one port, `Library`.
  Required scenarios: each-method, a-list-goes-on
- **WORKAREA-005**: A folder method refuses only with its own codes and the shared ones. Such a refusal says that nothing happened. What is not a folder, a name or a place is refused before the Library is asked.
  Required scenarios: the-real-library, each-rule-on-each-method, a-bad-request
- **WORKAREA-006**: A folder change that ended without the Library's own answer says that it may have happened, also when it is not sure that it did not. Asked again with the same request, it gets the answer of the first time and is made once.
  Required scenarios: lost-answer, store-away, a-list-changes-nothing
- **WORKAREA-007**: Every folder method first asks the area's door whether this caller may use the Library. A caller it refuses reaches nothing. A change is made as the caller, under the request's id.
  Required scenarios: the-door-refuses, as-the-caller, a-paired-device-through-the-real-gate, no-library
- **WORKAREA-008**: Each of the six MCP server methods answers what the owner of the stored servers or of the sign-ins says, typed, and no answer or refusal carries a variable's value. A caller the gate refuses reaches neither owner.
  Required scenarios: each-server-method, names-only, typed-inspection, went-live, the-gate-refuses
- **WORKAREA-009**: An MCP server method refuses only with its own codes and the shared ones, and says whether the change may have happened. A gateway that manages no servers says so. Only a remote server at the listed revision is signed in or out.
  Required scenarios: whether-it-may-have-happened, nothing-to-manage, a-sign-in-that-did-not-begin, which-server
- **WORKAREA-010**: An answer fits one frame for the longest request id. An inspection drops tools from the end and says so. A list is refused with its revision, so that a remove still works, and a save whose list would not fit with every remote server signed in is refused before it is written.
  Required scenarios: drops-tools, whole-up-to-the-last-byte, a-list-past-the-frame, once-signed-in, a-remove-recovers

## Plan

| Part | Crate | Layer |
| --- | --- | --- |
| Use cases of plugins, and the ports `AppStore`, `AppsAudit`, `AppCredentialAuthority`, `AppConversations`, `AppProjects` | `nessa-installed-apps` | use cases |
| The plugins' store and audit | `nessa-gateway-work` | adapters |
| Handlers of `folder.*`, and their port `Library` | `nessa-gateway-work/src/folders` | adapters |
| Handlers of `mcpServers.*`, and their ports `StoredServers` and `SignIns` | `nessa-gateway-work/src/mcp_servers` | adapters |
| Putting them together | `nessa-server/src/composition/installed_apps.rs` and `work_area.rs` | composition |

The store is synchronous, so its port has two parts: the work itself, and
`runner`, which says how that work leaves the async threads. `HeldStore` owns
the one lock and brings the answer back. Work that started finishes, also when
nobody waits for it any more, so a runner may not stop it.

`folders/service.rs` is the only file of the folder handlers that calls the
conversation service; the port takes and gives the service's plain values. It names each refusal that comes before the service's one
transaction or rolls it back. Any other error counts as lost. The wire's form of a
place is in `nessa-conversation/src/library_wire.rs`, because the methods of
artifacts, still in the gateway, need it too.

The door is a port of its own, because the way in admits a paired device to a
read as its owner. That it is paired is known to the gateway's receiver bindings.
`WhoseLibrary` in `nessa-gateway/src/product/library_door.rs` asks them, with the
same check the methods of artifacts use, and `nessa-server` hands it to the area.

A gateway without conversations has no Library, so after the door each method
answers `unknown_method`: this gateway does not offer it. The methods of artifacts still say
`conversations_not_configured` there.

`mcp_servers/service.rs` is the only file of those handlers that names the two
owners: `McpServerSettings` for the list, its changes and an inspection, and
`AuthorizationOwner` for signing in and out. An app's CSP and permissions and a
server's own error have their wire form in
`nessa-conversation/src/mcp_apps_wire.rs`, because the methods of MCP Apps, still
in the gateway, need it too.

What still sits in `nessa-gateway`, and why:

- The handlers of `apps.*`. They read and end transfers that belong to one
  connection, and the way in doesn't know the connection yet.
- What a plugin itself calls (records, issues, artifacts). Plugins don't come
  through the way in yet.
- The words of `nessa-apps-core` in the `apps.*` handlers. The gateway reads them
  through `nessa-installed-apps`, and stops when the handlers move.
- The tests of the use cases in `crates/nessa-gateway/tests/installed_apps`.
  They measure a list with the gateway's own answer, so they move with the
  handlers.

## Verification

- WORKAREA-001: `nessa-installed-apps` in `scripts/architecture/crate-layers.json`,
  checked by `node scripts/check-architecture.mjs`.
- WORKAREA-002: `store_work_keeps_its_run_and_a_broken_one_is_lost` in
  `crates/nessa-gateway-work/src/installed_apps/store.rs` for the real store, and
  `crates/nessa-installed-apps/tests/store_work.rs`.
- WORKAREA-003: two compile-time assertions in
  `crates/nessa-gateway/src/product/installed_apps.rs`.
- WORKAREA-004 to 007: tests named `spec_workarea_<number>_…` in
  `crates/nessa-gateway-work/tests/folders.rs`. They ask through the way in, over the
  real conversation service with its records in memory, and over a stand-in for
  what that service can't be made to say. The paired device asks the gateway's own
  gate, in `crates/nessa-gateway/tests/product/socket/subscriptions/artifacts.rs`. That a repeat is remembered in the SQL
  store too is `spec_folder_004_every_folder_change_sent_again_gets_its_first_answer`.
- WORKAREA-008 to 010: tests named `spec_workarea_<number>_…` in
  `crates/nessa-gateway-work/tests/mcp_servers.rs`. They ask through the way in, over
  the real settings with a real child process and a file in a temporary folder, and
  over stand-ins for what those can't be made to say. That a member without the
  grant is refused by the gateway's own gate is
  `s1_mcp_servers_are_forbidden_without_credential_manage_before_params` in
  `crates/nessa-gateway/src/product/socket.rs`.
