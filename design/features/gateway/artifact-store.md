# Artifacts in a store of their own

## User intent

Saurav, 2026-12-22: "Artifacts are long-lived things, so by default, no. Like,
let's not even delete them. [...] by default, we shouldn't delete them. You can
ask when a chat gets deleted if you want to delete it as well". Tracking issue
`#2471`.

Before this, an artifact was a record in the history of the chat that made it,
and went with the chat. Here the gateway owns artifacts in one store, and a
chat links to them.

## Observations and assumptions

- One gateway at a time owns a store. On a shared database another can take it
  over while the first still runs; every transaction of the first is then
  refused (`nessa-sql`'s epoch). Its steps on files are not.
- The rows and the bytes are in two places and no transaction covers both.
- Stores are reset in alpha, so nothing is migrated.
- Whether an agent may write is a fact of its session: the lease is live and
  the turn was accepted. The session keeps deciding that, holding its own lock
  while the store does its transaction. The order is always the session's lock,
  then the store.
- A person's own writes need no chat.

## Decisions

- **The store is the only owner.** The session's history keeps no artifact, no
  receipt and nothing owed to one. A second copy there would have to be brought
  into line after every stop, which is what the Library's owed marks and the
  comments' owed removals were for. Those go away with it.
- **Two ports under one store.** `ArtifactRecords` is the database and
  `ArtifactBytes` the files. `ArtifactStore` holds the order of steps between
  them, so a stand-in for either port runs the same order.
- **A file belongs to one version.** Its name is random and never used again.
  Files named by their digest would be shared, and removing one for a deleted
  artifact could race a new version with the same content.
- **An artifact belongs to an owner, not a chat.** It has the organization and
  the person or group that owned the chat it was made in. It keeps the chat it
  was made in for display only.
- **A link carries the name the chat knows it by.** Publishing `plan.md` again
  in one chat finds the artifact through that name, also after someone renamed
  the artifact elsewhere.
- **A write whose outcome is unknown keeps its file.** When the database does
  not say whether a transaction was made, the file stays until the next start,
  whose sweep reads what became of it.

## Requirements

- **ARTSTORE-001**: A version's bytes are flushed under a name of their own before a transaction records the version. A stop at any step leaves every recorded version readable, and leaves at most files no version names.
  Model rules: gateway-artifact-store#VersionHasBytes, gateway-artifact-store#NoStrayBytes
  Required scenarios: stop-between-bytes-and-record, bytes-that-cannot-be-written-record-nothing, a-refused-write-leaves-no-file, an-unknown-outcome-keeps-the-file
- **ARTSTORE-002**: When a store opens it removes the files no version names, beside writes that have begun. A gateway that lost the store removes nothing.
  Model rules: gateway-artifact-sweep#VersionHasBytes, gateway-artifact-sweep#SweepRemovesLeftovers
  Required scenarios: a-sweep-removes-what-a-stop-left, a-sweep-spares-a-file-being-written, a-gateway-that-lost-the-store-sweeps-nothing
- **ARTSTORE-003**: The same request sent again is given the first answer and adds nothing, for the newest 4,096 requests kept for its chat, or for its artifact when it names no chat.
  Model rules: gateway-artifact-store#OneVersionPerRequest
  Required scenarios: the-same-request-is-answered-once, a-deleted-artifact-answers-a-request-that-names-it-not-found
- **ARTSTORE-004**: A version is added only over the version its writer names as the newest. Bytes equal to the newest version add none. An artifact holds at most 200 versions; another is refused `version_cap` and changes nothing.
  Model rules: gateway-artifact-store#NoneOverwritten
  Required scenarios: two-writers-on-one-version, the-same-bytes-add-no-version, version-cap-changes-nothing
- **ARTSTORE-005** [provable]: For every write and every standing of its artifact, the decision answers a kept request first, never records over a version other than the newest, never lets an agent replace a document without saying so, never records past the version or byte bound, and records only the next version.
  Proof: `proof_artstore_005`
- **ARTSTORE-006**: Several chats may link to one artifact and all read the same versions. A chat holds at most 1,024 links; another is refused `links_full`. Linking twice changes nothing.
  Required scenarios: two-chats-on-one-artifact, links-full, linking-twice-changes-nothing
- **ARTSTORE-007**: Deleting a chat takes its links away and keeps its artifacts. When the person asked for its artifacts to go too, those no other chat links to are deleted. Doing it again after a stop changes nothing more.
  Model rules: gateway-artifact-links#GoneOnlyWhenAsked, gateway-artifact-links#AskedIsDone
  Required scenarios: chat-deleted-keeps-artifacts, chat-deleted-with-its-artifacts, an-artifact-in-another-chat-stays, chat-deletion-told-twice
- **ARTSTORE-008** [provable]: For every choice and number of links, a chat's deletion deletes an artifact only when that was asked and no other chat links to it.
  Proof: `proof_artstore_008`
- **ARTSTORE-009**: Once the store is told a chat is gone, it takes no write and no link from it. A deleted artifact has no version, link or file, and no write to it is taken.
  Model rules: gateway-artifact-links#GoneChatHoldsNothing, gateway-artifact-links#NothingAfterGone, gateway-artifact-store#DeletedStaysDeleted
  Required scenarios: a-write-from-a-deleted-chat-is-refused, nothing-is-written-to-a-deleted-artifact
- **ARTSTORE-010**: Every creation, version, link, unlink and deletion is kept in the same transaction as the change with its artifact, what was there before and after, who did it and why (a request, or a chat's deletion).
  Required scenarios: each-change-is-kept-with-its-cause

## Bounds

With `v` versions of an artifact (at most 200), `l` links of a chat (at most
1,024) and `n` files in all: a write is O(l) for the chat's byte total and
O(log n) otherwise; deleting a chat is O(l·v); a sweep is O(n) time and
memory, once per start.

## Plan

- [ ] `model` `ArtifactStore.tla`, `ArtifactSweep.tla`, `ArtifactLinks.tla`
  with the controls in `scripts/state-docs/probes/artifact-store.mjs`.
- [ ] `core` `crates/nessa-artifacts-core`: the write, link and release
  decisions with Kani proofs.
- [ ] `store` `crates/nessa-artifacts`: the two ports, their database, file
  and in-memory adapters, and one set of tests over all of them.
- [ ] `cut-over` Chats, comments, the Library and chat deletion read and write
  the store; the session's artifact records go away.
- [ ] `methods` The artifact methods that need no chat, evaluation stories and
  the stress scenario.

## Verification

- `scripts/state-docs/probes/artifact-store.mjs`
- `crates/nessa-artifacts-core/src/write_proofs.rs`
- `crates/nessa-artifacts-core/src/links_proofs.rs`
- `crates/nessa-artifacts/tests/artifacts/store.rs`
