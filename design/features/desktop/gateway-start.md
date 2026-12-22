# What a gateway does with its namespace and its chat stores when it starts

## User intent

One gateway serves a namespace at a time. Starting a second one on the same
namespace, by hand or from a service, is refused and leaves the running one
answering where it said it would. When the gateway starts on chat stores an
older build wrote, it carries the chats forward; only stores older than every
step it has are started again. On stores a newer build wrote, it refuses and touches nothing, so the
newer build can still read them. Every chat is kept under its owner, a person
or a group, in an organization.

Sources, each quoted where a rule below rests on it:

- [Host install](../../../docs/state/services/host/remote/host-install.md):
  "every gateway takes an exclusive flock on its namespace at startup,
  refusing `namespace_in_use`"; "The gateway writes the socket path and port
  it actually bound to `<namespace>/run/listen.json` (R42) [...] no other
  process recomputes them"; "A stale socket left by a dead gateway is
  unlinked only while holding the namespace flock (R45), so a live gateway's
  socket is never removed."
- [Conversation store reset](../../../docs/state/services/storage/conversation-store-reset.md):
  "Opening it runs every step from there in one transaction, so a crash or a
  failed step leaves the version and rows it had"; "If any file is older than
  its first step and none is newer, the whole folder is renamed aside in one
  step and removed, and the gateway starts with an empty folder. Session
  records go with it"; "If any file is newer, nothing is moved: opening
  refuses with the version it found, and a newer build can still read it";
  "The reset is the first thing gateway start does with the folder, before any
  service opens a file in it".

## Observations and assumptions

- The stories make an older or newer store by changing `metadata.sqlite3`'s
  `user_version` while the gateway is stopped, with one chat row in it; the
  current version is the last `PRAGMA user_version` of
  `crates/nessa-conversation/src/infrastructure/schema.sql`.
- A refused start is read from `nessa server` run once with the world's own
  environment: its exit status and what it printed.
- The kept chats are the gateway's own: the story chats, stops the gateway,
  writes the same rows into a file made by version 24's own definition
  (`crates/nessa-conversation/tests/fixtures/metadata_v24.sql`), and starts it
  again.
- What a reset starts again is the conversations folder: every file in it
  goes, the metadata and channels stores among them. The story makes a
  channel before the reset, leaves an extra file in the folder, and then
  reads that the file and the channel are gone, that nothing is left moved
  aside as `conversations.reset`, and that a chat and a channel made after
  the reset land in the new metadata and channels files, and an issue in the
  new issues file.
- The old stress step also read the gateway's open files in `/proc`, to see
  that no service kept a file from the old folder open. That needs root once
  the gateway is non-dumpable, and the story does not do it: a service still
  writing to a removed file is seen only for the three stores above, whose
  new rows are read back. The access grants store is not read after a reset.
- The refused start needs a world with an agent although the story sends no
  turn: without one the gateway runs no conversation service and never opens
  `metadata.sqlite3`, so there would be nothing to refuse.
- That an owner is only ever a person or a group is held by the stores'
  own `CHECK (owner_kind IN ('person', 'group'))` and `NOT NULL` columns
  (`schema.sql`, `channels.sql`), so no story could see it broken. The old
  step read a whole stress run, which also had group-owned channels from
  `groupChannel`; group ownership is the teams area's (A2) to check, and
  GWSTART-003 shows only that a person's work is keyed to that person.
- The second gateway gets a port of its own; everything else (data folder,
  socket folder, owner token) is the running gateway's.
- The old `namespaceLock` step ended with a turn on the running gateway; the
  story reads groups instead and checks `/health` over TCP and the socket.
- A namespace's `listen.json` names the gateway's port, its socket under
  `NESSA_SOCKET_DIR`, and the process that answers `/health` on both; the
  stories check all three before and after the second start.

## Requirements

- **GWSTART-001**: A gateway started on a namespace another gateway holds exits `namespace_in_use` (status 29), and the running gateway keeps its `listen.json` and keeps answering on the socket it names.
  Required scenarios: second-gateway-refused, running-gateway-kept
- **GWSTART-002**: A gateway starting on chat stores from an older build that it has steps forward from keeps every chat, its history and its channel at this build's version; on stores older than every step it starts with an empty chat folder at this build's version, its session records gone, and the chats made after it are kept; on stores from a newer build it refuses to start and the file keeps its version and rows.
  Required scenarios: older-store-kept, older-store-reset, newer-store-refused
- **GWSTART-003**: Every chat and every channel a person makes is kept under their organization and owned by them as a person.
  Required scenarios: chats-keyed-by-owner

## Plan

- [x] `eval` Stories in `verification/eval/desktop/stories/` on a local world:
  `namespace-*` (GWSTART-001), `store-*` (GWSTART-002, GWSTART-003). They
  replace the stress steps `namespaceLock` and `storeReset`.

## Verification

- `verification/eval/desktop/stories/namespace-second-gateway-refused.ts`
- `verification/eval/desktop/stories/namespace-running-gateway-kept.ts`
- `verification/eval/desktop/stories/store-older-kept.ts`
- `verification/eval/desktop/stories/store-older-reset.ts`
- `verification/eval/desktop/stories/store-newer-refused.ts`
- `verification/eval/desktop/stories/store-owners-are-people.ts`
