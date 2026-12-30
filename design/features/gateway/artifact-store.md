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
  refused (`nessa-data`'s epoch). Its steps on files are not.
- The rows and the bytes are in two places and no transaction covers both.
- Stores are reset in alpha, so nothing is migrated.
- Whether an agent may write is a fact of its session: the lease is live and
  the turn was accepted. The session keeps deciding that, holding its own lock
  while the store does its transaction. The order is always the session's lock,
  then the store.
- A person's own writes need no chat.
- Every gateway of one store sees one directory of files. Replicas of a shared
  deployment do not, as with their attachments: after another one leads, a
  version whose file it does not have is listed and says so when it is opened,
  until `ArtifactBytes` has a bucket adapter.
- A gateway whose artifact files or records cannot be opened does not start, as
  with its attachments: an artifact that seemed to be gone would be published
  again as another one.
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
  the person or group that owned the chat it was made in, and the app that chat
  belongs to, which stays when its owner changes. An outside app a person allowed
  in therefore reaches only artifacts made through it. It keeps the chat it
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
- **Reads see one moment.** `nessa-data` gives a read transaction one snapshot,
  so an artifact read beside a write or a deletion is whole.
- **Locks in one order.** A transaction locks the chat's row, then artifacts'
  rows in the order of their ids, and a comment then its writer's row. It then reads, decides and writes.
- **The Library's order is the audit's.** An artifact's place is the position of
  its newest version's audit row, so it is given in the transaction that records
  the version. Audit rows are therefore never removed.
- **A first line is a version's, a given name the artifact's.** The line is read
  where the bytes are, once, when a version is recorded, and kept beside it.
  Whether someone renamed the artifact is kept on the artifact. The title is
  worked out from the two on every read and stored nowhere, so no write has to
  bring it into line.
- **Deleting and unlinking are two things.** Deleting an artifact removes it
  everywhere. Taking it out of one chat only unlinks it.
- **Comments belong to the artifact.** They live in the store's database and go
  with the artifact, not with a chat. Everyone who may read the artifact sees
  them.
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
  Required scenarios: a-sweep-removes-what-a-stop-left, a-sweep-spares-a-file-being-written, a-sweep-spares-what-is-recorded-while-it-lists, a-sweep-spares-what-is-recorded-while-it-reads-the-names, a-gateway-that-lost-the-store-sweeps-nothing, a-gateway-that-opens-the-store-sweeps-it
- **ARTSTORE-003**: The same request sent again is given the first answer and adds nothing, for the newest 4,096 requests kept for its chat; for its artifact when it names no chat; or for the person who asks when it makes an artifact without a chat. The caller says what was asked, and another ask under a kept request is refused `request_reused`. A chat's and a person's kept answers outlive the artifact, so a publish sent again after a deletion does not bring it back; an artifact's own go with it.
  Model rules: gateway-artifact-store#OneVersionPerRequest
  Required scenarios: the-same-request-is-answered-once, a-retried-publish-after-deletion-makes-no-new-artifact, a-deleted-artifact-answers-a-request-that-names-it-not-found, another-ask-under-a-kept-request-is-refused
- **ARTSTORE-004**: A version is added only over the version its writer names as the newest. Bytes equal to the newest version, of the same media type, add none, whoever sends them. An artifact holds at most 200 versions; another is refused `version_limit_reached` and changes nothing.
  Model rules: gateway-artifact-store#NoneOverwritten
  Required scenarios: two-writers-on-one-version, the-same-bytes-add-no-version, version-cap-changes-nothing
- **ARTSTORE-005** [provable]: For every write and every standing of its artifact, the decision refuses a deleted chat first and then answers a kept request, refusing another ask under it, never records over a version other than the newest, never lets an agent replace a document without saying so, never records past the version or byte bound, and records only the next version.
  Proof: `proof_artstore_005`
- **ARTSTORE-006**: Several chats may link to one artifact and all read the same versions. A chat holds at most 1,024 links; another is refused `link_limit_reached`. Linking twice changes nothing. A name is one artifact's in a chat: a link whose name is taken there has none, and publishing that name goes on writing to the artifact that had it. When that artifact is not the chat owner's, publishing the name makes the chat its own artifact, which takes the name. A write from a chat to an artifact it does not link to is not found.
  Required scenarios: two-chats-on-one-artifact, links-full, linking-twice-changes-nothing, a-taken-name-stays-with-its-artifact, a-name-of-another-owners-artifact-makes-a-new-one, a-write-from-a-chat-with-no-link-is-not-found, a-chat-reads-only-the-files-of-artifacts-it-links
- **ARTSTORE-007**: Deleting a chat takes its links away and keeps its artifacts. When the person asked for its artifacts to go too, those with the chat's owner that no other chat links to are deleted. Links made at the same moment from another chat come before it or are refused. Doing it again after a stop changes nothing more and gives the first answer. Whoever listens is told of each deleted artifact and of no other.
  Model rules: gateway-artifact-links#GoneOnlyWhenAsked, gateway-artifact-links#AskedIsDone
  Required scenarios: chat-deleted-keeps-artifacts, chat-deleted-with-its-artifacts, an-artifact-in-another-chat-stays, an-artifact-of-another-owner-stays, chat-deletion-told-twice, a-link-racing-a-chat-deletion, a-deletion-is-told-and-a-kept-artifact-is-not
- **ARTSTORE-008** [provable]: For every choice and number of links, a chat's deletion deletes an artifact only when that was asked and no other chat links to it.
  Proof: `proof_artstore_008`
- **ARTSTORE-009**: Once the store is told a chat is gone, it takes no write and no link from it. A deleted artifact has no version, link or file, and no write to it is taken. A deletion whose answer was lost gives it again, and removes the files still there.
  Model rules: gateway-artifact-links#GoneChatHoldsNothing, gateway-artifact-links#NothingAfterGone, gateway-artifact-store#DeletedStaysDeleted
  Required scenarios: a-write-from-a-deleted-chat-is-refused, nothing-is-written-to-a-deleted-artifact, a-deletion-whose-answer-was-lost-is-finished-by-its-retry
- **ARTSTORE-010**: Every creation, version, link, unlink, name taken by another artifact, change of owner, deletion, and resolving or opening again of a comment thread is kept in the same transaction as the change with its artifact, what was there before and after, who did it and why (a request, or a chat's deletion). A deletion keeps an unlink for every chat it takes the artifact from. A version keeps what it replaced and the comment it answered, which must be one its artifact holds, and the replacement a writer hands over is what allows it to replace a document. An unlink asked again is given its first answer.
  Required scenarios: an-unlink-asked-again-is-given-its-first-answer, a-version-keeps-what-it-replaced-and-answered, a-version-answers-only-a-comment-its-artifact-holds, each-change-is-kept-with-its-cause, a-deletion-names-every-chat-it-unlinked, resolving-a-thread-is-kept-with-who-when-and-what-it-was
- **ARTSTORE-011**: The artifact's owner reads, writes and deletes it, with or without a chat. A person who may read a chat reads the artifacts it links to now, and loses that with the link or the share. Only the artifact's owner may link it, and only to a chat they may act in. An owner here is the person or group together with the app the artifact was made through, so another app of the same person reads none of it. Cedar decides each of these. A person who names no chat reads an artifact they own, or one that a chat they may read links to; an agent, a guest and a visitor always name theirs. A chat's owner may take any artifact out of it, also another person's. A policy that cannot answer says so, never that the artifact is missing. When the store cannot be read, a chat still opens and says that its artifacts are not known, never that it has none. The window names the chat an artifact was opened from, and asks again without it when that chat is gone.
  Required scenarios: kept-artifact-is-opened-after-chat-deleted, a-reader-of-a-linking-chat-reads-it-without-naming-that-chat, only-the-owner-links, a-chats-owner-takes-anothers-artifact-out-of-it, a-policy-that-cannot-answer-is-unavailable-and-not-missing, the-window-reads-without-a-chat-that-is-gone, kept-artifact-in-the-window, a-chat-shows-what-it-links-to-and-says-when-that-changes, an-artifact-belongs-to-the-app-it-was-made-through, only-the-owner-in-its-app-reads-and-edits-an-artifact, a-share-reads-only-through-a-live-link, a-chat-opens-when-its-artifacts-cannot-be-read
- **ARTSTORE-012**: The chat's owner decides whose the artifacts made in it are, while the chat is there. When a chat gets a new owner they follow in one transaction that can be repeated. If that did not happen, the next change made from the chat or to the artifact by its own id, the chat's deletion and a repeated transfer each do it first, so a new version never becomes a second artifact and what was to go with the chat goes. Artifacts only linked to it keep theirs. A person's change reads the chat's owner, is decided by Cedar and is recorded while no owner can move. A change that was let in is waited for until the store answered, also when whoever asked has gone. A refused write by name and a refused change by the artifact's own id move none.
  Model rules: gateway-artifact-owner#OneDocument, gateway-artifact-owner#AskedToGoGoes, gateway-artifact-owner#OwnerFollowsChat, gateway-artifact-owner#OnlyItsOwner
  Required scenarios: a-moved-chat-takes-the-artifacts-made-in-it, moving-twice-changes-nothing, a-write-finishes-a-move-that-stopped, a-write-to-one-artifact-finishes-a-move-that-stopped, a-deletion-finishes-a-move-that-stopped, a-publish-during-a-transfer-stays-one-document, a-write-whose-caller-went-away-is-waited-for, a-transfer-that-failed-halfway-is-finished-when-repeated, a-delete-after-a-half-done-transfer-deletes-the-artifact, a-comment-after-a-half-done-transfer-finishes-it, no-owner-moves-during-a-change-by-the-artifacts-id, a-refused-change-by-the-artifacts-id-moves-no-owner, a-refused-write-moves-no-owner
- **ARTSTORE-013**: Every way a chat is deleted names its choice. A person's deletion keeps artifacts unless they ticked otherwise. Erasing an app's data removes every artifact made through it, also those whose chat went earlier. Deleting its project removes the artifacts made in the chats it deletes. A deletion asked again with another choice than the recorded one is refused with `request_reused`.
  Required scenarios: a-chats-deletion-keeps-or-takes-its-artifacts-and-never-both, erasing-an-owner-spares-what-a-half-done-transfer-gave-away, erasing-an-owner-takes-artifacts-whose-chats-went-before
- **ARTSTORE-014**: A backup carries the store's rows and not its files, as it carries which files a chat holds and not the files. After a restore, a version whose file is not there is listed and says so when it is opened. The rows and the chats of one backup are of one moment, so a chat that is there again takes writes again. The backup says of every deleted chat whether its artifacts went with it. A gateway installs the restored stores before it opens any. A backup is not accepted into a gateway that has artifacts of its own, and what a restore did to the store is kept beside the store, so starting the chats again repeats none of it. The first start after a restore finishes those deletions in the order they were asked, as whether an artifact goes depends on which chats still have it, in the store, whose record of the chat may be older, and gives every artifact, with or without a chat, to the person the chats are given to, in one transaction that keeps who did it. An artifact the deleted chat only linked to is kept when the store no longer tells whose chat it was. Doing it again changes nothing. The order is that of asking: when a deletion was held up while another chat with the same artifact was deleted, the store told of them in the other order, and a restore from an earlier backup ends as the person asked. Deletions of one millisecond are taken by the chat's id.
  Model rules: gateway-artifact-restore#SameAsBefore
  Required scenarios: deletions-are-repeated-in-the-order-they-are-given, a-restored-gateway-keeps-its-issues-channels-and-artifacts, a-version-whose-file-is-missing-says-so, a-restore-finishes-deletions-and-gives-the-rest-to-its-owner, a-restored-gateway-starts-with-the-backups-artifacts, a-restore-goes-into-a-prepared-gateway-and-never-over-its-artifacts
- **ARTSTORE-015** [provable]: One artifact holds at most 512 MiB and the artifacts of one person or group at most 64 GiB together, through every app, linked or not. A write is also refused when the artifacts made in the same chat would hold more than 512 MiB, whether it comes from that chat, another one or a live document, and also after that chat is gone; artifacts a chat only links to do not count against it. A write past a bound is refused and changes nothing. The owner's total is read without a lock, so writes at one moment can pass it by their own size, and a chat's new owner takes its artifacts even past it. How much room an artifact has left is asked with the same rule, for a writer that must know before it writes.
  Required scenarios: owner-bytes-full, every-app-of-an-owner-counts, chat-bytes-full, linked-artifacts-do-not-fill-a-chat, a-chats-artifacts-count-whoever-writes-them, room-left-is-what-the-next-write-may-hold
  Proof: `proof_artstore_015`

- **ARTSTORE-016**: Comments are threads and replies in the order they were written, read a page at a time, newest replies first back to the oldest. Each new comment, reply and resolution moves its artifact's change number by one, in the same transaction, and a chat reads how many threads are open on each artifact it links to.
  Required scenarios: comments-read-back-in-order-and-move-the-change-number, pages-follow-creation-order, a-cursor-past-every-comment-ends-the-page, open-threads-are-counted-for-a-chats-artifacts
- **ARTSTORE-017**: The same comment request sent again is given its thread and adds nothing. Another ask under it is refused `request_reused`. Requests are one person's, on one artifact.
  Required scenarios: a-retried-comment-writes-nothing-more
- **ARTSTORE-018**: A comment is taken only on an artifact that is there, on a version it has, and a reply or resolution only on a thread it holds. Comments stay when a chat goes and go with their artifact, also when the two happen at one moment.
  Required scenarios: a-comment-needs-its-thread-version-and-artifact, a-deleted-artifact-takes-its-comments-with-it, a-deletion-racing-a-comment-leaves-no-comment, a-deleted-chat-keeps-the-comments
- **ARTSTORE-019**: An artifact holds at most 500 threads and a thread 50 replies. One person writes at most 20 comments a minute over all artifacts, also from several places at one moment. A plugin is counted apart from its person, and from another plugin.
  Required scenarios: an-author-is-held-to-the-rate-window, a-plugin-is-counted-apart-from-its-person, one-author-racing-across-artifacts-stays-in-the-window, threads-and-replies-stop-at-their-caps
- **ARTSTORE-020**: The Library's walk gives each artifact once with every chat that links to it, in the order the newest versions were recorded, whatever a clock said. An artifact no chat links to is in it.
  Required scenarios: the-walk-gives-each-artifact-once-newest-first, a-place-past-every-row-reads-from-the-start, an-artifact-with-no-chat-stays-in-the-library
- **ARTSTORE-021**: Recents orders a person's rows by the later of a version and that person's last opening. An opening moves a row for that person only, only forward, and only when it is at least the asked step later. Rows at one moment page without a repeat or a gap, and an artifact's openings go with it.
  Required scenarios: an-open-moves-a-row-to-the-front-of-its-persons-recents-only, a-mark-moves-only-forward-and-only-on-an-artifact-that-is-there, recents-page-through-ties-without-a-repeat-or-a-gap
- **ARTSTORE-022**: The Library's kinds are the owner, chat, media type and app of the newest versions that exist, narrowed to names that hold the text typed, letter case aside. Past the bounds the caller gives there is no answer rather than a part of one.
  Required scenarios: facets-name-each-kind-and-app-that-exists
- **ARTSTORE-023**: A group that owns an artifact is not deleted, whether or not a chat links to it. A store that cannot answer keeps the group.
  Required scenarios: a-group-that-owns-an-artifact-without-a-chat-is-kept
- **ARTSTORE-024**: Deleting an artifact takes it out of the Library and every chat, with its versions. Only its owner may, and it needs no chat. Asked again, also after the first answer was lost, it is answered as the first time.
  Model rules: gateway-artifact-owner#OnlyItsOwner
  Required scenarios: an-artifact-is-deleted-everywhere-and-only-by-its-owner, a-delete-asked-again-is-answered-as-the-first
- **ARTSTORE-025**: A request to link an artifact to a chat, or to take it out, is carried out once. Sent again it is given its first answer, also when the other was asked in between and when it changed nothing the first time, so a late retry never undoes what came after it. An artifact keeps its newest 4,096 such requests. Another ask under a kept one is refused `request_reused`. A chat's owner who asks to take out another person's artifact that is not there is told it is not found, and nothing is kept. A message that is sent again after it was taken links nothing.
  Model rules: gateway-artifact-link-requests#LatestStands, gateway-artifact-link-requests#OneAnswer
  Required scenarios: a-refused-unlink-leaves-nothing-behind, a-request-sent-again-never-links-or-unlinks-twice, a-link-lasts-until-it-is-taken-away
- **ARTSTORE-026**: A message about an artifact links it to that message's chat when the person who sends it owns the artifact, so its agent can read and change it. A message about another person's artifact links nothing. A message about an artifact is refused while the store cannot answer, and can be sent again.
  Required scenarios: asking-about-a-kept-artifact-links-it-to-that-chat, asking-about-anothers-artifact-links-nothing, a-message-waits-for-a-store-that-cannot-answer
- **ARTSTORE-027**: Whoever follows the store is told after each change of an artifact, also when its answer was lost or its caller left. Reading tells nothing. Several changes can come as one, and what changed is not said, so a follower compares change numbers.
  Required scenarios: every-change-is-told, a-lost-answer-is-told, a-change-whose-caller-left-is-told-when-it-lands
- **ARTSTORE-028**: A window follows one artifact by itself with `artifacts.follow`. It is told the artifact's newest version and its change number at once, and again after each change: a new version, a comment, another name or another place. Changes made close together may come as one. With `sessionId` it is followed through that chat.
  Model rules: gateway-follow#NothingLost, gateway-follow#NeverStuck
  Required scenarios: each-kind-of-change-is-named, an-artifact-keeps-what-every-source-promises, an-artifact-across-cuts-and-restarts, a-follower-hears-each-change, a-chats-follower-hears-a-rename-and-a-move, read-as-it-stands
- **ARTSTORE-029**: Following needs what reading needs. What the session may do is asked before and after every read, and who may read this artifact in the read itself, at each change and at least once a minute. When the artifact is deleted or the person may no longer read it, the follow ends for good with the answer a read would get, `artifact_not_found` or `not_allowed`. A paired device, a guest and another person hear nothing but that, unless they name a chat they may read that has the artifact. A store that can't answer now asks to follow again; a gateway that keeps no artifacts says so for good. An artifact counts as one of the connection's follows ([FOLLOW-023](following.md)).
  Model rules: gateway-follow-batch#NothingReadAfterRevoke
  Required scenarios: a-deleted-artifact-ends-its-follow, a-stranger-follows-nothing, a-paired-device-and-another-person-follow-nothing, a-guest-follows-nothing-without-a-chat, a-guest-follows-through-the-shared-chat, an-artifact-no-one-can-name-is-refused-at-once, a-gateway-that-keeps-no-artifacts-says-so-for-good, who-may-read-it-is-asked-again-each-minute
- **ARTSTORE-030** [provable]: For every artifact, its title is its newest version's first line, unless someone gave it a name or there is no such line; then it is its name.
  Proof: `proof_artstore_030`
- **ARTSTORE-031**: A version of a Markdown document keeps its first line that has words, as plain text, in the same transaction as the version, so a title never belongs to an older version than the one listed. Any text can be that line: a heading, a paragraph, an item of a list, a quote, code or a table's first row. A line ends where the page ends it: at a block, or at a line break. Lines of one paragraph that the page runs together are one line. A picture, a footnote, a comment, HTML and front matter have no words. Only the first 16 KiB are read, in whole lines, and a line keeps at most 255 bytes, cut at a whole character. Text that cannot be read has none, and is recorded all the same, however it is written. Front matter starts on the first line; when it does not end in what was read, there is no title in it. Characters that draw nothing are left out, except those that join letters or emoji, and a line of nothing else has no words. The name is unchanged: it stays what a chat finds the artifact by. A window that shows text no version has yet reads its first line in the same way: both are held to `crates/nessa-artifacts/tests/fixtures/first-lines.json`. What was recorded before this rule keeps the title it got then until its next version.
  Required scenarios: a-document-is-named-by-its-first-line-with-words, only-a-document-has-a-first-line, a-long-first-line-is-cut-at-a-whole-character, a-first-line-is-read-only-near-the-start-and-only-whole, a-new-version-brings-its-own-first-line, a-document-made-to-be-hard-to-read-is-recorded, the-window-reads-it-as-the-store-does
- **ARTSTORE-032**: Renaming an artifact makes the new name its title for good, also over a line written later. Giving it the name it already has counts too while its first line is shown; without one that changes nothing. A rename that is refused leaves the title as it was. Making or publishing an artifact under a name is not a rename.
  Required scenarios: a-given-name-stays-over-a-later-first-line, the-name-it-has-can-be-given-over-its-first-line, a-refused-rename-keeps-the-first-line
- **ARTSTORE-033**: The Library's kinds, narrowed to what was typed, count an artifact when its name holds it or its shown title does, letter case aside. A first line that is not shown is not searched.
  Required scenarios: a-search-finds-the-shown-title-and-the-name

## Bounds

With `v` versions of an artifact (at most 200), `l` links of a chat (at most
1,024) and `n` files in all: a write is O(l) for the chat's links and
O(a) for the `a` artifacts of its owner, and O(log n) otherwise; deleting a chat is O(l·v); a sweep is O(n) time and
memory, once per start.
The audit and the list of deleted chats only grow: one row for each change, a
few hundred bytes, as the other audits do.
A page of comments is at most 32 threads with 16 replies each, one query for a
thread. A comment is O(log n) beside the counts of its artifact's threads (at
most 500), its thread's replies (at most 50) and its writer's last minute (at
most 20). Its kept requests go with the artifact; a resolution turned on and off
adds one each time, as fast as the rate window lets it. A page of the Library is
O(log n + p + c) for a page of `p` rows by newest version whose artifacts have `c`
links together; the chats one artifact is linked to have no bound. By Recents it is
O(p + o), where `o` is the rows that person opened which would have come first.
Reading an artifact without naming a chat asks about at most every chat that links to it. Each change of any artifact makes every follower read its own once, at most four times a second. The kinds read at most the caller's bound of artifacts. A file read through a
chat is found by its digest, O(d log n) for the `d` versions that have it.

## Plan

- [x] `model` `ArtifactStore.tla`, `ArtifactSweep.tla`, `ArtifactLinks.tla`
  with the controls in `scripts/state-docs/probes/artifact-store.mjs`.
- [x] `core` `crates/nessa-artifacts-core`: the write, link and release
  decisions with Kani proofs.
- [x] `store` `crates/nessa-artifacts`: the two ports, their database, file
  and in-memory adapters, and one set of tests over all of them.
- [x] `reads` The comments and the Library's order in the store's database, so
  that the cut-over moves callers and no data rules. Until then a
  chat's artifacts, comments and listing stay where they are, and nothing about
  them is read from or written to this store. Both crates join the test lists of CI, and the store's
  Postgres tests join `store-contract.yml`.
- [x] `composed` The gateway opens the store on the leader's database and a
  private directory, sweeps it, and gives it to `ConversationService`. Cedar
  permits `artifacts.read` and `artifact.edit` on an `Artifact`, so live
  documents can record versions before the cut-over.
- [x] `cut-over` In one pull request, because a half-moved artifact has two
  owners: publishing, editing, revising and app saves; the chat view's artifacts
  and the notice that they changed; reads by chat and digest; comments and their
  change numbers; the Library and Recents; chat deletion, owner transfer and app
  erase; the rows in a backup. A write from a chat holds `OwnersSteady` from
  reading the chat's owner until the store answered, so no transfer comes
  between. A transfer moves the chat before the artifacts, and what a stop
  leaves behind follows as ARTSTORE-012 says. The
  session's artifact records, the comments database, the Library's own file and
  their models are gone. A chat fetched for reading offline no longer says which
  artifacts it shows, as that is not in its history.
- [x] `methods` The artifact methods that need no chat; `ArtifactRestore.tla`
  and a restore that finishes deletions in the order they were made, needed once
  chats can share an artifact; erasing an app's data reaches its artifacts whose
  chats were deleted before. One function admits every change to an artifact
  that names no chat.
- [ ] `folders` Making an artifact without a chat, renaming, moving, and the
  folders they are in (G6).

## Verification

- `scripts/state-docs/probes/artifact-store.mjs`
- `crates/nessa-artifacts-core/src/write_proofs.rs`
- `crates/nessa-artifacts-core/src/links_proofs.rs`
- `crates/nessa-artifacts/tests/artifacts/store.rs`
- `crates/nessa-artifacts/tests/artifacts/races.rs`
- `crates/nessa-artifacts/tests/artifacts/comments.rs`
- `crates/nessa-artifacts/tests/artifacts/comment_rules.rs`
- `crates/nessa-artifacts/tests/artifacts/library.rs`
- `crates/nessa-artifacts/tests/artifacts/titles.rs`
- `crates/nessa-artifacts-core/src/title_proofs.rs`
