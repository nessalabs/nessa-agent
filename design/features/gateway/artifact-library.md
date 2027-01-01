# Artifacts Library: the listing owner

## User intent

Saurav, tracking issue `#2181`: "we need to have an overall artifacts tab or
call it Library where all the artifacts will be shown as well we can show
Projects as folders and inside them we can show respective artifacts and also
recently published or open artifacts". It reads the
[artifact store](artifact-store.md), which owns every artifact; this file holds
the rules of who sees which rows, in which order, and how much work a page does.
The desktop (phase 4) adds its rules here too.

Sources, each quoted where a rule below rests on it:

- [Artifacts in a store of their own](artifact-store.md): one row per artifact
  with every chat that shows it, in the order the newest versions were recorded.
- Plan v4.1, `/mnt/project-files/artifacts-library/plan.md`, "3a-ii": "nothing
  about a chat that is not admitted is counted or paged", "a cursor from another
  incarnation is refused".
- Plan v4.1, "3b": "`artifacts.markOpened`: Cedar `ArtifactRead`", "marks in the
  metadata DB keyed by person, gateway clock, written when moving forward
  >= 60 s", "a mark is shown only through the listing join and admission, and
  is deleted when its listing row is deleted", "sort recent = max(mark,
  recorded_at) desc".
- [Order the Library by when each artifact was last opened or published](../../../docs/state/services/gateway/artifact-recents.md)
  and its model `ArtifactRecents.tla`: the Recents order and cursor.

## Observations and assumptions

- The artifact store owns every artifact, its versions, the chats that show it
  and each person's openings. A write is listed in the transaction that made it.
- A chat's owner and its shares are the chat's. The store knows only that the
  chat shows the artifact, so a page asks the policy about each chat it meets.
- Cedar `ArtifactRead` decides who reads a chat, owner and share rows alike,
  and names the policies that allowed it; `owner.artifact_read` is the owner
  rule. A conversation share is not in the chat list feed, so the chat list
  cannot be the source of candidate chats.
- Rows of chats the caller cannot read can outnumber the rest by far (a
  teammate's gateway with thousands of chats), so a page's work is bounded by
  rows read, not rows given.

## Decisions

- Admission is Cedar alone, per chat met in the walk, not a candidate list
  gathered from the chat-list catalogues and `shares.listSessions` first: a second
  list of who reads what would be a second authority, and shares are not in
  the chat list feed. Reach is read from the allowing policy.
- `read_access`: a person's own window reads the Library, and a plugin reads the
  part its right to artifacts reaches
  ([APPRIGHT-008](plugin-rights.md)). Agents and guests are refused, because the
  read spans every chat the caller can open and neither is given that.
- Opened marks live in the artifact store beside their rows: the join that
  orders Recents and the delete that takes a mark with its row then sit in one
  transaction.
- `artifacts.markOpened` admits the same readers as `artifacts.list` (a
  person's own window or phone, one check `library_reader` in `read_access.rs` for
  both) and the chat by Cedar `ArtifactRead`. Plan 3b asked for a Cedar
  forbid for guests; Cedar already refuses them: `guest_call.methods`
  permits only methods the manifest marks `guest`, and `artifacts.markOpened` is
  not one.
- The mark write checks in its transaction that the artifact is there.
  The share is in another store, so a revoke can land between the admission
  and the write; that mark is written but never shown, since every mark is
  shown only through the reader's admission.
- A row's place apart from marks is `recent_ms`, which only moves forward,
  rather than its head's `recorded_at`: a new head recorded on a clock that
  stepped back would move the row behind a reader's cursor and give it twice
  (`ArtifactRecents.tla`, control "a new head placed by its own
  recorded_at").

## Requirements

- **LIBRARY-001**: The Library lists one row per artifact of the store, its newest version, read from the rows the artifact's own writes made (ARTSTORE-020). There is no second listing to bring into line: a publish, a new version and a deletion are in the next page asked once they are answered.
  Required scenarios: unpublish-removes-row, listed-after-a-kill
- **LIBRARY-004**: One table beside `media_type_for` gives every media type the Library's kind (document, page, dashboard, investigation, text, word, spreadsheet, slides, pdf, image, video, audio, code, data, archive, other); "document" (Markdown), "page" (HTML), "dashboard" (`application/vnd.nessa.dashboard+json`, a `.dashboard.json` file) and "investigation" (`application/vnd.nessa.investigation+json`, which only [`show_investigation`](../desktop/investigations.md) writes) mean what the chat's artifact chip means by them. The kind is derived, never stored. Files published before Word, Excel and PowerPoint were named keep `application/octet-stream` and list as other. `media_type_for` names Word, Excel and PowerPoint files.
  Required scenarios: every-published-media-type-has-one-kind, chat-kinds-mean-what-the-chat-chip-means, every-wire-kind-is-one-library-kind
- **LIBRARY-005**: `artifacts.list` gives rows in the order their newest versions were recorded, newest first, paged by a cursor of the store's incarnation and the last row's place. An artifact is reached as `own` or `group` when the person or their group owns it, in the app it was made through, with or without a chat; otherwise through a chat that shows it, admitted by Cedar `ArtifactRead` for the person and the gateway's read admission, as `share` when the share rule allowed it. Each chat met in the walk is admitted once per request; a chat not admitted gives no row and is not counted, a share past its `endsAtMs` admits nothing, and a share revoked between pages stops the next page. Every person permit of `artifacts.read` names its reach. A row names a chat only when the caller may read one that shows it: the one it was made in while that does, else another. `projectId` (`default` holds every chat placed in no other channel), `reach`, `kind` and `app` (PLUGIN-010) narrow the admitted rows; `query` (1 to 128 characters) is folded by the one name fold the store keeps (lower case, final sigma as sigma) and matched as plain text inside the folded name, among the rows the page reads. A row written again during a walk lands above the cursor; no row is given twice. The cursor's `seq` counts every recorded change of the store, so it says how many were made between two positions, never whose or which chat's.
  Required scenarios: a-page-lists-own-and-shared-artifacts-and-nothing-else, an-expired-share-admits-nothing, pages-follow-the-cursor-and-filters-narrow-them, an-artifact-whose-chat-was-deleted-stays-in-its-owners-library, an-artifact-two-chats-link-is-one-row-reached-through-either, a-name-query-matches-the-folded-name-whatever-its-characters, every-policy-that-permits-artifact-read-names-its-reach, lists-own-and-shared, drops-expired-share, pages-while-writes-land
- **LIBRARY-006**: The answer says `whole: false` when the policy could not decide a chat the page met, and `true` otherwise. The last page names no `next`. A cursor from another incarnation of the gateway's stores, as after a restore, is refused with `invalid_request`. Only a person's own window, or a plugin with a right to artifacts may call it; any other reader is refused with `not_allowed`. A gateway with no artifact store bound answers `not_supported`.
  Required scenarios: a-cursor-from-another-listing-file-is-refused, whole-is-false-only-while-a-reach-cannot-be-decided, a-gateway-with-no-listing-answers-the-method-unavailable
- **LIBRARY-007**: A page does bounded work: at most `limit` rows (1 to 200, 50 by default), at most 48 KiB of rows (the gateway cuts the page and names the last row kept as `next`), and at most 4,096 rows read; a first page also reads at most 65,536 listed artifacts and admits at most 4,096 chats to name `kinds` (LIBRARY-011). The bounds are published by the schema (`limit`, `query`, `x-pageBytes`) and catalogued in `docs/limits.md`. A page that reaches the read bound may be short or empty with `next` set. Over 5,000 chats the caller cannot read, each page answers within its time budget. In both orders (`newest` and `recent`).
  Required scenarios: a-page-does-bounded-work-over-five-thousand-chats-it-may-not-read, a-page-stops-before-its-rows-pass-the-byte-budget-and-names-the-last-row, a-page-that-fits-keeps-the-walks-next, a-limit-or-query-past-the-schema-bound-is-refused, a-query-that-matches-nothing-still-reads-a-bounded-page, bounded-over-many-chats
- **LIBRARY-008**: `artifacts.markOpened {sessionId, artifactId}` writes the caller's opened mark of an artifact, keyed by the person, at the gateway's clock, only when the person has no mark of it yet or the mark moves forward by at least the limit `artifact.opened_mark_forward`, and only while the artifact is there and the named chat shows it; it answers whether it wrote one. Only a person's own window may call it, and only for a chat Cedar `ArtifactRead` admits them to. A person's mark orders only their own Library and is shown as the row's `openedAtMs` only through the row and the person's admission, so after a revoke neither the row nor the mark is shown. Deleting the artifact deletes its marks in the same transaction; a new version keeps them (ARTSTORE-021).
  Required scenarios: an-open-puts-the-artifact-first-in-the-openers-recents, only-a-reader-of-the-chat-marks-it-and-a-revoked-share-shows-nothing, recents-after-open
- **LIBRARY-009**: `artifacts.list {sort: recent}` gives admitted rows by key `max(recent_ms, the caller's mark)`, newest first, `seq` breaking ties. A row's `recent_ms` is its first head's `recorded_at`, then the latest of it and each new head's, so a row only moves toward the front: a walk never gives a row twice, and gives every row that did not move during it.
  Model rules: gateway-artifact-recents#WalkNoRepeat, gateway-artifact-recents#WalkMissesNone
  Required scenarios: recents-after-open
- **LIBRARY-010**: A `recent` page's cursor is the store's incarnation, the last row's key (`at`) and its `seq`, and each of its rows carries its key as `recentAtMs` (a `newest` row carries none), so a client that merges pages from several gateways merges by the gateway's own key; a cursor without `at` for `recent`, or with it for `newest`, is refused with `invalid_request`, and the byte-cut page names the last row kept by its place. Admission, filters, `whole` and the page bounds are those of `newest`. A gateway with no artifact store bound answers `artifacts.markOpened` with `not_supported`.
  Model rules: gateway-artifact-recents#WalkNoRepeat
  Required scenarios: a-recent-cursor-carries-its-place-and-a-mismatched-one-is-refused, a-recent-page-names-its-next-by-place-and-says-the-open, a-gateway-with-no-listing-marks-nothing
- **LIBRARY-011**: A first `artifacts.list` page (no `cursor`) names `kinds`: the kinds of every artifact that passes every filter of the ask but `kind`, each once, in the catalog's order. They are read apart from the page's walk, as the distinct owners, chats and media types of the newest versions (ARTSTORE-022, with `query` matched as for rows); each is admitted as the walk admits it, and `reach` and `projectId` apply; the page's rows and `next` do not change. A gateway with more than 65,536 artifacts in all, whatever the query matches (`artifact.library_kinds_artifacts`), or with more than 65,536 such combinations, readable or not (`artifact.library_facets`), or with more than 4,096 chats among them (`artifact.library_kinds_chats`), or with a chat among them the policy could not decide, names no `kinds`; neither does a later page. Counting kinds changes neither `whole` nor the page's rows.
  Required scenarios: a-first-page-names-the-kinds-every-filter-but-kind-keeps, a-first-pages-kinds-reach-the-wire-and-a-byte-cut-keeps-them, a-page-does-bounded-work-over-five-thousand-chats-it-may-not-read

- **LIBRARY-020**: The desktop Library page asks `artifacts.list` of every computer the window is connected to and shows one list in the order the question's sort names, merged by the key each computer paged by: `recentAtMs` for `recent`, `recordedAtMs` for `newest`. A row is drawn only once every computer that may still have one above it has answered, each row once. Type, App (PLUGIN-010), From (Anyone, Made for me, Shared with me; never an agent) and the search box are asked of the gateway as `kind`, `app`, `reach` and `query`; each computer's request is fixed when the question is asked, and pages differ only by cursor. Page size (60) stays within the gateway's `limit` cap (1 to 200), and the query length is read from the schema's `query` bound (128 characters); the gateway owns both. Opening a row leaves the Library for the chat's focus view, or in the Issues layout opens a tab beside the Library page (LIBTAB-001).
  Model rules: desktop-workspace-library-feed#Prefix, desktop-workspace-library-feed#NoTwice, desktop-workspace-library-feed#WholeWhenDone
  Required scenarios: library-lists-and-filters, every-ordering-shows-the-start-of-the-merge, every-row-once-when-done, filters-ask-the-gateway, merged-by-the-sorts-key
- **LIBRARY-021**: A project's Artifacts tab, opened from the project's New tab, shows the same list for that project alone: each computer the project is on is asked with the project's id on that computer, and a computer it is not on is not asked. A row with no `projectId` is in no project.
  Required scenarios: project-artifacts-tab, project-asks-each-computer-it-is-on
- **LIBRARY-022**: An answer to an earlier question is dropped. A changed question starts from page one alone, whatever was read of the last; a refresh of the same question keeps the rows on screen until the new list is as long or has ended, and a computer that did not answer keeps the rows last read from it. One that says the person may not read it keeps none.
  Model rules: desktop-workspace-library-feed#Fresh
  Required scenarios: a-late-answer-never-shows, a-refresh-keeps-rows-until-answered, a-refresh-keeps-its-length, a-new-question-asks-page-one-only
- **LIBRARY-023**: The Library and the Artifacts tab ask for page one again when they open and when the window gains focus, so a chat whose share ended leaves the list.
  Required scenarios: library-drops-expired-share
- **LIBRARY-024**: A computer that refuses (forbidden, not_supported, busy) is named under the list while the others' rows still show. A stale cursor starts that question again from page one. While a computer's answer is not `whole`, the list says "Some chats could not be checked." A page with fewer rows than asked is paged on `next`.
  Required scenarios: a-refusing-computer-is-named, a-stale-cursor-starts-again, chats-that-could-not-be-checked
- **LIBRARY-025**: The Library page opens on its Recents tab, which asks `sort: recent`; the Artifacts tab and a project folder ask `sort: newest`. A Recents row shows how long ago its gateway key `recentAtMs` was, as "Opened …" when that key is the person's open (`openedAtMs` equals `recentAtMs`) and as "Updated …" otherwise ("Published" says that an artifact is online, LIBACT-005); the window never works out the key, and a recent page with a row missing `recentAtMs` is taken as a failed answer. The Artifacts tab says only how long ago it was published. Every time the chat's artifact focus view shows an artifact (from a chat chip, a Library card, Outputs or an agent's window change), or a Library tab shows one, the window calls `artifacts.markOpened` for it on that artifact's computer, once per artifact shown; the answer and any failure change nothing on screen, and the gateway alone decides whether a mark is written.
  Required scenarios: library-recents-tab, recents-says-opened-or-published, the-focus-view-marks-each-artifact-it-shows, a-recent-row-without-its-key-fails-the-page
- **LIBRARY-026**: The Type menu offers "Any type" and only the kinds the gateways' first pages name for the question (LIBRARY-011), each beside its own icon, in the catalog's order: the union over every computer asked, once every one has answered its first page; a computer that refused it offers none. When one answered without `kinds`, every kind is offered. Until every computer has answered a new question, the menu keeps what it offered for the last one, and before the first answers it offers only "Any type". The type chosen is always offered.
  Model rules: desktop-workspace-library-feed#MenuFresh
  Required scenarios: library-type-menu-offers-what-exists, the-menu-offers-only-kinds-that-exist, the-menu-offers-the-union-once-every-computer-answered, a-computer-that-does-not-know-offers-every-kind, a-new-question-keeps-the-last-kinds-until-answered, only-a-first-page-names-kinds
- **LIBRARY-027**: Opening an artifact from the Library shows it even when the window does not hold its chat: one its chat list has not brought yet, or an archived one. The chat beside it with its button, "Ask agent", "Show in Outputs" and "Refresh" need the chat, so they show only while the window holds it, and appear when it arrives. The view closes when its chat leaves while it is open.
  Model rules: desktop-workspace-chat-details-card#ViewOpensWithoutChat, desktop-workspace-chat-details-card#ViewLeavesWithChat
  Required scenarios: opens-before-its-chat-is-listed, opens-when-its-chat-is-archived
- **LIBRARY-028**: Listing artifacts and folders, and reading an artifact's versions, comments, replies and chats, never waits on or is refused for the few places the gateway has for reading files' bytes, so several windows that look at once are all answered.
  Required scenarios: lists-answer-while-every-file-read-is-taken
- **LIBRARY-029**: A row carries `title` when its title is its first line (ARTSTORE-030), and none when its title is its name. `query` finds a row by its name or by the title it shows. The Library, an opened artifact, its tab, the chip and the lists in a chat, and a pinned file all show the same title of a version (an open document's own view and tab run ahead of it while it is typed, LIVEUI-008, and show the first line of a version recorded before ARTSTORE-031), and without one they show the name in words, as before. A gateway sends it as plain text, and the window draws it as text. Renaming starts from the title shown: leaving it as it is renames nothing, and typing the file's own name gives it that name over its first line.
  Required scenarios: a-row-says-its-first-line, a-query-finds-the-shown-title, one-title-everywhere, renaming-starts-from-the-title, its-own-name-over-a-first-line, a-pin-follows-its-title, library-titles-from-first-lines
- **LIBRARY-030**: An artifact whose chat was deleted, or that no chat the caller may read links to, is listed with its name, kind and time and names no chat: it offers no Open and no "Go to chat". This holds until the methods that read an artifact without a chat are there (ARTSTORE plan, `methods`).
  Required scenarios: no-chat-to-open

## Plan

- [x] `store` The rows, the walk, the marks and the kinds are the artifact
  store's (ARTSTORE-020 to -022). The listing file, its drain and the models of
  both are gone with it.
- [x] `eval` `verification/eval/desktop/stories/library-unpublish-removes-row.ts`,
  `library-listed-after-a-kill.ts`.
- [x] `unit` `crates/nessa-conversation/tests/conversation/artifact_library.rs`
  (service over real Cedar and the store's stand-in, 5,000-chat bound),
  `crates/nessa-gateway-work/tests/artifacts/library.rs` (byte bound, kinds).
- [x] `eval` `library-lists-own-and-shared.ts`, `library-drops-expired-share.ts`,
  `library-pages-while-writes-land.ts`, `library-many-chats.ts`.

- [x] `model` `ArtifactRecents.tla` (3b): the Recents order and cursor over
  new heads and opens at any time on a clock that can step back; 4 negative
  controls.
- [x] `unit` `crates/nessa-artifacts/tests/artifacts/library.rs` (marks, recent
  walk, ties), `artifact_library.rs` (service: open, revoke, cursor), the
  handler's `tests/artifacts/library.rs` (recent cursor and `openedAtMs`).
- [x] `eval` `library-recents-after-open.ts`; `library-many-chats.ts` pages
  both orders.
- [x] `model` `docs/state/tla/services/desktop/workspace/LibraryFeed.tla` (Fresh, Prefix, WholeWhenDone, NoTwice; 5 negative controls in `scripts/state-docs/probes/library-feed.mjs`) and the Library as a page in `PlacesScreen.tla`.
- [x] `property` `src/desktop/library/model/library-feed.property.test.ts`: every ordering of asks, fetches and answers over two computers.
- [x] `unit` `src/desktop/library/model/library-feed.test.ts`, `library-ask.test.ts`.
- [x] `eval` `verification/eval/desktop/stories/library-lists-and-filters.ts`, `library-project-artifacts-tab.ts`, `verification/eval/enterprise/stories/library-drops-expired-share.ts`.
- [x] `model` `LibraryFeed.tla` (desktop Recents): a question carries its sort and the merge uses that sort's key; control "Recents is merged by when each was published, not by its place" breaks `Prefix`.
- [x] `property` `library-feed.property.test.ts` adds a Recents question whose `recordedAtMs` order differs from its `recentAtMs` order.
- [x] `unit` `library-row.test.ts` (opened or published), `use-mark-opened.test.tsx` (the hook the focus view uses marks each artifact once; the focus view's wiring is covered by the eval story), the handler's `tests/artifacts/library.rs` (`recentAtMs` only on recent rows).
- [x] `eval` `verification/eval/desktop/stories/library-recents-tab.ts`.
- [x] `titles` Titles from first lines: `crates/nessa-artifacts/tests/artifacts/titles.rs`
  on the three stores, the row and the query in the two `artifact_library.rs`,
  the dialog in `rename-artifact.test.tsx`, and
  `verification/eval/desktop/stories/library-titles-from-first-lines.ts`.
- [x] `model` `docs/state/tla/services/desktop/workspace/ChatDetailsCard.tla`: a view opens without its chat and closes when that chat leaves; 2 negative controls.
- [x] `unit` `src/desktop/workspace/adapters/store/artifact-commands.test.ts`, `src/desktop/workspace/model/chat-details.test.ts`, `src/desktop/workspace/ui/chat-views/chat-views.test.tsx`.
- [x] `eval` `verification/eval/desktop/stories/library-opens-before-chat-listed.ts`, `library-opens-archived-chat.ts`.

## Verification

- `crates/nessa-agent-tools/tests/conversation/publish_file.rs`
- `crates/nessa-artifacts/tests/artifacts/library.rs`
- `crates/nessa-conversation/src/application/publish_file.rs`
- `crates/nessa-conversation/tests/fixtures/artifact-kinds.json`, read by `publish_file.rs` and `src/desktop/workspace/model/artifact-kinds.test.ts`
- `verification/eval/desktop/stories/library-unpublish-removes-row.ts`
- `verification/eval/desktop/stories/library-listed-after-a-kill.ts`
- `crates/nessa-conversation/tests/conversation/artifact_library.rs`
- `crates/nessa-gateway-work/tests/artifacts/library.rs`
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
- `crates/nessa-artifacts/tests/artifacts/titles.rs`
- `src/desktop/library/ui/rename-artifact.test.tsx`
- `src/desktop/workspace/model/artifacts.test.ts`
- `verification/eval/desktop/stories/library-titles-from-first-lines.ts`
- `verification/eval/desktop/stories/library-opens-before-chat-listed.ts`
- `verification/eval/desktop/stories/library-opens-archived-chat.ts`
