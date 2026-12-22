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
- Every gateway of one store sees one directory of files, as attachments
  already require. When attachments get their bucket adapter, `ArtifactBytes`
  gets one too.
- On Postgres two transactions run side by side and see each other's commits
  between statements, so whatever a transaction read must be locked.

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
  was made in, which says whose it becomes when that chat gets a new owner and
  which chat its bytes count for.
- **A link carries the name the chat knows it by.** Publishing `plan.md` again
  in one chat finds the artifact through that name, also after someone renamed
  the artifact elsewhere. A name leads only to an artifact of the chat's owner:
  linking a document into a team's chat shows it there and does not let that
  chat's agent write to it by its name.
- **A deletion owes its files.** The transaction that deletes an artifact keeps
  the names of its files, and they are forgotten once the files are gone. Its
  answer says whether any removed file, of this deletion or another, is still
  there. A
  deletion sent again reads its first answer from the audit, so a lost answer
  loses neither the files nor which artifacts went.
- **Reads see one moment.** `nessa-sql` gives a read transaction one snapshot,
  so an artifact read beside a write or a deletion is whole.
- **Locks in one order.** A transaction locks the chat's row, then artifacts'
  rows in the order of their ids. It then reads, decides and writes.
- **Deleting and unlinking are two things.** Deleting an artifact removes it
  everywhere. Taking it out of one chat only unlinks it.
- **Comments belong to the artifact.** They live in the store's database and go
  with the artifact, not with a chat. Everyone who may read the artifact sees
  them. ARTIFACT-011 changes with the cut-over.
- **The same bytes add no version**, whoever sends them. Before this, another
  turn publishing the same bytes added one.
- **A write whose outcome is unknown keeps its file.** When the database does
  not say whether a transaction was made, the file stays until the next start,
  whose sweep reads what became of it.

## Requirements

- **ARTSTORE-001**: A version's bytes are flushed under a name of their own before a transaction records the version. A stop at any step leaves every recorded version readable, and leaves at most files no version names.
  Model rules: gateway-artifact-store#VersionHasBytes, gateway-artifact-store#NoStrayBytes
  Required scenarios: a-file-is-recorded-only-by-the-store-that-wrote-it, stop-between-bytes-and-record, bytes-that-cannot-be-written-record-nothing, a-refused-write-leaves-no-file, an-unknown-outcome-keeps-the-file, a-records-panic-after-its-commit-keeps-the-file
- **ARTSTORE-002**: When a store opens it removes the files no version names, beside writes that have begun. A gateway that lost the store removes nothing.
  Model rules: gateway-artifact-sweep#VersionHasBytes, gateway-artifact-sweep#SweepRemovesLeftovers
  Required scenarios: a-sweep-removes-what-a-stop-left, a-sweep-spares-a-file-being-written, a-sweep-spares-what-is-recorded-while-it-lists, a-sweep-spares-what-is-recorded-while-it-reads-the-names, a-gateway-that-lost-the-store-sweeps-nothing
- **ARTSTORE-003**: The same request sent again is given the first answer and adds nothing, for the newest 4,096 requests kept for its chat; for its artifact when it names no chat; or for its owner when it makes an artifact without a chat. The caller says what was asked, and another ask under a kept request is refused `request_conflict`. A chat's and an owner's kept answers outlive the artifact, so a publish sent again after a deletion does not bring it back; an artifact's own go with it.
  Model rules: gateway-artifact-store#OneVersionPerRequest
  Required scenarios: the-same-request-is-answered-once, a-retried-publish-after-deletion-makes-no-new-artifact, a-deleted-artifact-answers-a-request-that-names-it-not-found, another-ask-under-a-kept-request-is-refused
- **ARTSTORE-004**: A version is added only over the version its writer names as the newest. Bytes equal to the newest version, of the same media type, add none, whoever sends them. An artifact holds at most 200 versions; another is refused `version_cap` and changes nothing.
  Model rules: gateway-artifact-store#NoneOverwritten
  Required scenarios: two-writers-on-one-version, the-same-bytes-add-no-version, version-cap-changes-nothing
- **ARTSTORE-005** [provable]: For every write and every standing of its artifact, the decision refuses a deleted chat first and then answers a kept request, refusing another ask under it, never records over a version other than the newest, never lets an agent replace a document without saying so, never records past the version or byte bound, and records only the next version.
  Proof: `proof_artstore_005`
- **ARTSTORE-006**: Several chats may link to one artifact and all read the same versions. A chat holds at most 1,024 links; another is refused `links_full`. Linking twice changes nothing. A name is one artifact's in a chat: a link whose name is taken there has none, and publishing that name goes on writing to the artifact that had it. When that artifact is not the chat owner's, publishing the name makes the chat its own artifact, which takes the name. A write from a chat to an artifact it does not link to is not found.
  Required scenarios: two-chats-on-one-artifact, links-full, linking-twice-changes-nothing, a-taken-name-stays-with-its-artifact, a-name-of-another-owners-artifact-makes-a-new-one, a-write-from-a-chat-with-no-link-is-not-found
- **ARTSTORE-007**: Deleting a chat takes its links away and keeps its artifacts. When the person asked for its artifacts to go too, those with the chat's owner that no other chat links to are deleted. Links made at the same moment from another chat come before it or are refused. Doing it again after a stop changes nothing more and gives the first answer.
  Model rules: gateway-artifact-links#GoneOnlyWhenAsked, gateway-artifact-links#AskedIsDone
  Required scenarios: chat-deleted-keeps-artifacts, chat-deleted-with-its-artifacts, an-artifact-in-another-chat-stays, an-artifact-of-another-owner-stays, chat-deletion-told-twice, a-link-racing-a-chat-deletion
- **ARTSTORE-008** [provable]: For every choice and number of links, a chat's deletion deletes an artifact only when that was asked and no other chat links to it.
  Proof: `proof_artstore_008`
- **ARTSTORE-009**: Once the store is told a chat is gone, it takes no write and no link from it. A deleted artifact has no version, link or file, and no write to it is taken. A deletion whose answer was lost gives it again, and removes the files still there.
  Model rules: gateway-artifact-links#GoneChatHoldsNothing, gateway-artifact-links#NothingAfterGone, gateway-artifact-store#DeletedStaysDeleted
  Required scenarios: a-write-from-a-deleted-chat-is-refused, nothing-is-written-to-a-deleted-artifact, a-deletion-whose-answer-was-lost-is-finished-by-its-retry
- **ARTSTORE-010**: Every creation, version, link, unlink, name taken by another artifact, change of owner and deletion is kept in the same transaction as the change with its artifact, what was there before and after, who did it and why (a request, or a chat's deletion). A deletion keeps an unlink for every chat it takes the artifact from. A version keeps what it replaced and the comment it answered, and the replacement a writer hands over is what allows it to replace a document.
  Required scenarios: a-version-keeps-what-it-replaced-and-answered, each-change-is-kept-with-its-cause, a-deletion-names-every-chat-it-unlinked
- **ARTSTORE-011**: The artifact's owner reads, writes and deletes it, with or without a chat. A person who may read a chat reads the artifacts it links to now, and loses that with the link or the share. Only the artifact's owner may link it, and only to a chat they may act in. Cedar decides each of these.
  Required scenarios: kept-artifact-is-listed-and-opened-after-chat-deleted, a-share-reads-only-through-a-live-link, only-the-owner-links
- **ARTSTORE-012**: When a chat gets a new owner, the artifacts made in it that had its old owner get the new one, in one transaction that can be repeated. Artifacts only linked to it keep theirs.
  Required scenarios: a-moved-chat-takes-the-artifacts-made-in-it, moving-twice-changes-nothing
- **ARTSTORE-013**: Every way a chat is deleted names its choice. A person's deletion keeps artifacts unless they ticked otherwise. Erasing an app's data and deleting its project remove the artifacts of the owner erased, with or without a chat. A deletion asked again with another choice than the recorded one is refused with `request_conflict`.
  Required scenarios: erasing-an-app-removes-its-artifacts, another-choice-is-refused
- **ARTSTORE-014**: A backup carries the store's rows and files. After a restore, a version whose bytes are missing is listed and says so when it is opened, and a chat that is there again takes writes again.
  Required scenarios: a-restored-artifact-opens, a-restored-chat-takes-writes
- **ARTSTORE-015**: One artifact holds at most 512 MiB and one owner's artifacts at most 64 GiB together, linked or not. A write from a chat is also refused when the artifacts made in that chat would hold more than 512 MiB; artifacts it only links to do not count. A write past a bound is refused and changes nothing. The owner's total is read without a lock, so writes at one moment can pass it by their own size, and a chat's new owner takes its artifacts even past it.
  Required scenarios: owner-bytes-full, chat-bytes-full, linked-artifacts-do-not-fill-a-chat

## Bounds

With `v` versions of an artifact (at most 200), `l` links of a chat (at most
1,024) and `n` files in all: a write is O(l) for the chat's links and
O(a) for the `a` artifacts of its owner, and O(log n) otherwise; deleting a chat is O(l·v); a sweep is O(n) time and
memory, once per start.
The audit and the list of deleted chats only grow: one row for each change, a
few hundred bytes, as the other audits do.

## Plan

- [x] `model` `ArtifactStore.tla`, `ArtifactSweep.tla`, `ArtifactLinks.tla`
  with the controls in `scripts/state-docs/probes/artifact-store.mjs`.
- [x] `core` `crates/nessa-artifacts-core`: the write, link and release
  decisions with Kani proofs.
- [x] `store` `crates/nessa-artifacts`: the two ports, their database, file
  and in-memory adapters, and one set of tests over all of them.
- [ ] `cut-over` In one pull request, because a half-moved artifact has two
  owners: the agent's publish and edit, the person's revise and app saves;
  the chat view's artifact rows and the notice that they changed; the nudge
  about unpublished files; the holds a publish takes in `nessa-attachments`
  (`ArtifactHolds`), whose bytes move to this store; the limits catalogue in
  `crates/nessa-gateway/src/limits.rs`; reads by chat and digest (phone, shared chats,
  visitors), which find a published file through the chat's link; comments and
  their change numbers; the Library and Recents; chat deletion, owner transfer
  and app erase; backup and restore. A write from a chat holds `OwnersSteady`
  from reading the chat's owner until the store answered, so no transfer comes
  between. Both crates join the test lists of CI, and the store's Postgres
  tests join `store-contract.yml`. A restored chat counts its deletions, so
  that a second one is not answered with the first. A transfer sends its
  notices from the chat's artifacts, because its own answer is empty the second
  time. The session's artifact records, the
  comments database, the Library's own file and their state pages go away, and
  LIBRARY-001, -002, -003, -005, -006, -008, -011 and ARTIFACT-001, -008,
  -009, -010, -011, -018 are written again. ARTSTORE-011 to -014 hold from
  here.
- [ ] `methods` The artifact methods that need no chat, evaluation stories and
  the stress scenario.

## Verification

- `scripts/state-docs/probes/artifact-store.mjs`
- `crates/nessa-artifacts-core/src/write_proofs.rs`
- `crates/nessa-artifacts-core/src/links_proofs.rs`
- `crates/nessa-artifacts/tests/artifacts/store.rs`
- `crates/nessa-artifacts/tests/artifacts/races.rs`
