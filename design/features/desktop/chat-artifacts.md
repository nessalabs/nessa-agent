# Chat artifacts

## User intent

A chat can produce markdown and HTML artifacts. A person sees each as a card in
the transcript and opens it in the focus view, alone or beside the chat. A
markdown document can be edited and commented on, and edits never silently lose
anyone's text: the person's edits, the agent's edits and other people's comments
all survive, and content is replaced only when someone explicitly chose to
replace it. Any artifact can be handed to the chat's agent with "Ask agent",
optionally with a quote or a comment, and the agent's change shows as a new
version. An HTML page is only viewed, never shows its source, and cannot reach
the network or the app.

Sources, each quoted where a rule below rests on it:

- Build plan v6 (`/mnt/project-files/chat-artifacts/build/plan.md`, project
  files), decisions 1 to 14. Approved by Saurav on 2026-12-10.
- [Artifacts in a store of their own](../gateway/artifact-store.md),
  [Writes to a document or page](../../../docs/state/services/gateway/artifact-edits.md),
  [Ask agent about an artifact](../../../docs/state/services/gateway/artifact-ask.md).
- [Publishing files and deleting outputs](publish-file.md): PUBLISH-001 is
  unchanged; a plain output's republish behaves as before.

## Observations and assumptions

- The gateway decides a write only from facts it owns: the newest version of
  the artifact, its write receipts, and what the request asks (`replace`). It
  never trusts a caller's claim about which content it holds.
- A chat shows the artifacts it links to, each under the name it was published
  by there; the artifact store owns them. Markdown is a document, HTML is a
  page, anything else is a plain output; the rules for documents and pages
  apply whenever the name's newest version is markdown or HTML.
- A chat's artifacts come with its followed view, and an open one is followed
  with `artifacts.follow` (ARTIFACT-023); `ArtifactSource` only asks and writes.
  The chat view's artifact rows carry no change number: a row says only which
  version it is, versions are dense and only grow, and a removal is final, so
  the higher version wins. The change number on `artifacts.get`,
  `artifacts.listVersions`, comment answers and `artifacts.follow` orders what the
  view does not carry: comment changes and the removal.
- Checks run on a local world with mock agents; window checks run in Chromium.
  Each story names the capability of the phase that ships it and reports "not
  reached" until then (`artifacts.listVersions` A, `artifacts.listComments` B,
  `artifact.agent` C, `artifact.window` D).

## Requirements

- **ARTIFACT-001**: The first publish of a name in a chat mints a random 128-bit artifact id; every later publish of that name there is its next version (1, 2, 3, at most 200); a name published after its artifact was deleted is a new artifact, and an id is never reused.
  Required scenarios: ids-and-versions
- **ARTIFACT-002**: A retried write (the same request id, or the same tool call) is answered with its first answer before anything else is decided, and makes at most one version. A Markdown document's answers go with it when it is deleted.
  Required scenarios: retry-makes-one-version
- **ARTIFACT-003**: The agent changes a document with `edit_artifact` patches applied in order, to a Markdown document's live text ([LIVEDOC-017](../gateway/live-docs.md)) or an HTML page's newest version; each old text must occur exactly once (`edit_not_found`, `edit_ambiguous`), and a person's edit made before the patch is still there after it.
  Required scenarios: agent-patch-keeps-person-edit
- **ARTIFACT-004**: `publish_file` over an artifact whose newest version is markdown or HTML is a whole replacement: it needs the newest version as its base and `replace: true` (`revision_moved`, `replace_required`), whatever type its file's extension gives it (PUBLISH-003), except that a Markdown document stays Markdown (`not_a_document`), and it is audited as a replacement.
  Required scenarios: replacement-needs-replace
- **ARTIFACT-005**: While a document can't be live, or a draft on this device is finished first ([LIVEUI-001 and LIVEUI-003](live-doc-view.md)), a person's edits autosave to a local draft and become a version on Done, close, switching file, or every five minutes while the draft differs from the version it is built on; a retry resends its request id and makes one version. A live document's versions are made by the gateway ([LIVEDOC-008](../gateway/live-docs.md)).
  Required scenarios: edit-done-new-version
- **ARTIFACT-006**: In that same way of editing, a stale commit on the desktop merges block by block with the newest version: clean blocks merge, deletions included, conflicting blocks are shown inline, and "Keep mine" replaces only those blocks, audited. A draft starts from the version its open editor was loaded with, however late the typing starts, so an agent's version that arrives in between is merged and never saved over.
  Required scenarios: stale-merges-and-shows-conflicts, typing-after-an-agents-edit-keeps-both
- **ARTIFACT-007**: An artifact holding 200 versions refuses another with `version_limit_reached`, and the window says so when it saves a document edited that way.
  Required scenarios: version-cap
- **ARTIFACT-008**: Deleting an artifact names it by id and removes every version of it and nothing of another artifact, even one with the same bytes, from every chat that shows it; its comments go with it, and a comment racing the delete is refused or goes with it.
  Required scenarios: unpublish-takes-only-its-artifact, unpublish-racing-comment
- **ARTIFACT-009**: Comments live with their artifact in the artifact store: each names an artifact that is there, replies name an existing thread, caps and the per-author rate hold, and a retry makes one write; another ask under the same request id is refused. An anchor quotes the Markdown version it is on, with its context, and shows as outdated once the newest version drops the quote. A comment-level share holder can comment. Every answer fits the frame: threads come in pages filled up to 48 KiB, a thread names its earlier replies, `artifacts.listReplies` pages them, and a write answers only the reply it wrote. The window's comments rail shows every page and every reply, read at one change number, and shows what the person sent until a listing holds it.
  Required scenarios: comment-thread-retry-makes-one, comment-pages-fit-the-frame, comment-share-holder-comments, anchors-follow-the-newest-version, window-rail-reads-every-page
- **ARTIFACT-010**: Who may: reading an artifact, its versions and comments follows read; commenting, replying and resolving follows comment (owner, comment and use shares); recording a version and deleting stay with the artifact's owner, in the app it was made through (ARTSTORE-011).
  Required scenarios: artifact-reads-follow-read, artifact-comments-follow-comment, artifact-writes-stay-with-owner
- **ARTIFACT-011**: Deleting a chat keeps its artifacts with their comments, for everyone who may still read the artifact, unless the person asked for its artifacts to go too; then the comments go with them. No comment is written through a deleted chat.
  Required scenarios: chat-delete-keeps-or-takes-artifacts, a-deleted-chat-keeps-the-comments
- **ARTIFACT-012**: Ask agent sends a turn naming the artifact, its version and optionally a quote or comment; a send that names a thread the artifact does not hold is refused (`comment_target_gone`), and a retry of a send already admitted is answered as it was. The agent reads it and its edit shows as a new version. Ask works from a new comment and from a reply (the Ask agent chip stays on the composer while replying), and typing `@` with the agent's name (or `@agent`) in a comment turns Ask on; it never turns it off.
  Required scenarios: ask-agent-with-quote, ask-from-reply-folds-in-chat, ask-from-reply-by-name
- **ARTIFACT-013**: An HTML page renders sandboxed: no network, no app IPC, links only through the host opener, view-only, never its source.
  Required scenarios: html-page-sandboxed
- **ARTIFACT-015**: The agent reads a document or page in pages of one version, lists its comment threads in pages that fit one answer, and replies to a thread as the agent for the person who started its turn, in owner and report-started turns alike; an asked artifact reaches the agent as the chat lists it when each turn starts, or as removed. An ask from a comment thread tells the agent to reply in that thread with what it changed or its answer.
  Required scenarios: agent-reads-and-replies
- **ARTIFACT-017**: The agent lists the chat's artifacts with `list_artifacts`: each artifact's id, name, media type, newest version, when that version was recorded and how many of its comment threads are open, the most recently versioned first, in pages that fit one answer, in owner and report-started turns alike. A page's cursor names a place in that order, so artifacts versioned or removed in between are neither skipped nor repeated, except the one that moved.
  Required scenarios: agent-finds-artifact-in-later-turn
- **ARTIFACT-018**: When an ask names a comment thread, the agent's reply and any `edit_artifact` naming the thread (`commentId`) are written only while the turn's lease is live (`lease_ended`) and the artifact holds the thread (`comment_target_gone`; a resolved thread takes them, as for people), the lease checked under the session lock, held until the artifact store answered, and the thread in the store's transaction. The edit's version records the thread as its cause (`commentId` on the version), and nothing else does. The agent has no tool to resolve a thread. The thread shows "Edited · vN" for each version whose `commentId` names it, read from the versions.
  Required scenarios: edit-for-thread-records-cause, ask-from-reply-folds-in-chat
- **ARTIFACT-019**: The chat draws an ask that names a thread as one folded row, "Comment on ‘title’"; unfolding it shows the ask's words and a link that opens the artifact at that thread. The open-at-thread request is taken once by the artifact view and cleared, so it can be made again and a remount does not repeat it. The thread it opens is listed even when resolved, offering Reopen in place of Resolve. The folded row keeps the chat's delivery rows: an ask that could not be sent says so and offers Send again and Dismiss, as any message does. The agent's reply follows it as one line (the ask tells the agent the thread holds the answer), its steps folded as in any reply.
  Required scenarios: ask-from-reply-folds-in-chat
- **ARTIFACT-020**: A thread shows the agent working while any ask naming it that the desktop knows of has not ended, and "No reply" when the newest ask naming it ended with no reply written for it, judged only once the comments read after the latest change answered (a reply carries the execution of the turn that wrote it, and any attempt of a resent turn counts). An ask whose turn failed while the gateway still owes a retry has not ended, and an ask steered into a running turn is answered by that turn: `answeringTurns` in `model/retry.ts` alone maps an ask to the turns that answer it and whether they ended. The desktop works this out from the chat as read and keeps no working flag: a late, repeated or lost event can leave it behind, never make it show an ask as ended that has not, and reading the chat again catches it up.
  Required scenarios: ask-from-reply-by-name
- **ARTIFACT-016**: A document's tables fill its page at any page width: choosing Wide widens them, choosing Standard narrows them again, and a resized column keeps its share of the table rather than its pixels.
  Required scenarios: tables-fill-the-page-width
- **ARTIFACT-021**: The comments rail closes before the artifact does: Esc, or a click outside the rail, closes only the rail, in the artifact view and in Outputs. A click that belongs to commenting (a comment highlight, selected text, the Comment or Ask agent buttons, the rail's edge, a menu or tooltip) leaves it open, and so does any click or Esc while the person has an unsent comment typed; a click on a dashboard number then opens no trace. The toolbar Comments button and the rail's own close button close it even then, because the person asked for exactly that.
  Required scenarios: rail-closes-before-the-view, unsent-comment-keeps-trace-closed
- **ARTIFACT-022**: A single line break inside a document's paragraph or list item is a Markdown soft break and shows as a space, so text an agent wrapped flows to the page width; hard breaks (two trailing spaces or a backslash), code blocks and inline code keep their line breaks. Opening, editing nothing and pressing Done leaves the stored bytes as they were, with no new version.
  Required scenarios: soft-breaks-flow-to-the-page-width
- **ARTIFACT-023**: An open artifact follows what other windows and agents do to it, also when it is in no chat or its chat is not shown. Whatever kind of change it hears of, it reads again what it shows from before that change. It is followed once however many places show it, and let go with the last. After a lost connection it is followed again ([FOLLOW-011](../gateway/following.md)), and read again when it changed meanwhile. A window that was refused, or whose connection was closed, asks again, waiting longer each time up to a minute, so that it hears again after signing in or once the gateway allows it. Once it is gone it is not followed again. One opened in a chat is followed through that chat, by whoever may read the chat, a guest too; when the chat no longer has it, it is followed by itself.
  Required scenarios: one-follow-for-all-who-look, made-in-a-chat, followed-again, refused-and-asked-again, left-while-it-connects, gone, heard-through-its-chat, taken-out-of-its-chat, renamed-while-open
- **ARTIFACT-024**: An artifact with as many versions as one can have opens, however long its names and titles are. Its versions are read a page at a time, and each page fits in one message. The check of ARTIFACT-007 reads all 200 back, with a long name and title.
  Required scenarios: reads-every-page
- **ARTIFACT-025**: An open document or page has one button that copies its text or saves it as a file, wherever it is open: its own view, its tab and Outputs. It can be saved before its text is read. A save that failed is told on that button.
  Required scenarios: one-button, before-it-is-read

## Plan

- [x] `model` ArtifactEdits, and the artifact store's ArtifactStore,
  ArtifactLinks and ArtifactOwner in `docs/state/tla/services/gateway/`,
  each with negative controls in `scripts/state-docs/probes/`.
- [x] `test` Ids, versions, the version cap, removal by id, the person-source
  refusal and owed comments in
  `crates/nessa-artifacts/tests/artifacts/`.
- [x] `policy-table` ARTIFACT-010 rows and a `share.comment` mutant in
  `crates/nessa-conversation-stores/tests/conversation/shares_policy.rs`.
- [x] `eval` ARTIFACT-001 and ARTIFACT-008 (unpublish-takes-only-its-artifact)
  run now; the other stories in `verification/eval/desktop/stories/` report
  "not reached" until their phase.
- [x] A: receipts, `edit_artifact`, replacement rules, `artifacts.addVersion`,
  `artifacts.get`/`versions`, version events.
- [x] B: comments and chat delete, since moved into the artifact store
  ([artifact-store.md](../gateway/artifact-store.md)); `eval` ARTIFACT-008 (unpublish-racing-comment), ARTIFACT-009 and
  ARTIFACT-011 run.
- [x] C: Ask agent on send and steer, agent tools; `model` ArtifactAsk (the
  asked artifact is resolved when each turn starts, pages read one version,
  replies come from a running turn as the agent); `eval` ARTIFACT-015 runs.
- [x] D: the desktop artifact view, drafts, merge, comments, HTML sandbox.
  Models `ArtifactView`, `ArtifactDraft`, `ArtifactDraftSave` and the
  `artifact` kind of `ChatDetailsCard` in
  `docs/state/tla/services/desktop/workspace/`, controls in
  `scripts/state-docs/probes/artifact-view.mjs` and `artifact-draft.mjs`,
  trace replays in `scripts/state-docs/replays/artifact-view.mjs`,
  `artifact-draft.mjs` and `chat-details-card.mjs`; tests
  `src/desktop/workspace/model/artifact-merge.test.ts` and
  `application/artifact-drafts.test.ts`, and the comments rail on B's
  contract in `adapters/gateway/artifact-comment-pages.test.ts` (every page
  at one change number, starting again when it moves) and
  `model/artifact-comment-pending.test.ts` (pending rows keyed by request
  id). `artifact.window` is shipped: the ARTIFACT-013 story and ARTIFACT-009
  `window-rail-reads-every-page` run, and with A and C on main so do
  ARTIFACT-005, -006, -007 and -012. In a window with no app sandbox (the gateway-served browser
  window) a page says it cannot be shown; the story checks the sandbox
  wherever the window has one.

- [ ] E (agents work on artifacts like docs, plan doc
  claude.ai/artifact/T8vB9rVHbVH1xTJTmayvpS, decisions by Saurav 2026-12-13):
  `model` ArtifactAsk extended with the lease and thread (ARTIFACT-018) and ArtifactThreadWorking
  (ARTIFACT-020) with controls; then PR 1 agent side (ARTIFACT-017, -018,
  ARTIFACT-012's send check, now in Requirements) and PR 2 desktop (ARTIFACT-012's Ask paths,
  -019, -020). The stress steps the plan named are eval stories now
  (stress steps moved into `verification/eval/`): PR 1 adds
  `chat-artifacts-list-lookup.ts` (ARTIFACT-017) and
  `chat-artifacts-thread-edit.ts` (ARTIFACT-018); PR 2 adds the window stories
  `chat-artifacts-thread-ask-window.ts` (ARTIFACT-012, -018, -019) and
  `chat-artifacts-reply-ask-window.ts` (ARTIFACT-012, -020). Both were built in one PR. ARTIFACT-004 stays as it is: merging an edited
  folder copy on publish was modelled and dropped, because the folder copy
  is a second copy of the document that the gateway cannot see, and three
  review rounds kept finding lost or silently dropped changes from it. The
  agent changes a document only with `edit_artifact`, whose old text must
  match the newest version.
  All of E's rules are in Requirements now.

## Verification

- Models: `docs/state/tla/services/gateway/ArtifactStore.tla`,
  `ArtifactLinks.tla`, `ArtifactOwner.tla`, `ArtifactEdits.tla`,
  `ArtifactAsk.tla`,
  and `docs/state/tla/services/desktop/workspace/ArtifactThreadWorking.tla`; controls in
  `scripts/state-docs/probes/artifact-store.mjs`, `artifact-edits.mjs`,
  `artifact-ask.mjs`,
  `artifact-thread-working.mjs`.
- Tests: `crates/nessa-agent-ports/tests/application/agent_execution/sessions/artifacts.rs`,
  `crates/nessa-agent-engine/tests/application/agent_execution/sessions/manager.rs`,
  `crates/nessa-agent-tools/tests/conversation/publish_file.rs`,
  `crates/nessa-acp/tests/acp/executions/prompt_content.rs`,
  `crates/nessa-conversation-stores/tests/conversation/shares_policy.rs`,
  `crates/nessa-conversation-stores/tests/conversation/owner_phone_policy.rs`,
  `packages/nessa-client/src/protocol/conversation-validate.test.ts`,
  `src/desktop/workspace/adapters/gateway/outputs-gateway.test.ts`.
- A comment share holder's reach (ARTIFACT-009, ARTIFACT-010) is the policy
  table's; B's story adds the store's side.
- Eval stories: `verification/eval/desktop/stories/chat-artifacts-*.ts`.
- ARTIFACT-021 `unsent-comment-keeps-trace-closed`: Lightbox `Artifacts/Dashboard` flow "In the window", step "Kept an unsent comment".
- ARTIFACT-015 beyond its story: the ask kept on the turn and rendered per
  delivery, listed or removed (`an_asked_artifact_is_given_as_the_chat_lists_it_when_each_turn_starts`),
  paged reads of one version (`an_agent_reads_one_version_of_a_document_in_pages`),
  listing, replies, late and removed replies
  (`an_agent_lists_comments_and_replies_as_the_agent_for_the_person`), a reply
  written only under its turn's live lease
  (`work_under_a_lease_runs_only_while_that_lease_is_live`,
  `a_lease_is_live_for_its_own_turn_and_its_running_commands_only`), a
  thread cut to fit (`a_thread_too_long_for_one_answer_is_cut_to_fit`), a
  retry naming another artifact (`a_submit_identity_conflicts_with_changed_bytes_or_a_creation_request`),
  turns the owner did not start (`agent_tools_relay_create_send_replay_and_refuse_a_foreign_target`),
  and the frame figure (`largest_message_syntax_is_what_the_frame_figure_adds_to_its_content`,
  `an_ask_measured_before_it_is_resolved_is_measured_at_its_largest_resolution`).
- ARTIFACT-012's send check beyond its story: an unknown thread, a thread of
  another artifact, and a retry after the thread went
  (`a_send_from_a_comment_thread_is_refused_unless_the_store_holds_it`).
- ARTIFACT-017 beyond its story: order, open thread counts, the cursor and a
  bad cursor (`an_agent_lists_the_chats_artifacts_newest_first_with_their_open_threads`).
- ARTIFACT-018 beyond its story: the cause on the saved version, an unknown
  thread refused with nothing recorded, a resolved thread still taking an
  edit, and an edit naming no thread having no cause
  (`an_edit_for_a_comment_thread_records_the_thread_while_the_store_holds_it`);
  the cause round-trips through the stored records
  (`a_replacement_its_request_and_its_comment_round_trip_through_the_semantic_stream`).
- ARTIFACT-018's "Edited" rows: the desktop reads each version's thread from
  `artifacts.listVersions` (`artifacts-gateway.test.ts`).
- ARTIFACT-012's `@` name: `artifact-comments.test.ts`.
- ARTIFACT-020 beyond its story: working while any ask runs, "No reply" for
  the newest ended ask, any attempt's reply counting, the person's own reply
  not counting, and other artifacts' asks ignored
  (`model/artifact-thread-asks.test.ts`).
