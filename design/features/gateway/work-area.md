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
- **WORKAREA-011**: What connecting, keeping, using and ending a GitHub sign-in does, for a person and for a team's app, is decided in `nessa-github-access`. It reaches GitHub, the vault, the audit and the signing key only through ports.
  Required scenarios: the-border-check
- **WORKAREA-012**: Work on a GitHub sign-in that outlives the request that asked for it (waiting for the person at GitHub, renewing a token, finishing a team app's registration) runs in the run of that request.
  Required scenarios: the-spawner-keeps-its-run, waiting, renewing, registering
- **WORKAREA-013**: On a gateway without a GitHub sign-in, or while its vault is locked, every `github.*` method refuses before it does anything: GitHub, the live events and the audit are not touched.
  Required scenarios: each-method
- **WORKAREA-014**: Connecting, cancelling and signing out are done, and recorded, as the caller. Signing out turns live events off before the sign-in is deleted.
  Required scenarios: connect-and-cancel, choose-and-sign-out, no-live-events
- **WORKAREA-015**: A sign-in method refuses with its own codes, and says that nothing happened only when that is sure. An answer that can't be put together after a change leaves the change unknown.
  Required scenarios: each-live-refusal, live-events-unreadable, connect-refused, cancel-unrecorded, sign-out-fails
- **WORKAREA-016**: A `github.*` request works within the vault's unlock that admitted it. After another unlock it changes nothing more, and what it read is not told. A write that GitHub was already asked for is unknown.
  Required scenarios: a-queued-sign-out, a-lock-during-the-live-choice, a-lock-during-each-read-and-write
- **WORKAREA-017**: What a caller got wrong never reaches GitHub. When GitHub refuses a write because of who asks, how often or for what, nothing happened. After any other failure the write is unknown.
  Required scenarios: each-github-failure-on-each-method, each-bad-request, an-unreadable-write
- **WORKAREA-018**: Repositories and comments are told as GitHub has them, cut to what one answer holds, and say when they were cut. Comments and reactions are written as asked; removing a reaction that is gone succeeds.
  Required scenarios: every-installation, a-long-list, long-comments, each-write
- **WORKAREA-019**: A feed joins a pull request to the issue it closes, is told as long as one repository could be read, and says when it was cut. Open issues and pull requests are told before closed ones. A feed names each repository whose open issues, and each whose open pull requests, it doesn't all tell. When rows and checks don't both fit, checks are left out first, and failing ones last.
  Required scenarios: joined, no-repositories-named, nothing-read, a-long-feed, open-before-closed, more-open-issues, many-checks
- **WORKAREA-020**: Only a plugin reaches `records.*`, and only its own records, whoever else the gate admits. A write or a delete that the store or the audit failed is unknown.
  Required scenarios: only-a-plugin, no-plugins-here, a-full-store, who-is-audited, own-records, a-failed-audit, a-failed-write
- **WORKAREA-021**: Listing, opening, making, renaming, moving, deleting and linking an artifact are the area's. They ask the conversation service through the port `Artifacts`, behind the same door as the folders.
  Required scenarios: each-method, link-and-unlink, opened-in-a-chat
- **WORKAREA-022**: Each of these methods says why it was refused in its own codes, and that nothing happened. A change whose end the store didn't tell may have happened; a read never says so.
  Required scenarios: every-rule-on-every-method, a-lost-change, a-bad-request
- **WORKAREA-023**: A caller who may not see the Library, or a gateway without chats, is refused before anything is asked.
  Required scenarios: a-closed-door, no-chats
- **WORKAREA-024**: Reading an artifact's versions and comments, commenting on it and revising it are the area's, through the port `Contents`. A chat that is named is asked for first, through `ArtifactDoor`, and a share then opens it as its owner does. A list of versions says whether someone gave the artifact its name (ARTSTORE-032). Only a person on their own gateway leaves the chat out, or names `null`. A comment is signed by whoever wrote it.
  Required scenarios: without-a-chat, in-a-chat, who-leaves-the-chat-out
- **WORKAREA-025**: Each of these methods says why it was refused in its own codes. A change that failed before it began did not happen; one whose end the store didn't tell, or whose answer could not be read back, may have. What the code leaves out is in the log.
  Required scenarios: every-rule-on-every-method, a-lost-change, saved-but-not-read-back, a-bad-request
- **WORKAREA-026**: A closed door lets nothing be asked of the port, and a gateway without chats has none of these methods.
  Required scenarios: a-closed-door, no-chats, a-door-told-by-its-code
- **WORKAREA-027**: What a person does with one issue is the area's: editing it, moving its status, giving its lead and helpers, commenting, linking, and reading its long text, its sub-issues and its linked GitHub work. An edit changes only what it names. `null` takes the parent or the lead away, and is refused for everything else that can be left out here.
  Required scenarios: an-edit, null-where-it-takes-away, every-status, threads-and-links, reads, the-lead
- **WORKAREA-028**: The gateway says whose issues a caller reaches, through the port `IssueDoor`, before anything is read or changed, and what it holds lasts until the answer. A share comments as a share, so the lead isn't sent it. A visitor from another organization goes through the same port as everybody, which lets it read and comment what was shared with it and nothing else. A plugin without a project reaches none of these methods, and no plugin reads the linked GitHub work. What a plugin with a project may do is in [managed work](managed-work.md).
  Required scenarios: a-share-and-the-owner, no-project-and-no-name, a-closed-door
- **WORKAREA-029**: Each of these methods says why it was refused in its own codes. A save whose end the store didn't tell may have happened. A change waits while its project moves to another owner.
  Required scenarios: every-method, a-lost-save, a-moving-project
- **WORKAREA-030**: Handing an issue to a new thread starts one only when the issue can still take it, and deletes the thread when the hand-off fails, unless the issue turns out to be led by it. When it isn't known whether a thread was started, the answer says so.
  Required scenarios: stale-and-closed, refused-after-the-start, a-lost-save, a-thread-that-may-exist
- **WORKAREA-031**: Everything a person does with plugins (looking at a package, installing, updating, stopping and removing one, its permissions, its sign-in, and what the team approves or blocks) is the area's. It calls the use cases of `nessa-installed-apps`, as the caller and under the request's id.
  Required scenarios: installed-changed-and-removed, approves-and-blocks
- **WORKAREA-032**: A package too large for one frame is sent and read in parts that belong to the connection that began them. No other connection can name them, and they go when it ends.
  Required scenarios: no-other-window, read-back-in-parts, gone-with-the-window
- **WORKAREA-033**: Each of these methods says why it was refused in its own codes. A change that failed once it had begun may have happened. What is not well formed is refused before anything is asked, and a gateway that keeps no plugins says so.
  Required scenarios: whether-anything-happened, not-well-formed, no-plugins-here
- **WORKAREA-034**: The apps a person always allows are listed until they are taken back, through the port `TrustedApps`. Taking one back that did not answer may have happened.
  Required scenarios: listed-until-taken-back, did-not-answer
- **WORKAREA-035**: What a plugin's window asks of its own MCP server and of its chat (calling a tool, reading a resource, sending a message, giving the model context, and letting the window go) is the area's, through the port `AppCalls`. The way in ends a call when its caller leaves. A request past the schema's bounds reaches no chat.
  Required scenarios: each-method, past-the-bounds, a-refused-caller, no-chats, the-largest-resource
- **WORKAREA-036**: Each of these methods says why it was refused in its own codes, and whether anything may have happened, as `refused_command` in `nessa-conversation` decides. A server's own error keeps its number and its message.
  Required scenarios: every-method, a-server-s-own-error, an-unlisted-code
- **WORKAREA-037**: A plugin that saves a file gets a chat of its own for each request, through the port `AppSaves`: the same request names the same chat again. Only a plugin saves this way. A refused save says that it may have begun, because its chat may be there already. It names an agent that did not start and a project that is gone, and it waits as long as starting an agent may take.
  Required scenarios: a-saved-file, a-retried-save, only-a-plugin, refused-after-it-began, an-agent-that-did-not-start
- **WORKAREA-038**: Making an issue is the area's. The caller's right to make it is asked once before a lead chat starts, so that none starts for a refused one, and again when the issue lands. A lead chat that leads no issue after a refusal is taken away, for a hand-over too. A chat that a plugin started stays, because a plugin can't delete a chat. A refusal says that it may have happened unless the chat is known to be gone. When the start of the chat itself was broken off, the refusal always says so, because the start may still finish. A save whose end isn't known keeps the chat, so that the same request finds it again (MANAGE-003).
  Required scenarios: everything-it-was-given, a-bad-request, a-lead-whose-issue-did-not-land, a-lead-that-may-exist
- **WORKAREA-039**: A list and a read show only issues of projects the caller sees. A list over a shared board names its project. A page past one frame ends early and says that there is more.
  Required scenarios: a-hidden-project, a-later-page, a-shared-board
- **WORKAREA-040**: A plugin makes, lists and reads issues as itself, and only when it has a project of its own. Each project it reaches is asked of its rights again. The head of its list tells nothing of issues it isn't shown. A visitor reads what was shared with it and makes none.
  Required scenarios: a-plugin-as-itself, a-plugin-without-a-project, a-visitor
- **WORKAREA-041**: Where a project takes its issues from is read, chosen and brought up to date by the area. Only the person whose board it is chooses a tracker's program or leaves it, and is offered one. While that choice is saved, the caller's rights and the owner of the project can't change. A change begun is finished, also when nobody waits for it any more.
  Required scenarios: nessa-and-github, a-bad-source, choosing-and-leaving-a-provider, a-share, plugins-and-visitors, a-moving-project
- **WORKAREA-042**: A tracker's own page is opened, used and closed through the port `Trackers`. It belongs to the connection that opened it. When the board it stands on is taken away, the page ends.
  Required scenarios: open-use-and-close, a-board-taken-away
- **WORKAREA-043**: A person tries a tracker's program and closes an item in it through the same port. A plugin or a visitor does neither. Before the program is started, the caller's rights and their browser sign-in are asked again, on the connection they came by; a request whose connection has already ended starts nothing. A try or an update that began before is finished in the background, while a close is stopped before it writes. A refusal says that it may have happened from the moment the program is allowed to start, also when it then fails to start. Before that moment it says that nothing happened, also when the end couldn't be put on record. A second close under a request name that is still held is refused and changes nothing.
  Required scenarios: every-refusal, plugins-and-visitors
- **WORKAREA-044**: A range of a file is read from the one chat or the one artifact that the request names, through the port `HeldFiles`. A request that names both or neither, or a file that can't exist, is refused before anything is looked for.
  Required scenarios: from-a-chat-and-from-an-artifact, a-bad-request, every-refusal
- **WORKAREA-045**: A repository's open or closed issues are listed to the end, a part at a time and without its pull requests. The list is read live: an issue closed between two parts can hide another until the next listing. What an issue or a pull request says is told whole. When one answer can't hold it, the end is left out and the answer says so.
  Required scenarios: every-open-issue, closed-issues, a-long-description
- **WORKAREA-046**: A pull request is told with what a person decides on: what it says, its reviews with how many notes each left on lines, its checks, whether GitHub would merge it now, and the ways this person may merge it. While GitHub is still working out whether it can be merged, the answer says so. Checks that can't be read leave the rest readable. When one answer can't hold it all, the oldest reviews and the end of the text are left out, and a failing check is kept before a passing one. The answer says what is missing, and never says that all checks passed when one could not be read or when a check and a status of the same name disagree, or that it is approved when not every review was read. When there are more notes on lines than are read, it says that the counts are not complete.
  Required scenarios: what-decides-on-it, many-reviews, many-notes, unread-checks, a-merged-pull-request, a-long-pull-request
- **WORKAREA-047**: The files a pull request changes are listed to the end, a part at a time, with the changed lines of each and the commit the part was read at. The changed lines of one file that no answer can hold are cut after a whole line, and the file says so.
  Required scenarios: to-the-end, a-long-diff
- **WORKAREA-048**: A pull request is merged only at the commit the person saw. A branch that has moved on, and a pull request that GitHub doesn't merge as it stands, are refused in words of their own, with nothing merged. It is put to GitHub by the sign-in that was there when it was asked, or not at all. When GitHub refuses, or doesn't answer, the pull request is read once more: merged at that commit is answered as merged, so asking again after a lost answer is safe. What is still not known is said to be not known. A merge that was begun is finished and recorded, also when nobody waits for it any more.
  Required scenarios: the-head-that-was-seen, another-sign-in, refused-or-unanswered, nobody-waits, a-lock-meanwhile
- **WORKAREA-049**: A merge and a new issue are recorded before GitHub is asked, with who asked, for what, and in which request, and again with what became of it. What can't be recorded beforehand isn't begun. When GitHub made the change and that can't be recorded, the answer says that it may have happened. What GitHub doesn't find and what it refuses are told apart from GitHub being out of reach.
  Required scenarios: an-issue-made-once, an-unwritable-record, every-refusal

## Plan

| Part | Crate | Layer |
| --- | --- | --- |
| Use cases of plugins, and the ports `AppStore`, `AppsAudit`, `AppCredentialAuthority`, `AppConversations`, `AppProjects` | `nessa-installed-apps` | use cases |
| Handlers of `plugins.*`, their port `TrustedApps`, and the parts one connection sends (`HeldTransfers`) | `nessa-gateway-work/src/installed_apps` | adapters |
| The plugins' store and audit, their chats and projects | `nessa-gateway-work/src/installed_apps` | adapters |
| GitHub sign-in, the team's app and its tokens, and the ports `GithubTokenStore`, `GithubAccess`, `GithubAudit`, `GithubAppRegistry`, `AppJwtSigner`, `Tasks` | `nessa-github-access` | use cases |
| The sign-in in the vault, its audit, the app's RSA signature and background work | `nessa-gateway-work/src/github` | adapters |
| Handlers of the Library's nine `artifacts.*` methods, and their port `Artifacts` | `nessa-gateway-work/src/artifacts` | adapters |
| Handlers of an artifact's versions, comments and revisions, and their ports `Contents` and `ArtifactDoor` | `nessa-gateway-work/src/artifacts/contents` | adapters |
| Handler of `artifacts.create`, a plugin's own file, and its port `AppSaves` | `nessa-gateway-work/src/artifacts/saved.rs` | adapters |
| Why a method that opens a chat was refused | `nessa-gateway-work/src/chat_refusals.rs` | adapters |
| Handler of `artifacts.read`, and its port `HeldFiles` | `nessa-gateway-work/src/artifacts/files.rs` | adapters |
| Handlers of `issues.*` and `issueProviders.*`, and their ports `IssueDoor` and `Trackers` | `nessa-gateway-work/src/issues` | adapters |
| How issues are sent | `nessa-issues-wire` | use cases |
| Handlers of `records.*` | `nessa-gateway-work/src/records.rs` | adapters |
| Handlers of `github.*`, and their port `LiveEvents` | `nessa-gateway-work/src/github` | adapters |
| Handlers of `folders.*`, and their port `Library` | `nessa-gateway-work/src/folders` | adapters |
| Handlers of `mcpApps.*`, what a plugin's window asks, and their port `AppCalls` | `nessa-gateway-work/src/mcp_apps` | adapters |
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

`issues` calls `IssuesService` itself: it is a use case already, and its tests run
over a store in a temporary folder. The area has two ports there. `IssueDoor` says
whose issues a caller reaches; the gateway answers it with `IssueAccess`, the same
check that following issues asks. `Trackers` is a tracker's own program: the gateway
answers it with `TrackerAccess`, because that program's launches, the pages a
connection holds and the check before each answer are its own.

`ProviderConnection` keeps what one connection has of a tracker: its open pages, and
the rights each running close was let in with, by the frame that asked. The socket
makes one when it opens and ends it when it closes, so a close still running then
writes nothing more.

`HeldFiles` is answered by `FileAccess` in the gateway: a chat's file may lie in the
attachments of this gateway, in an artifact's store or with the peer that shares the
chat, and which of them may be read is the gateway's check.

`HeldTransfers` keeps the parts of each connection, and `nessa-server` hangs it on the
way in, which tells it when a connection opens and ends. The use cases give every
connection its room from one shared limit.

The Library's door is a port of its own, because the way in admits a paired device to a
read as its owner. That it is paired is known to the gateway's receiver bindings.
`WhoseLibrary` in `nessa-gateway/src/product/library_door.rs` asks them, with the
same check the methods of artifacts use, and `nessa-server` hands it to the area.

A gateway without conversations has no Library, so after the door each method
answers `not_supported`: this gateway does not offer it. `artifacts.read` does too.

`mcp_servers/service.rs` is the only file of those handlers that names the two
owners: `McpServerSettings` for the list, its changes and an inspection, and
`AuthorizationOwner` for signing in and out. An app's CSP and permissions have
their wire form in `page_limits.rs`, which its page and an inspection share. A
server's own error has its in `nessa-product-codecs/src/mcp_apps.rs`, because the
methods of a plugin's window need it too. How such a window is named is there as well (`names_an_app`): the gateway
counts the calls of each window in its socket and reads the name the same way.

The `github.*` handlers share one lock for what changes the sign-in, so a sign-out
that waited for a connect still knows which unlock admitted it. The live events of
GitHub's webhooks stay in the gateway's `github_relay`, which puts them
behind the port `LiveEvents` in `infrastructure/relay_events.rs`.

Merging a pull request and making an issue are use cases of `nessa-github-access`
(`changes.rs`): they own the two records around the request to GitHub and the second
look at a pull request. The handlers in `github/changes.rs` only read the request and
name the refusal. The records are files of the same audit as the sign-in's.

What still sits in `nessa-gateway`, and why:

- A `github` module that only passes names on to `github_relay`. The webhook
  switch rewrites that relay, so its files stay as they are until then.
- What a tracker's program does behind the port `Trackers`: launching it, its board
  (`provider_board.rs`), its pages (`issue_slots.rs`) and the check before each of its
  answers (`provider_probe.rs`).
- Looking for a held file, behind the port `HeldFiles` (`file_access.rs`).
- Following an artifact and following issues, which last as long as a connection.

## Verification

- WORKAREA-001: `nessa-installed-apps` in `scripts/architecture/crate-layers.json`,
  checked by `node scripts/check-architecture.mjs`.
- WORKAREA-011: `nessa-github-access` in `scripts/architecture/crate-layers.json`,
  checked by `node scripts/check-architecture.mjs`.
- WORKAREA-012: `spec_workarea_012_sign_in_work_keeps_the_run_that_asked` in
  `crates/nessa-gateway-work/tests/github.rs`. In `crates/nessa-github-access/tests`:
  `spec_devrun_010_a_sign_in_is_saved_in_the_run_that_asked_for_it`,
  `unauthorized_read_refreshes_once_persists_and_retries` and
  `spec_workarea_012_a_registration_is_finished_in_the_run_that_asked`.
- WORKAREA-027 to 030 and 038 to 043: tests named `spec_workarea_<number>_…` in
  `crates/nessa-gateway-work/tests/issues/`, over the real issues service and its
  store, and in `src/issues/refusals.rs`. That the gateway's own door lets the right
  callers in: `crates/nessa-gateway/tests/conversation/owner_phone_tasks.rs`,
  `tests/product/issue_access.rs` and the guest and follow tests of its socket. What a
  tracker's program does over a real child process: `issue_slots.rs`,
  `provider_probe.rs`, `binding.rs`, `restricted.rs` and `close.rs` in
  `crates/nessa-gateway/tests/product/socket/subscriptions/`.
- WORKAREA-044: tests named `spec_workarea_044_…` in
  `crates/nessa-gateway-work/tests/held_files.rs`. Whose file the gateway reads:
  `crates/nessa-gateway/tests/attachments/gateway.rs`, and the guest and artifact tests
  of its socket.
- WORKAREA-024 to 026: tests named `spec_workarea_<number>_…` in
  `crates/nessa-gateway-work/tests/artifact_contents.rs`.
- WORKAREA-021 to 023: tests named `spec_workarea_<number>_…` in
  `crates/nessa-gateway-work/tests/library_methods.rs`, and of the port's refusals in
  `src/artifacts/service.rs`. What a page of the Library holds: `tests/artifacts/library.rs`.
- WORKAREA-020: `spec_workarea_020_…`, `spec_plugrec_003_…` and `spec_plugrec_007_…` in
  `crates/nessa-gateway-work/tests/records.rs`.
- WORKAREA-013 to 019 and 045 to 049: tests named `spec_workarea_<number>_…` in
  `crates/nessa-gateway-work/tests/github_methods.rs`. They ask through the way in,
  over the real `GithubConnections` with a scripted GitHub, vault, store, audit and
  live events. No test merges a real pull request. That a merge is sent as GitHub's
  API wants it is checked over a local HTTP server in
  `crates/nessa-github-access/tests/sign_in/read_http.rs`, what a record keeps in
  `src/github/audit.rs`, and what GitHub's words on merging mean in
  `src/github/pull.rs`. What the real relay's refusals become is checked in
  `crates/nessa-gateway-work/tests/github_relay/relay_events.rs`, and that the relay refuses
  a choice of an earlier unlock in
  `crates/nessa-gateway/tests/product/socket/vault.rs`.
- WORKAREA-002: `store_work_keeps_its_run_and_a_broken_one_is_lost` in
  `crates/nessa-gateway-work/src/installed_apps/store.rs` for the real store, and
  `crates/nessa-installed-apps/tests/store_work.rs`.
- WORKAREA-003: two compile-time assertions in
  `crates/nessa-gateway-work/src/installed_apps/packages.rs`.
- WORKAREA-031 to 034: tests named `spec_workarea_<number>_…` in
  `crates/nessa-gateway-work/tests/installed_apps.rs`, over the real store and its use
  cases. What the gateway's own gate lets in, over its socket:
  `crates/nessa-gateway/tests/product/socket/installed_apps/`.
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
