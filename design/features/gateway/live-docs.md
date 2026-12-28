# Live documents

## User intent

People and agents edit one Markdown document at the same time. Nobody's typing
is lost, everyone ends with the same text, and an agent's change lands in the
document as it is now, not as it was when the agent read it. Versions stay what
they are today: saved copies a person can go back to.

Sources:

- Saurav, 2026-12-12 21:02Z: documents use a CRDT, because agents are
  first-class users of documents and agents and people edit at once. The
  design is in
  [the plan](https://claude.ai/artifact/H6ju9RK5aBNpp3TDsjgxhR), tab "Cloud
  Library and docs", "Live co-editing with CRDTs".
- Saurav, 2026-12-22 07:49Z: adapters that can be mocked, domain-driven
  design, separate cores. He approved starting the build at 08:04Z.
- [Edit a document together](../../../docs/state/services/gateway/live-doc.md)
  and
  [Versions and agent edits of a live document](../../../docs/state/services/gateway/live-doc-versions.md)
  own the charts and the models, with
  [Save a whole document into a live one](../../../docs/state/services/gateway/live-doc-whole.md).

## Observations and assumptions

- **The shared content is one text holding the Markdown itself**, not editor
  nodes. The document editor is Plate, and agent edits, comments and versions
  all work on Markdown. An editor-node format would need a second Markdown
  converter in Rust that agrees with the window's byte for byte.
- **Two people changing the same mark** (one bolds a word while the other
  links it) can end with broken Markdown. No letters anyone typed are lost.
- **Positions** in the shared text are counted in UTF-16 units, as Yjs counts
  them. Edits are found in UTF-8 and converted by the adapter.
- **The gateway hands out writer numbers.** A Yjs change names the writer who
  made it, and two writers with one number would make copies differ for good.
  Each join gets a number drawn at random below 2^31 that the document's log
  has not given out. A counter would start over from the log's last save after
  a power cut or a restored backup, and hand out numbers that other copies
  already hold text under. A change may only add under numbers that were given to the same person. People
  outside pick theirs from 2^31 up ([Shared documents](shared-docs.md)).
- **The document's bytes are at most 8 MiB** (`artifact.document_bytes`), as
  today.
- HTML pages are not live documents.

- **Every port answers or fails within a deadline of its own.** One stuck
  document holds up no other, but its own session waits for its ports.

## Requirements

- **LIVEDOC-001** [model]: Whatever is lost, repeated or late, a change a person was told is saved stays saved, nobody is shown a change that can still be lost, and every connected window with nothing left to send holds the saved text. No change is taken from a person after their access ended, and a deleted document stays deleted.
  Model rules: gateway-live-doc#SavedIsKept, gateway-live-doc#ShownIsKept, gateway-live-doc#EndsTheSame, gateway-live-doc#SavedOnce, gateway-live-doc#NothingAfterAccessEnds, gateway-live-doc#GoneStaysGone
- **LIVEDOC-002** [model]: An agent's edit is saved at most once, only while the text it names is there, in a version of its own; every version is the text at one place in the log, and one still owed can always be made.
  Model rules: gateway-live-doc-versions#EditSavedOnce, gateway-live-doc-versions#EditFindsItsText, gateway-live-doc-versions#VersionsAreSavedCopies, gateway-live-doc-versions#AgentVersionIsItsEdit, gateway-live-doc-versions#AnsweredHasVersion, gateway-live-doc-versions#OwedCanBeMade
- **LIVEDOC-013** [model]: Every letter typed is in the live text or in a version, also when someone else takes the last version while one is owed. Only typing that is in a version counts as versioned.
  Model rules: gateway-live-doc-cap#TypingIsKept, gateway-live-doc-cap#DoneIsAVersion
- **LIVEDOC-003** [provable]: From every valid state, each step of the versions a document owes keeps them valid: they are owed in the order of the log, never past its end, and made oldest first. That a session writes one thing at a time and decides nothing after it ended is the sync engine's rule ([Share one log between many writers](https://github.com/nessalabs/sync-engine/blob/main/docs/state/shared-log.md)).
- **LIVEDOC-004**: Two people and an agent editing one document at once end with the same text in every window, in the session and in a session opened from the log afterwards, whatever order their changes arrive in and however often one is repeated.
  Required scenarios: two-people-and-an-agent, typed-while-away, random-edits
- **LIVEDOC-005**: The agent's edits are found in the live text, in order, each exactly once as the text stands after the ones before it. A missing or repeated text refuses the whole call and leaves the text as it was.
  Required scenarios: a-refused-edit-can-be-read-again, beside-a-person, missing-changes-nothing, repeated-changes-nothing, emoji-and-other-scripts
- **LIVEDOC-006**: When people change the same marks at once, every letter they typed is still in the text.
  Required scenarios: same-word-bold-and-link
- **LIVEDOC-007**: Access is asked for every join and every change. When a person's access ends their connection ends at once and shows nothing more, and a change adding under another person's writer number is refused.
  Required scenarios: read-only-cannot-change, access-ends-at-once, another-writers-number, unknown-access-changes-nothing, a-stranger-opens-nothing, a-stuck-document-holds-up-no-other
- **LIVEDOC-008**: A version is made on Done, when the last person who can write leaves (a connection that carries edits for people outside is not a person here, and what it brings after that waits the five minutes), five minutes after the first change not yet in a version, and for each agent edit, whose version comes after one for what people typed before it. Text equal to the newest version makes none. At the version cap, or when the store has no room for the versions an agent's edit needs, the edit is refused before it changes anything, and people's typing goes on; the store is asked again every five minutes while someone can write, and once more when the last writer leaves. A version names everyone who wrote what is new in it, whoever wrote last coming last; one made for people's typing has a person as its author. When someone else takes the last version or the last of the room after the edit was saved, the edit stays in the live text and its answer says it has no version. A version someone else published is kept: a session with nothing unversioned takes its text before the next change, and otherwise the live text becomes the version after it.
  Required scenarios: done, last-writer-leaves, five-minutes, people-first-then-agent, unchanged-makes-none, version-cap, another-writers-version-is-kept, contributors-after-a-restart, the-cap-reached-by-someone-else, an-edit-saved-without-a-version, an-unchanged-text-at-the-cap, an-emptied-document-at-the-cap, who-typed-last-is-last, no-storage-left-is-asked-once, an-edit-without-storage-changes-nothing, a-repeated-edit-whose-version-no-longer-fits, an-edit-whose-session-is-lost-before-its-version, an-edit-that-changes-nothing-and-the-last-version, the-cap-and-a-restart, the-last-person-here-leaves-a-shared-document, the-carrier-leaves-once-there-is-room-again
- **LIVEDOC-009**: When a save fails, its answer is lost, or the gateway restarts, everyone is told to join again, and what they typed is saved once after they do. A version owed before is made when the gateway starts again.
  Required scenarios: save-fails, answer-lost, caller-gone, owed-after-restart, a-copy-keeps-the-text, a-copy-keeps-who-typed, an-old-live-id-names-nobody, any-lost-answer-from-the-artifact-store
- **LIVEDOC-010**: A change that is malformed, too large, touches anything but the shared text, or is missing changes before it is refused with its own reason, and neither the text nor anyone else is affected. A window that falls too far behind is told to join again. A document takes at most 64 connections. With its editing history it weighs at most twice the largest document, which is what a window can read when it joins; a change that would pass that is refused.
  Required scenarios: malformed, too-large, a-replacement-fits, who-is-here, a-resend-is-not-counted-twice, other-content, missing-changes, in-pieces, behind, someone-behind-is-not-here, a-long-history, a-published-version-as-large-as-the-document, many-cuts-in-one-change, full
- **LIVEDOC-011**: Deleting the artifact ends the session for everyone, and neither a late write nor a restart brings its text back. The artifact store tells of each deletion as it happens. A session nobody told of the deletion finds it within a minute: while the document is open, and once more after everyone has left.
  Required scenarios: deleted-while-open, deleted-while-closed, a-deleted-document-is-noticed, a-deletion-met-by-someone-joining, a-closed-document-found-gone-leaves-the-log, a-deletion-the-store-could-not-confirm, a-deletion-as-everyone-leaves, a-deletion-in-the-store-ends-the-document-at-once, a-published-file-opens-live-until-it-is-deleted
- **LIVEDOC-012**: The in-memory log and the SQL log give the same answers to the same calls, as do the in-memory versions and the artifact store. Both logs do all that the sync engine asks of one (`check_store`). Only Markdown opens. A document with no text is kept as one line break, because the artifact store keeps no empty file. The engine's Yrs merge ends with the text that real Yjs windows end with.
  Required scenarios: log-contract, versions-contract, only-markdown-opens, an-emptied-document, a-persons-version-is-theirs, merge-contract, edits-from-real-yjs, deleted-words-are-not-in-a-saved-copy
- **LIVEDOC-014**: A connection reads a document's state in parts, once each, and is told of changes only after it has begun to. A long change goes out in pieces of at most 32 KiB, in order. A live id names a document on its own connection only. Everyone is told who is there, who comes and who leaves, and a closed connection leaves every document it had open. A person's name is read once for each join; one that could not be read is asked for again. A connection opens at most 32 documents, with at most 32 MiB of them unread. A long change never takes the room of the connection's other requests.
  Required scenarios: two-windows-and-an-agent, a-part-is-read-once, another-connections-live-id, told-why-it-ended, a-closed-connection-leaves, documents-on-one-connection, a-name-that-could-not-be-read, a-new-name-on-the-next-join, told-only-after-reading, nothing-more-once-access-ends, unread-documents-on-one-connection, a-long-change-leaves-room-for-requests, over-the-socket
- **LIVEDOC-015**: Who may open or change a document is the access policy's answer about the artifact's owner and the app it was made through, asked with the caller's own organization and app. A save from a chat was let in by the chat: its agent holds the turn's lease, or its owner may revise it, and that holds until it is saved. When the store or the policy cannot answer, nobody opens or changes it. A plugin's page opens no document (`an_app_opens_no_live_document`). A change to a team's members asks again for every open document at once, and every open document is asked again each minute.
  Required scenarios: only-the-owner-in-its-app, a-teams-document, an-unreadable-store-is-no-answer, a-group-change-asks-again, open-documents-are-asked-again, a-stuck-version-does-not-stop-access-checks
- **LIVEDOC-016**: A gateway that opens the artifact store opens live documents on it. When it starts it makes the versions the last run still owed. A document whose session was lost is opened again within a minute, and each minute until what it owes has a version or there turns out to be no room for one, whether or not anyone comes back to it. Open documents are tended every five seconds, each on its own, so one that is stuck holds up no other. A gateway without the store answers `not_supported`.
  Required scenarios: a-restarted-gateway-makes-the-version-owed, recovery-is-tried-again, typing-nobody-comes-back-to, a-stuck-document-holds-up-no-other, a-document-that-cannot-be-opened-is-left-alone
- **LIVEDOC-017** [model]: Everything saved into a Markdown document from a chat goes through its live text: an agent's `edit_artifact` and `publish_file`, and a window's `artifacts.addVersion`. A whole document is taken only when the live text is still the version it was made from, else it is `revision_moved`. Typing in the way of a refused save is made a version before the answer, so reading the newest version shows it. Asked again with the same request, a save gets its first answer; another ask under that request is refused. A save that changes nothing makes no version of its own and keeps its answer like any other. Asked again before its version was made, it waits for that version. A Markdown document stays Markdown: a file of another type over it, or one that is not UTF-8, is refused `not_a_document`. An agent's whole document says it replaces the text, else it is `replace_required`. Full storage is `quota` and too many versions is `version_limit_reached`; when the room goes after the text was saved, the save is `busy` and asking again answers once there is room. Every new version is told to the chats that show the document, whoever made it.
  Model rules: gateway-live-doc-whole#WholeSavedOnce, gateway-live-doc-whole#WholeReplacesWhatWasRead, gateway-live-doc-whole#RefusedCanReadAgain, gateway-live-doc-whole#SavedIsNotRefused, gateway-live-doc-whole#AnsweredHasItsVersion
  Required scenarios: seen-while-someone-has-it-open, typing-since-the-version-read, an-older-or-unknown-version, an-unchanged-document, an-unchanged-document-after-typing, asked-again-after-any-lost-answer, another-ask-under-the-same-request, too-large-or-no-version-left, the-three-saves-reach-an-open-window, a-document-keeps-its-type, an-agents-whole-document-is-a-replacement, an-answer-waits-for-its-version, an-agents-answer-after-its-lease
- **LIVEDOC-018**: A version made for a comment thread names that thread, also when the gateway restarts before the version is made. A save naming a thread the document does not hold is refused and changes nothing. A replacement keeps the list of the blocks it overrode. When the last room goes after a save, its text joins the next version there is room for, made with whatever was typed since: that one names its writers, but no thread and no list.
  Required scenarios: the-thread-it-was-made-for, the-artifact-store-says-what-a-version-was-made-for
- **LIVEDOC-020** [provable]: A writer number is given out once, also when the change log goes back to an earlier moment, as after a power cut or a restored backup. The gateway's own number is below every person's, so an agent's text comes before what someone typed at the same spot at the same time.
  Required scenarios: the-log-went-back, the-draw-was-given-out
- **LIVEDOC-021**: `docs.getPersonKey` gives a person the same key each time, also after the gateway restarts, and gives nobody else that key. A person has another key in another organization.
  Required scenarios: one-key-for-one-person, over-the-socket
- **LIVEDOC-022**: `docs.keep` answers whether a person may still have a document and may write in it. To a person who may write it also gives writer numbers that were never given out, at most eight at once, without showing them as somebody who is there. Changes under these numbers are taken from that person on any later connection, and from nobody else.
  Required scenarios: spare-numbers, spare-numbers-read-only, spare-numbers-somebody-else, over-the-socket

## Cost

n is the document's size, c the size of one change, m the connections, k the
changes since the last saved copy.

- A change: O(c) to check and save, O(m) to send, and Yrs's merge, which finds
  its place from the change's neighbours.
- An agent's edit: O(n) for each of at most 64 edits.
- Opening: O(n + k). A saved copy replaces the log once it passes 512
  changes or 1 MiB and no version is owed. It keeps one line for each person
  who typed since the last version.
- Memory: O(n) for one session, and at most 256 changes waiting for each
  connection.

## Plan

- [x] `model` LiveDoc and LiveDocVersions with twelve controls, and LiveDocCap with three, in
  `scripts/state-docs/probes/live-doc.mjs`.
- [x] `core` `nessa-docs-core`: versions owed with Kani proofs, finding an agent's
  edits, when a version is due, limits.
- [x] `shell` `nessa-docs`: the ports `DocLog`, `DocVersions`,
  `DocAccess` and `DocClock`, a stand-in for each, `DocMerge`, the session and its
  service.
- [x] `engine` The log, its one writer, the connections and the Yrs merge are
  `nessa_sync::shared_log` of
  [the sync engine](https://github.com/nessalabs/sync-engine/blob/main/docs/design/publishing-and-shared-logs.md).
  `application/host.rs` puts `DocLog`, `DocAccess` and `DocMerge` under it, and the session
  here keeps only what the engine doesn't know: versions and agent edits.
- [x] `adapters` The SQL log on `nessa-data`, and `DocMerge` on the engine's Yrs merge.
- [x] `methods` The `docs.*` handlers, one desk for each connection.
- [x] `composed` Versions in the real artifact store, access from its owner by
  the access policy, and the gateway opens it all beside the store.
- [x] `artifacts` `edit_artifact`, `publish_file` and `artifacts.addVersion` over a
  Markdown document go through the live document. HTML pages are not live and
  are written to the artifact store. `nessa_docs_core::edits` finds the words
  of an edit for both.
- [x] `stories` Under `verification/eval/desktop/stories/`:
  `live-doc-of-a-published-file` and `live-doc-three-saves`, which ends with
  someone typing while an agent makes six edits.

## Adversarial review

- The first model let a write from a dead session land under the next one,
  which then went stale without knowing. Opening now claims the log, and the
  log refuses every earlier session's writes.
- The first version model had no typing that both showed in the text and left
  the agent's words alone, so it could not see people's words land in the
  agent's version. A negative control that failed to bite showed it.
- The authority review of the code found the session answering facts the log
  already owned: who typed since the last version, and which connection an id
  names. Both now come from the log. It also found the document opened before
  access was asked, and a log that could not shrink at the version cap.
- A fresh review found that "owed" and "in a version" were one number. When
  someone else took the last version, typing in no version looked safe, and
  the other text replaced it. They are two numbers now, with a model of it.
