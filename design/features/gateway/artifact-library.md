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
- Plan v4.1, "3a-ii": "walk rows by seq desc, admitting each new
  conversation lazily: Cedar ArtifactRead plus gateway read admission,
  memoised per request", "nothing about a chat that is not admitted is
  counted or paged", "whole:false while any admitted chat is owed", "cursor =
  (incarnation, seq); a cursor from another incarnation is refused".
- Plan v4.1, "3b": "`artifact.opened`: Cedar `ArtifactRead`", "marks in the
  metadata DB keyed by person, gateway clock, written when moving forward
  >= 60 s", "a mark is shown only through the listing join and admission, and
  is deleted when its listing row is deleted", "sort recent = max(mark,
  recorded_at) desc".
- [Order the Library by when each artifact was last opened or published](../../../docs/state/services/gateway/artifact-recents.md)
  and its model `ArtifactRecents.tla`: the Recents order and cursor.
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
- Cedar `ArtifactRead` decides who reads a chat, owner and share rows alike,
  and names the policies that allowed it; `owner.artifact_read` is the owner
  rule. A conversation share is not in the chat list feed, so the chat list
  cannot be the source of candidate chats.
- Rows of chats the caller cannot read can outnumber the rest by far (a
  teammate's gateway with thousands of chats), so a page's work is bounded by
  rows read, not rows given.

## Decisions

- Admission is Cedar alone, per chat met in the walk, not a candidate list
  gathered from the chat-list catalogues and `share.chats` first: a second
  list of who reads what would be a second authority, and shares are not in
  the chat list feed. Reach is read from the allowing policy.
- `read_access`: a person's own window reads the Library, and a plugin reads the
  part its right to artifacts reaches
  ([APPRIGHT-008](plugin-rights.md)). Agents and guests are refused, because the
  read spans every chat the caller can open and neither is given that.
- Opened marks live in the listing file beside their rows, not in
  `metadata.sqlite3` as plan 3b said: the join that orders Recents and the
  delete that takes a mark with its row then sit in one file and one
  transaction. A new listing file drops them; they are a hint for the order,
  not a record, so there is nothing to export.
- `artifact.opened` admits the same readers as `artifact.library` (a
  person's own window, one check `library_reader` in `read_access.rs` for
  both) and the chat by Cedar `ArtifactRead`. Plan 3b asked for a Cedar
  forbid for guests; Cedar already refuses them: `guest_call.methods`
  permits only methods the manifest marks `guest`, and `artifact.opened` is
  not one.
- The mark write checks in its listing transaction that the row is listed.
  The share is in another store, so a revoke can land between the admission
  and the write; that mark is written but never shown, since every mark is
  shown only through the reader's admission. `ArtifactIndex.tla` now says so
  (`MarkWrittenOnlyWhileListed`, was `MarkWrittenOnlyWhenReadable`).
- A row's place apart from marks is `recent_ms`, which only moves forward,
  rather than its head's `recorded_at`: a new head recorded on a clock that
  stepped back would move the row behind a reader's cursor and give it twice
  (`ArtifactRecents.tla`, control "a new head placed by its own
  recorded_at").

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
- **LIBRARY-004**: One table beside `media_type_for` gives every media type the Library's kind (document, page, dashboard, text, word, spreadsheet, slides, pdf, image, video, audio, code, data, archive, other); "document" (Markdown), "page" (HTML) and "dashboard" (`application/vnd.nessa.dashboard+json`, a `.dashboard.json` file) mean what the chat's artifact chip means by them. The kind is derived, never stored. Files published before Word, Excel and PowerPoint were named keep `application/octet-stream` and list as other. `media_type_for` names Word, Excel and PowerPoint files.
  Required scenarios: every-published-media-type-has-one-kind, chat-kinds-mean-what-the-chat-chip-means, every-wire-kind-is-one-library-kind
- **LIBRARY-005**: `artifact.library` gives listed rows newest first by `seq`, paged by a cursor of the listing file's incarnation and the last row's `seq`. Each chat met in the walk is admitted once per request by Cedar `ArtifactRead` for the person and the gateway's read admission; a chat not admitted gives no row and is not counted, a share past its `endsAtMs` admits nothing, and a share revoked between pages stops the next page. A row's reach is `own` or `group` when the owner rule allowed it (by the owner's kind) and `share` when the share rule did; every person permit of `artifact.read` names its reach, and a row stored with a publisher kind the listing does not know fails the read. `channelId` (`default` holds every chat placed in no other channel), `reach`, `kind` and `app` (PLUGIN-010) narrow the admitted rows; `query` (1 to 128 characters) is folded by the one name fold the listing stores (lower case, final sigma as sigma) and matched as plain text inside the folded name, among the rows the page reads. A row written again during a walk lands above the cursor; no row is given twice. The cursor's `seq` counts every listed row of the gateway, so it says how many rows were listed between two positions, never whose or which chat's.
  Model rules: gateway-artifact-index#WalkNoRepeat, gateway-artifact-index#WalkMissesNone, gateway-artifact-index#PagesOnlyWhileShared
  Required scenarios: a-page-lists-own-and-shared-artifacts-and-nothing-else, an-expired-share-admits-nothing, pages-follow-the-cursor-and-filters-narrow-them, the-walk-gives-rows-below-the-cursor-newest-first, a-name-query-matches-the-folded-name-whatever-its-characters, every-policy-that-permits-artifact-read-names-its-reach, a-row-whose-publisher-is-no-known-kind-fails-the-walk, lists-own-and-shared, drops-expired-share, pages-while-writes-land
- **LIBRARY-006**: The answer says `whole: false` while any chat the caller is admitted to is owed, and also when more owed chats than the scan budget would have to be admitted to tell, or when the policy could not decide a chat the page met; `true` otherwise. The last page names no `next`. A cursor from another incarnation is refused with `invalid_request`. Only a person's own window, or a plugin with a right to artifacts, may call it; any other reader is refused with `forbidden`. A gateway with no listing bound answers `method_unavailable`.
  Model rules: gateway-artifact-index#WholeOnlyWhenNothingOwed, gateway-artifact-index#WalkNoRepeat
  Required scenarios: a-cursor-from-another-listing-file-is-refused, whole-is-false-only-while-a-chat-the-caller-reads-is-owed, owed-chats-the-caller-may-not-read-say-nothing-until-too-many-to-admit, a-gateway-with-no-listing-answers-the-method-unavailable
- **LIBRARY-007**: A page does bounded work: at most `limit` rows (1 to 200, 50 by default), at most 48 KiB of rows (the gateway cuts the page and names the last row kept as `next`), and at most 4,096 listing rows read and 4,096 owed chats admitted; a first page also reads at most 65,536 listed artifacts and admits at most 4,096 chats to name `kinds` (LIBRARY-011). The bounds are published by the schema (`limit`, `query`, `x-pageBytes`) and catalogued in `docs/limits.md`. A page that reaches the read bound may be short or empty with `next` set. Over 5,000 chats the caller cannot read, each page answers within its time budget.
  In both orders (`newest` and `recent`).
  Required scenarios: a-page-does-bounded-work-over-five-thousand-chats-it-may-not-read, a-page-stops-before-its-rows-pass-the-byte-budget-and-names-the-last-row, a-page-that-fits-keeps-the-walks-next, a-limit-or-query-past-the-schema-bound-is-refused, a-query-that-matches-nothing-still-reads-a-bounded-page, bounded-over-many-chats
- **LIBRARY-008**: `artifact.opened {conversationId, artifactId}` writes the caller's opened mark of a listed artifact, keyed by the person, at the gateway's clock, only when the person has no mark of it yet or the mark moves forward by at least the limit `artifact.opened_mark_forward`, and only while the row is listed, checked in the mark's transaction; it answers whether it wrote one. Only a person's own window may call it, and only for a chat Cedar `ArtifactRead` admits them to. A person's mark orders only their own Library and is shown as the row's `openedAt` only through the row and the person's admission, so after a revoke neither the row nor the mark is shown. When the drain deletes a row it deletes the row's marks in the same transaction; a new head keeps them.
  Model rules: gateway-artifact-index#MarkShownOnlyWhileReadable, gateway-artifact-index#MarkGoesWithItsRow, gateway-artifact-index#MarkWrittenOnlyWhileListed
  Required scenarios: an-open-moves-a-row-to-the-front-of-its-persons-recents-only, a-mark-moves-only-forward-by-the-threshold-and-only-on-a-listed-row, a-rows-marks-go-with-it-when-the-drain-deletes-it, an-open-puts-the-artifact-first-in-the-openers-recents, only-a-reader-of-the-chat-marks-it-and-a-revoked-share-shows-nothing, recents-after-open
- **LIBRARY-009**: `artifact.library {sort: recent}` gives admitted rows by key `max(recent_ms, the caller's mark)`, newest first, `seq` breaking ties. A row's `recent_ms` is its first head's `recorded_at`, then the latest of it and each new head's, so a row only moves toward the front: a walk never gives a row twice, and gives every row that did not move during it.
  Model rules: gateway-artifact-recents#WalkNoRepeat, gateway-artifact-recents#WalkMissesNone
  Required scenarios: a-new-head-never-moves-its-row-back-in-recents, rows-tied-on-their-place-page-by-seq
- **LIBRARY-010**: A `recent` page's cursor is the listing file's incarnation, the last row's key (`at`) and its `seq`, and each of its rows carries its key as `recentAt` (a `newest` row carries none), so a client that merges pages from several gateways merges by the gateway's own key; a cursor without `at` for `recent`, or with it for `newest`, is refused with `invalid_request`, and the byte-cut page names the last row kept by its place. Admission, filters, `whole` and the page bounds are those of `newest`. A gateway with no listing bound answers `artifact.opened` with `method_unavailable`.
  Model rules: gateway-artifact-recents#WalkNoRepeat
  Required scenarios: a-recent-cursor-carries-its-place-and-a-mismatched-one-is-refused, a-recent-page-names-its-next-by-place-and-says-the-open, a-gateway-with-no-listing-marks-nothing
- **LIBRARY-011**: A first `artifact.library` page (no `cursor`) names `kinds`: the kinds of every listed artifact that passes every filter of the ask but `kind`, each once, in the catalog's order. They are counted per chat, apart from the page's walk: the listing gives each chat's distinct media types (with `query` matched as for rows), each chat is admitted as the walk admits it, and `reach` and `channelId` apply per chat; the page's rows and `next` do not change. A gateway listing more than 65,536 artifacts in all, whatever the query matches (`artifact.library_kinds_artifacts`), or with more than 4,096 chats holding a listed artifact that matches the query, readable or not (`artifact.library_kinds_chats`), or with a chat among them the policy could not decide, names no `kinds`; neither does a later page. Counting kinds changes neither `whole` nor the page's rows.
  Required scenarios: a-first-page-names-the-kinds-every-filter-but-kind-keeps, kinds-stay-whole-past-the-read-bound-of-rows, kinds-past-the-artifact-limit-are-absent-even-when-nothing-matches, kinds-at-the-chat-limit-answer-within-the-page-budget, a-first-pages-kinds-reach-the-wire-and-a-byte-cut-keeps-them, a-page-does-bounded-work-over-five-thousand-chats-it-may-not-read

- **LIBRARY-020**: The desktop Library page asks `artifact.library` of every computer the window is connected to and shows one list in the order the question's sort names, merged by the key each computer paged by: `recentAt` for `recent`, `recordedAt` for `newest`. A row is drawn only once every computer that may still have one above it has answered, each row once. Type, App (PLUGIN-010), From (Anyone, Made for me, Shared with me; never an agent) and the search box are asked of the gateway as `kind`, `app`, `reach` and `query`; each computer's request is fixed when the question is asked, and pages differ only by cursor. Page size (60) stays within the gateway's `limit` cap (1 to 200), and the query length is read from the schema's `query` bound (128 characters); the gateway owns both. Opening a row leaves the Library for the chat's focus view.
  Model rules: desktop-workspace-library-feed#Prefix, desktop-workspace-library-feed#NoTwice, desktop-workspace-library-feed#WholeWhenDone
  Required scenarios: library-lists-and-filters, every-ordering-shows-the-start-of-the-merge, every-row-once-when-done, filters-ask-the-gateway, merged-by-the-sorts-key
- **LIBRARY-021**: A project's Artifacts tab, opened from the project's New tab, shows the same list for that project alone: each computer the project is on is asked with the project's id on that computer (`default` for the computer's own Conversations), and a computer it is not on is not asked. A row with no `channelId` belongs to that computer's Conversations.
  Required scenarios: project-artifacts-tab, project-asks-each-computer-it-is-on
- **LIBRARY-022**: An answer to an earlier question is dropped. A changed question starts from page one alone, whatever was read of the last; a refresh of the same question keeps the rows on screen until every computer has answered its first page or refused.
  Model rules: desktop-workspace-library-feed#Fresh
  Required scenarios: a-late-answer-never-shows, a-refresh-keeps-rows-until-answered, a-new-question-asks-page-one-only
- **LIBRARY-023**: The Library and the Artifacts tab ask for page one again when they open and when the window gains focus, so a chat whose share ended leaves the list.
  Required scenarios: library-drops-expired-share
- **LIBRARY-024**: A computer that refuses (forbidden, method_unavailable, temporarily_unavailable) is named under the list while the others' rows still show. A stale cursor starts that question again from page one. While a computer's answer is not `whole`, the list says "Some chats are still being added." A page with fewer rows than asked is paged on `next`.
  Required scenarios: a-refusing-computer-is-named, a-stale-cursor-starts-again, chats-still-being-added
- **LIBRARY-025**: The Library page opens on its Recents tab, which asks `sort: recent`; the Artifacts tab and a project folder ask `sort: newest`. A Recents row shows how long ago its gateway key `recentAt` was, as "Opened …" when that key is the person's open (`openedAt` equals `recentAt`) and as "Published …" otherwise; the window never works out the key, and a recent page with a row missing `recentAt` is taken as a failed answer. The Artifacts tab says only how long ago it was published. Every time the chat's artifact focus view shows an artifact (from a chat chip, a Library card, Outputs or an agent's window change), the window calls `artifact.opened` for it on that artifact's computer, once per artifact shown; the answer and any failure change nothing on screen, and the gateway alone decides whether a mark is written.
  Required scenarios: library-recents-tab, recents-says-opened-or-published, the-focus-view-marks-each-artifact-it-shows, a-recent-row-without-its-key-fails-the-page
- **LIBRARY-026**: The Type menu offers "Any type" and only the kinds the gateways' first pages name for the question (LIBRARY-011), each beside its own icon, in the catalog's order: the union over every computer asked, once every one has answered its first page; a computer that refused it offers none. When one answered without `kinds`, every kind is offered. Until every computer has answered a new question, the menu keeps what it offered for the last one, and before the first answers it offers only "Any type". The type chosen is always offered.
  Model rules: desktop-workspace-library-feed#MenuFresh
  Required scenarios: library-type-menu-offers-what-exists, the-menu-offers-only-kinds-that-exist, the-menu-offers-the-union-once-every-computer-answered, a-computer-that-does-not-know-offers-every-kind, a-new-question-keeps-the-last-kinds-until-answered, only-a-first-page-names-kinds
- **LIBRARY-027**: Opening an artifact from the Library shows it even when the window does not hold its chat: one its chat list has not brought yet, or an archived one. The chat beside it with its button, "Ask agent", "Show in Outputs" and "Refresh" need the chat, so they show only while the window holds it, and appear when it arrives. The view closes when its chat leaves while it is open.
  Model rules: desktop-workspace-chat-details-card#ViewOpensWithoutChat, desktop-workspace-chat-details-card#ViewLeavesWithChat
  Required scenarios: opens-before-its-chat-is-listed, opens-when-its-chat-is-archived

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
- [x] `model` `ArtifactIndex.tla` (3a-ii): the file incarnation in the
  cursor, a remake part where a walk holding a cursor sees the file made
  again and its next page refused; one more negative control (18).
- [x] `unit` `crates/nessa-conversation/tests/conversation/artifact_library.rs`
  (service over real Cedar, store and listing, 5,000-chat bound),
  `artifact_listing_store.rs` (walk and query),
  `crates/nessa-gateway/tests/product/artifact_library.rs` (byte bound, kinds).
- [x] `eval` `library-lists-own-and-shared.ts`, `library-drops-expired-share.ts`,
  `library-pages-while-writes-land.ts`, `library-many-chats.ts`; the two
  3a-i stories read through `artifact.library`.

- [x] `model` `ArtifactRecents.tla` (3b): the Recents order and cursor over
  new heads and opens at any time on a clock that can step back; 4 negative
  controls. `ArtifactIndex.tla`: the mark write checks the row, not the share.
- [x] `unit` `artifact_listing_store.rs` (marks, recent walk, ties, floor),
  `artifact_library.rs` (service: open, revoke, cursor), gateway
  `artifact_library.rs` (recent cursor and `openedAt`).
- [x] `eval` `library-recents-after-open.ts`; `library-many-chats.ts` pages
  both orders.
- [x] `model` `docs/state/tla/services/desktop/workspace/LibraryFeed.tla` (Fresh, Prefix, WholeWhenDone, NoTwice; 5 negative controls in `scripts/state-docs/probes/library-feed.mjs`) and the Library as a page in `PlacesScreen.tla`.
- [x] `property` `src/desktop/library/model/library-feed.property.test.ts`: every ordering of asks, fetches and answers over two computers.
- [x] `unit` `src/desktop/library/model/library-feed.test.ts`, `library-ask.test.ts`.
- [x] `eval` `verification/eval/desktop/stories/library-lists-and-filters.ts`, `library-project-artifacts-tab.ts`, `verification/eval/enterprise/stories/library-drops-expired-share.ts`.
- [x] `model` `LibraryFeed.tla` (desktop Recents): a question carries its sort and the merge uses that sort's key; control "Recents is merged by when each was published, not by its place" breaks `Prefix`.
- [x] `property` `library-feed.property.test.ts` adds a Recents question whose `recordedAt` order differs from its `recentAt` order.
- [x] `unit` `library-row.test.ts` (opened or published), `use-mark-opened.test.tsx` (the hook the focus view uses marks each artifact once; the focus view's wiring is covered by the eval story), gateway `artifact_library.rs` (`recentAt` only on recent rows).
- [x] `eval` `verification/eval/desktop/stories/library-recents-tab.ts`.
- [x] `model` `docs/state/tla/services/desktop/workspace/ChatDetailsCard.tla`: a view opens without its chat and closes when that chat leaves; 2 negative controls.
- [x] `unit` `src/desktop/workspace/adapters/store/artifact-commands.test.ts`, `src/desktop/workspace/model/chat-details.test.ts`, `src/desktop/workspace/ui/chat-views/chat-views.test.tsx`.
- [x] `eval` `verification/eval/desktop/stories/library-opens-before-chat-listed.ts`, `library-opens-archived-chat.ts`.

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
- `crates/nessa-conversation/tests/conversation/artifact_library.rs`
- `crates/nessa-gateway/tests/product/artifact_library.rs`
- `verification/eval/desktop/stories/library-lists-own-and-shared.ts`
- `verification/eval/desktop/stories/library-drops-expired-share.ts`
- `verification/eval/desktop/stories/library-pages-while-writes-land.ts`
- `verification/eval/desktop/stories/library-many-chats.ts`
- `verification/eval/desktop/stories/library-recents-after-open.ts`
- `docs/state/services/desktop/workspace/library-feed.md`
- `src/desktop/library/model/library-feed.property.test.ts`
- `src/desktop/library/model/library-feed.test.ts`
- `src/desktop/library/model/library-ask.test.ts`
- `src/desktop/workspace/adapters/gateway/artifacts-gateway.test.ts`
- `verification/eval/desktop/stories/library-lists-and-filters.ts`
- `verification/eval/desktop/stories/library-project-artifacts-tab.ts`
- `verification/eval/enterprise/stories/library-drops-expired-share.ts`
- `src/desktop/library/model/library-row.test.ts`
- `src/desktop/workspace/ui/artifacts/use-mark-opened.test.tsx`
- `verification/eval/desktop/stories/library-recents-tab.ts`
- `verification/eval/desktop/stories/library-opens-before-chat-listed.ts`
- `verification/eval/desktop/stories/library-opens-archived-chat.ts`
