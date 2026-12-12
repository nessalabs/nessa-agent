# Artifacts Library: the listing owner

## User intent

Saurav, tracking issue `#2181`: "we need to have an overall artifacts tab or
call it Library where all the artifacts will be shown as well we can show
Projects as folders and inside them we can show respective artifacts and also
recently published or open artifacts". The Library reads every chat's
artifacts at once, so it needs one place to read them from that does not load
every chat's session. This file holds the rules of that place, the listing
(phase 3a-i). `artifact.library` (3a-ii), opened marks (3b) and the desktop
(phase 4) add their rules here.

Sources, each quoted where a rule below rests on it:

- [Index a catalogue's artifacts for the Library](../../../docs/state/services/gateway/artifact-index.md)
  and its model `ArtifactIndex.tla`: the owed mark before the write, the drain
  that reads state, the seq that only grows.
- Plan v4.1, `/mnt/project-files/artifacts-library/plan.md`, "3a-i".
- Lead thread, 2026-12-12: the listing is its own file, not
  `metadata.sqlite3` (any metadata schema change resets every chat), and is
  not bound on a shared store, where replicas would each keep their own.

## Observations and assumptions

- The session snapshot owns every artifact; `published_files` gives each
  artifact's newest version. Only `SessionChange::Artifact` and
  `SessionChange::ArtifactRemoved` change a snapshot's artifacts; a fork or a
  new chat starts with none.
- A save that fails keeps its units pending, and the SDK sends them again
  with its next save, so the next save of any kind carries an earlier
  artifact change.
- A backup does not copy the listing file and a store reset moves the whole
  conversations folder aside, so after either the gateway finds no listing
  file.

## Requirements

- **LIBRARY-001**: The listing holds one row per artifact a chat publishes, its newest version, written only by the drain from the committed snapshot: a publish, a new version and an unpublish reach it; an unchanged head keeps its row and seq, a changed one takes the next seq, and a removed artifact's row is deleted. The drain clears a chat's owed mark only while it holds the token the drain read. A chat whose drain fails keeps its rows and stays owed; it is drained again once written, or after a wait from 30 s doubling to 10 min.
  Model rules: gateway-artifact-index#Converges, gateway-artifact-index#RemovedStaysRemoved, gateway-artifact-index#WalkMissesNone
  Required scenarios: a-drain-keeps-unchanged-heads-and-clears-only-its-own-token, a-publish-a-new-version-and-an-unpublish-reach-the-listing-through-the-drain, a-chat-whose-drain-fails-waits-unless-it-is-written-again, a-write-after-a-failed-drain-read-is-due-at-once, unpublish-removes-row
- **LIBRARY-002**: A write that can change a chat's artifacts (a save whose units hold an artifact record or removal, an erase, a discard of unreadable history, and a restored gateway's fetch of a deferred chat's history, which writes below the storage) takes the listing's lock of the chat, marks the chat owed with a fresh token, and runs to its end holding the lock, even if its caller stops waiting. A mark that cannot be written refuses the write. A chat owed when the gateway stops is drained after it starts. At every start, a chat with a deletion row that is still listed is marked owed, because a restored gateway's start removes such history below the storage.
  Model rules: gateway-artifact-index#WholeOnlyWhenNothingOwed
  Required scenarios: a-write-that-can-change-artifacts-is-marked-owed-before-it-runs, a-write-whose-owed-mark-fails-is-refused-and-never-runs, the-chat-lock-is-held-until-the-write-ends-though-its-caller-left, a-deferred-restore-marks-its-chat-owed-before-it-merges, a-deleted-chat-still-listed-is-owed-at-start, repaired-after-fault
- **LIBRARY-003**: The listing is its own file, `conversations/artifact-listing.sqlite3`. One that is absent, of another version, or unreadable is made again with a new incarnation, and the gateway marks every chat its metadata holds owed, once, in the transaction that records the file seeded, before anything reads it. On a shared store no listing is bound.
  Model rules: gateway-artifact-index#Converges
  Required scenarios: a-new-or-other-version-file-is-made-again-and-seeded-once
- **LIBRARY-004**: One table beside `media_type_for` gives every media type the Library's kind (document, page, text, word, spreadsheet, slides, pdf, image, video, audio, code, data, archive, other); "document" (Markdown) and "page" (HTML) mean what the chat's artifact chip means by them. The kind is derived, never stored. Files published before Word, Excel and PowerPoint were named keep `application/octet-stream` and list as other. `media_type_for` names Word, Excel and PowerPoint files.
  Required scenarios: every-published-media-type-has-one-kind, document-and-page-mean-what-the-chat-chip-means

## Plan

- [x] `model` `ArtifactIndex.tla` updated: the listing's own lock held to the
  write's end, a refused write when the owed mark fails (no in-memory wake,
  no start digest), erase and discard marked owed, a new file seeded; 17
  negative controls.
- [x] `unit` `crates/nessa-conversation/tests/conversation/artifact_listing.rs`
  (decorator), `artifact_listing_store.rs` (SQLite store),
  `artifact_listing_drain.rs` (retry pacing), `publish_file.rs` (drain over a
  real record store, deferred restore), `publish_file.rs` kind table test.
- [x] `eval` `verification/eval/desktop/stories/library-unpublish-removes-row.ts`.
- [x] `eval` `verification/eval/desktop/stories/library-listing-repaired-after-fault.ts`,
  with the eval flag `artifact-drain-held`.

## Verification

- `crates/nessa-conversation/tests/conversation/artifact_listing.rs`
- `crates/nessa-conversation/tests/conversation/artifact_listing_store.rs`
- `crates/nessa-conversation/tests/conversation/artifact_listing_drain.rs`
- `crates/nessa-conversation/tests/conversation/publish_file.rs`
- `crates/nessa-server/tests/backup/gateway_restore.rs` (the restore opener says when its open writes)
- `crates/nessa-conversation/src/application/publish_file.rs`
- `crates/nessa-conversation/tests/fixtures/artifact-kinds.json`, read by `publish_file.rs` and `src/desktop/workspace/model/artifact-kinds.test.ts`
- `verification/eval/desktop/stories/library-unpublish-removes-row.ts`
- `verification/eval/desktop/stories/library-listing-repaired-after-fault.ts`
