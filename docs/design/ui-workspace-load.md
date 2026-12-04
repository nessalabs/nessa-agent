# UI workspace load (#590)

Status: investigation, a seeded builder, and an opt-in browser measurement
(`verification/desktop/scripts/workspace-load.mjs`, #595). That script is not
part of `run-all`. It does not call `conversation.list`. Frame numbers from a
run live on the pull request that recorded them. This document does not change
the frame budget, the list bound, or the scope of #370 or #583.

The builder is `seededWorkspace` in
`src/desktop/workspace/adapters/in-memory/seeded-workspace.ts`. The sample boot
is unchanged. A browser page whose query names a seeded run
(`seededWorkspaceSpec`) boots that builder through `src/desktop/seeded-window.ts`.
Nothing in this change writes a fixture file.

## Focus frame lifetime (#730)

`workspace/adapters/dom/focus.ts` owns the workspace store subscription's
queued focus settlement and the current target search for one mounted effect.
Cleanup retires the effect before cancelling its frames and stopping its search.
A later delivery from that retired effect cannot start another search. Settlement
keeps its existing ordering; it does not coalesce pane movement or choose another
focus destination. The mounted effect still defers to dialogs and deliberate
focus taken during target search.

| State | Event ordering | Required observation |
| --- | --- | --- |
| Pane movement settlement queued | Cleanup before its first frame | No pending settlement/search and no later caret move. |
| Window widget settlement queued | Cleanup before its first frame | No pending settlement/search and no later caret move. |
| Return from overview queued | Cleanup before its first frame | Both deferred stages are retired; no search starts. |
| Return's first frame delivered | Cleanup before its second frame | The nested frame is retired; no search starts. |
| Effect retired | A previously queued callback is delivered despite cancellation | It creates neither a nested frame nor a target search. |
| Previous effect queued work | Replace its store/scope, then deliver old work | Old work is inert; the current owner still settles its own pane movement. |
| Effect mounted | Pane movement or window widget opening | First settlement frame starts target search; target paints before the caret lands. |
| Effect mounted | Return from overview | Two settlement frames precede target search; the overview leave's own frame does not search the panes. |
| Mounted search waiting to land | Person focuses a list or dialog | That focus remains the person's. |
| Browser layout owner replaced while pane movement is queued | Replace the workspace layout, then deliver retired callbacks | Retired callbacks enqueue zero new work; current layout's focus remains usable. |
| Mounted sliver already moving | Replace its store with one focused elsewhere | Before paint the replacement reflects its own focus; its later focus change still waits for its requested frame. |
| Pane focus or sliver owner replaced while its paint is queued | Replace the store or layout with the same pane key, then deliver the cancelled paint | The replacement's focus and sliver are unchanged; its own later focus change still applies. `pane-focus-mark.test.tsx` covers both replacements. |

## Sidebar action during a fold

The pane arrangement may keep the sidebar's space until its new boxes paint.
That hold does not keep the sidebar's action painted: a closed sidebar's bar
hides immediately, including while a previously started slide is still running.
`chrome.test.ts` checks the actual stylesheet cascade; `drag.mjs`'s
`command-mid-drag` checks the painted reserved corner throughout Cmd+W.

| State | Event ordering | Required observation |
| --- | --- | --- |
| Open sidebar | A pane closes during a drag; sidebar closes while spare space is held | The sidebar may remain painted, but its bar, New Session button and icon are hidden immediately. |
| Closed sidebar, space held | The hold ends while the slide continues | The bar remains hidden; no action crosses the reserved corner. |
| Closed sidebar | Person reveals the edge peek | The existing reveal delay governs the bar; the fold rule does not suppress the peek. |
| Closed sidebar | Sidebar opens again | The open bar remains available after its existing reveal ordering. |

## What load coverage exists

| Check | What it drives | Scale | Evidence |
| --- | --- | --- | --- |
| `verification/desktop/scripts/perf-budget.mjs` | Production desktop, sample workspace, calibrated 4× CPU. Chromium only: CDP throttling and Long Animation Frames. The interactions and the 50 ms unrounded-frame bound are the performance section of `verification/desktop/CHECKLIST.md`. | The sample index: 10 sessions in `starredSamples` and 18 in `labsSamples`. | Script JSON on stdout. #370 and #583 quote drag rows from their own runs. |
| `verification/desktop/scripts/message-sync.mjs` | Production desktop delivery of a gateway frame's text (#532, #702). Included in `run-all`. Chromium is throttled; WebKit is measured without that throttle. | 30 active samples and 15 with the list's and another conversation's frames held, per row, not a large catalogue. | `docs/reviews/startup-latency.md` and `verification/desktop/evidence/message-sync/`. |
| `verification/desktop/scripts/run-all.mjs` | Functional browser checks plus `perf-budget`. Several checks start a disposable gateway (`gateway-window.mjs`, `scripted-scenarios.mjs`, `scripted-e2e.mjs`). | One conversation or a short scripted scenario. | Each check's JSON. |
| `verification/desktop/scripts/workspace-load.mjs` | Production preview of a seeded in-memory workspace. Chromium frames use the same 50 ms budget, calibration, and 4× throttle as `perf-budget.mjs`. WebKit runs the journeys without that throttle. Opt-in: not in `run-all`. | The dry run: seed 590, 10,000 sessions, one long transcript. Pass is the rendered count on the overview after Show All, the columns session list, and the sidebar after Show all. | Script JSON. Screenshots under `verification/desktop/evidence/workspace-load/`. |
| `verification/desktop/scripts/alpha-perf.mjs` | Production preview. Cold and warm startup on the sample workspace, panes filled to `paneLimits.maxPanes`, and one seeded long transcript. Chromium adds CDP heap, long tasks, and Long Animation Frames. Opt-in: not in `run-all`. `--with-gateway` seeds a scripted gateway with `paneLimits.maxPanes` conversations and one four-turn transcript, then times cold and warm startup from the long conversation's session row, fills the pane cap, and scrolls that transcript. An incomplete `conversation.list` is refused before a page opens. | Sample index for the fixture startup and panes. Fixture transcript: seed 590, 24 sessions, one transcript of 24 messages, 4,000 ASCII characters. Gateway stress: four conversations, four 4,000-character user messages on the newest, each answered with the scenario's text, list complete. The scroll waits until those replies are on the page. Not 10,000. Does not time `conversation.observe`. | Script JSON. Screenshots under `verification/desktop/evidence/alpha-perf/`. |
| `inMemorySource` | The `WorkspaceSource` port with the sample index, used by verification and previews. | The sample index above. | `src/desktop/workspace/adapters/in-memory/in-memory-source.test.ts`. |
| Gateway unit tests | `conversation.list` at `MAX_LISTED_CONVERSATIONS`. `conversation.observe` pages the catalogue at `MAX_CATALOGUE_ENTRIES` until the stored count equals the observed count. | Above 500, one catalogue page past the rows the list dropped. Not a 10,000-row browser run. | `observing_every_stored_summary_opens_nothing` in `crates/nessa-conversation/tests/conversation/listing.rs`. |

`workspace-load.mjs` is the seeded measurement. It is not a gateway run. `message-sync` is a delivery-timing check. A passing frame budget on the sample workspace is not a large-workspace result.

GitHub workflows in this repository set `node-version: 24`. Desktop evidence on #583 records Node 26.8.1 for that run. A load run has to print `process.version`, the browser, and the UI revision it actually used. `workspace-load.mjs` prints those for the run that executed it.

## How the desktop observes every owned summary

The workspace gateway source follows one `conversation.subscribeList` subscription ([record subscriptions](record-subscriptions.md)); each `conversation.listed` frame is what `conversation.list` returns. It does not call `conversation.catalogueManifest`. When a frame is incomplete, the list's turn walks `conversation.observe` until the pass finishes or a page cannot resume. The gateway sends an incomplete frame again when the owner's catalogue changed though the rows it carries did not, because a row it left out may have gone, and only a walk sees that ([record subscriptions](record-subscriptions.md), rows L5 and D18). [ADR 596](../adr/done/596-observe-every-owned-conversation.md).

```mermaid
sequenceDiagram
    participant UI as Desktop gateway source
    participant List as conversation.subscribeList
    participant Observe as conversation.observe
    participant View as conversation.subscribe
    UI->>List: one list subscription
    List-->>UI: a listed frame whenever the list changes: at most 500 rows and complete
    alt complete is true
        UI->>UI: drop sessions the list no longer names
    else complete is false
        loop until the pass finishes or a page cannot resume
            UI->>Observe: cursor, absent on the first page
            Observe-->>UI: one catalogue page, complete, optional cursor
        end
        alt the pass finished
            UI->>UI: membership is the observe rows
        else a page cannot resume
            UI->>UI: keep sessions the pages left out
        end
    end
    UI->>View: the conversations the window opened, at most 8
    View-->>UI: a bounded replacement view whenever it changes
```

| State | Event | Next | What the index may remove |
| --- | --- | --- | --- |
| Listing | A list frame with `complete: true` | Applied | Sessions the list does not name |
| Listing | A list frame with `complete: false` | Observing, no cursor | Nothing yet |
| Observing | Page `complete: true` | Applied | Sessions the observe rows do not name. The list is not membership |
| Observing | Page `complete: false` and a cursor strictly later in the same incarnation and boundary | Observing, that cursor | Nothing yet. Rows from the page are kept |
| Observing | Page `complete: false` and no cursor, or a cursor that does not advance | Applied incomplete | Nothing. Rows already seen stay |
| Any | The list subscription was let go | The walk ends | Nothing |
| Observing | A page refused, or the walk's budget ran out | Unapplied, a gap; the frame is walked again on the retry clock, or at once by the next index, unless a newer frame walks first | Nothing. The rows the frame named still apply |

The gateway answers one observe request with this machine. The room is owned by that request alone and starts at `MAX_CATALOGUE_ENTRIES`. A page asked with less room is a prefix of the page asked with more, and its cursor resumes right after the descriptors it walked.

| State | Event | Next |
| --- | --- | --- |
| Asking(room) | Every row of the page fits one frame (`MAX_PAYLOAD_BYTES`) | Sent |
| Asking(room) | Only `fit` rows fit, and room > 1 | Asking(min(max(fit, 1), room − 1)) |
| Asking(1) | The one row does not fit | Sent as `complete: false` with no rows and no cursor: the walk above ends Applied incomplete |

Room falls on every ask, so a request asks at most its first room's number of times, even when rows change size between asks. Before this, an observe page was bounded in rows only: a page of long rows was over one frame, the gateway closed the socket rather than send it, and the window reconnected and walked into the same page again. `rows_within_frame` in `crates/nessa-gateway/src/product/conversation.rs` is the one place a list and an observe page are fitted to a frame. The machine is checked by `wire_observe_room` (every transition, and every catalogue of up to five rows of three sizes walked to the end in frames that fit, with the real encoding), `a_page_asked_with_less_room_resumes_where_it_stopped` in the store, and the `wideIndex` conversation stress step.

Creation revisions compare as integers, so a cursor of `"10"` is after `"9"`. One `within()` budget covers every observe page of a walk. Before each page the walk also asks whether its list subscription is still the current one; a listener who has left is not asked another page (`a listener who leaves during an observe walk is asked no further page`). A stored row that cannot be read back makes that observe page unfinished and nameless as a cursor, so the index keeps the list and does not drop the rows the page left out (`an_unreadable_summary_leaves_the_page_unfinished_and_keeps_the_others`). A list frame has no second page. An incomplete list of 500, with an observe pass that does not finish, is not a 10,000-chat success.

## Verification sampling order

These rows order browser input and measurement; they add no product state or
dispatch policy. Existing published readiness and shared waits are the owners.

| State | Event | Measurement or next action | Enforcer |
| --- | --- | --- | --- |
| A pane command has committed its model change but its arrangement or caret is still pending | The fixture observes the command | Within the existing 3-second settlement budget require the expected pane membership and destination, its mark and its composer caret, with finite motion finished. An old pane/old caret match cannot complete an added-pane command. | `pane-settlement.mjs`; actual-shell ordering probe and delayed/wrong-target/stalled controls |
| A bound ordinary split was pressed | No finite animation exists before the grid draws its new arrangement | Wait for exactly one additional pane under the existing pane-count budget; timeout remains a failure even if a later read matches. | `paneCountIs`; `focus-bound-keys` |
| Pane movement queues work for several effects | The layout is replaced and all captured callbacks are delivered despite cancellation | At least one callback was queued; every captured callback was cancelled, creates zero new work, and cannot prevent the replacement's own focus. Callback count is not an ownership identity. | `requirePendingMovement`; `focus-retired-layout` |
| A reduced-motion drop has released but the grid has not painted its committed arrangement | The landing recorder is still sampling every frame | Within the existing 3-second settlement budget require the recorder's expected pane order and no finite motion. Retain every intermediate geometry and the final live-order/residue checks; a timeout remains failed even if a later sample is correct. | `recordedDropReady`; delayed, missing, wrong-order and timed-out controls |
| A control has received hover | Its finite CSS transition is still running | Wait for finite animations before reading the exact hover fill | `waitUntilSettled` in `lib/browser.mjs`; `shared-controls.mjs` identity check |
| A row query excludes focused or selected rows | Focus or layout changes after input | Read the pinned input/measurement elements; record actual pointer containment and animation state, without accepting another query result | `sampleHover` in `lib/hover-state.mjs`; `shared-controls.mjs` rows |
| A sampled row has lost the pointer or still has finite animation | Its color happens to match the expected ink | Fail the sample; keep exact color comparison and retain the settled/away measurements | `hoverFailures` and `hover-state.test.mjs` |
| Complete overview rows are mounted | The sidebar's quiet metadata still follows its post-paint publication | Wait for Agents to be its sole current page before measuring selected/quiet rows; this shares the existing two-second overview bound | `shared-controls.mjs` overview readiness; `OverviewQuietProvider` |
| The overview shell is mounted, with only a prefix of its rows | Header height, scroll room, group baseline or command row is requested | Wait for the published complete-list marker; reopening uses the same marker. Command checks report unavailable publication rather than accepting an existing prefix | `data-overview-listed` in `overview.tsx`; `responsive.mjs` and `command-order.mjs` |
| The compact drag card is visible before the recorder's next frame | Its size, pointer position or title is requested | Wait for the current recording to publish a ghost before reading that sample | `recordShapeFrames` in `lib/shape-sampler.mjs`; `compact-drag-card` in `drag.mjs` |
| The viewport has resized before the window's resize subscriber commits | The rail's fold and focus are requested | Cross the existing page-frame commit fence before sampling the rail | `useWindowWidth` in `adapters/window-width.ts`; `frames` in `lib/workspace.mjs`; `rail-fold-focus` in `columns.mjs` |
| A pane has closed beside a live inline sandbox | The message control is about to be clicked | Obtain the current frame, wait for trusted pointer entry, then click once | `pointerOnto` in `mcp-apps-gateway.mjs`, shared with its release check |
| The message click returned | The fixture output is still empty | Report missing input before waiting for a gateway review; do not claim an Allow occurred | `mcp-apps-gateway.mjs` message check; fixture's synchronous pending output |
| The fixture observed the message input | Its review is published and Allow is actually clicked | Keep review origin, exact choice, transcript and acknowledgment assertions | `mcp-apps-gateway.mjs` message check |

## Gateway bounds that a 10,000-chat run has to respect

Numbers below are the owners' published values. This change does not alter them.

| Bound | Value | Owner | What it means here |
| --- | --- | --- | --- |
| Listed conversations | 500 | `MAX_LISTED_CONVERSATIONS` in `crates/nessa-conversation/src/application/service.rs`. Wire `ConversationListResult.conversations.maxItems` is 500. `complete` is false when the bound left rows out. | One list still cannot carry 10,000 summaries. The index walks `conversation.observe` when `complete` is false. |
| Catalogue page | 256 entries | `MAX_CATALOGUE_ENTRIES` in sync-engine `f2a05ef24fcff66df9d55e508539cec718e2d805` (`src/replication/catalogue/domain.rs`). Nessa consumes that constant; it does not restate it. Wire `ConversationObserveResult.conversations.maxItems` is that constant. | `conversation.observe` returns at most one of these pages, and fewer rows when the page's rows would not fit one frame. The desktop walks the cursor. |
| Catalogue payload | 1 MiB | `MAX_CATALOGUE_PAYLOAD_BYTES` in that same sync-engine file. An oversized resolved value is `OversizedEntry` and does not advance the cursor (`docs/design/conversation-catalogue.md`). | One summary is far under this. This investigation did not time a 10,000-entry walk. Resolve is one descriptor at a time, so a full walk is one resolve per conversation plus the manifest pages. |
| Live conversation slots | 32 | `ConversationLimits::default.max_conversations` in `service.rs`. `create` and `read` take a slot (`read` calls `resolve`). When `close` succeeds, `release_live_slot` removes that slot. A close that fails leaves it. | Opening every chat and leaving it open stops at this cap. Listing does not open providers (`list` documents that). This investigation did not open a 33rd conversation or cycle create and close. |
| User message | 8192 UTF-8 bytes | `ConversationLimits::default.max_input_bytes`, `conversation.send` `x-utf8MaxBytes`, projection `MAX_TEXT`. | A longer "very long message" cannot be submitted on this seam. |
| Displayed messages | 24 | `MAX_MESSAGES` in `crates/nessa-protocol/src/conversation/projection.rs`. | The wire schema's `messages.maxItems` of 128 is a coarser ceiling. The projection is the display bound. |
| Displayed view | 60,000 bytes | `MAX_VIEW_BYTES` in that projection. `docs/design/transcript-fold.md` describes the same window: recent 24 message records, then the byte budget. | The desktop transcript renders the subscription's bounded view and says when that view left history out or has not confirmed it. It does not fold the committed record journal. |
| Record page | 16 records, 65546 payload bytes, 131072 response bytes | `MAX_RECORD_PAGE_RECORDS`, `MAX_RECORD_PAGE_PAYLOAD_BYTES`, `MAX_RECORD_RESPONSE_BYTES` in `crates/nessa-protocol/src/product/generated.rs`. | History can be paged here. The open desktop transcript does not use that page as its render model. |
| Request frame | 65536 bytes | `product.max_payload_bytes` in `docs/limits.md`. | A single request past this is refused before decode. |
| Title | 48 characters | `ConversationTitle::MAX_CHARS`. | Gateway titles. The window's own cut for a first local message is `titleFrom` / `titleLength` in `src/desktop/workspace/model/transcript.ts`. Those are not the same function. |
| Preview | 512 UTF-8 bytes | `ConversationPreview::MAX_BYTES`. | Gateway list previews. |
| Unshown transcripts kept | 8 | `retention.unshownConversations`. | The source may hold every summary. The window drops conversation bodies it is not showing. |
| Overview bodies kept | 24 | `retention.overviewConversations`. | Past that, a waiting row's conversation is read when the row is chosen. |
| Sidebar branch | 3, plus on-screen and waiting rows | `branchCap` in `session-groups.ts`. | A collapsed channel is not a 10,000-row render. "Show all" is. |
| Session list and overview DOM | every id in the current filter | `SessionList` and the overview map their ids with no windowing. | 10,000 visible rows are 10,000 row elements. Virtualization is not proposed until a run measures that. |

No stored-conversation ceiling was found on `ConversationLimits` or the list query. That is not a measured insert of 10,000 rows. A conversation with no summary is left out of `conversation.list`.

## UI fixture and a disposable gateway

| | UI fixture | Disposable gateway |
| --- | --- | --- |
| Seam | `inMemorySource` accepts `{ index, transcripts }` from `seededWorkspace`. | `verification/desktop/scripts/lib/gateway-stack.mjs` starts a temporary gateway and removes its directory. Scripted turns use `scripts/mcp-test-server/scripted-agent.mjs`. No live model provider. |
| What 10,000 means | 10,000 `SessionSummary` values the index keeper (`consistentIndex`) retains, plus one transcript per id. | Not available through one `conversation.list`. `conversation.observe` can page every stored summary. A list of 500 with `complete: false`, and an observe page that does not finish, must fail a test that requires the stored count. This document does not insert 10,000 gateway rows. |
| Titles | `titleFrom` of the opening sentence. Ids look like `load-00000`. They are not conversation UUIDs. | `ConversationTitle::new` / `for_message`. UUID conversation ids. |
| Previews and approvals | The preview is the last text part of the last message, with no call to `ConversationPreview`. A one-message session previews its opening sentence. A long transcript previews its long plain part, including lengths past 512 bytes. A waiting session uses `sampleApprovalOptions`, which includes `always`. | Preview owner is `ConversationPreview`. A gateway review does not offer `always`. |
| Long text | One plain-text part, plus a part that contains `**backup**` and `` `export.ts` ``, plus a `code` part. The plain part's length is whatever the spec asked, including lengths `conversation.send` would refuse. | A submitted message stops at 8192 UTF-8 bytes. The open view stops at 24 messages and 60,000 bytes. |
| What a measurement separates | Render and interaction cost of this process's data. | Transport, metadata, projection, and the live slot. Those costs are absent from the fixture. |

The same sentences can be fed to both seams only after each seam's owner has accepted them. Reusing a fixture string that `ConversationTitle::new` would reject is not a gateway dataset. Reusing a 10,000-id index that `conversation.list` truncated is not a successful gateway test.

```mermaid
sequenceDiagram
    participant Gen as seededWorkspace
    participant Mem as inMemorySource
    participant UI as Desktop window
    participant GW as Disposable gateway
    Note over Gen,UI: Seeded page, workspace-load.mjs, no conversation.list
    Gen->>Mem: index and transcripts for one seed
    Mem->>UI: WorkspaceSource, no conversation.list
    Note over GW,UI: Proposed, not implemented
    Gen->>GW: create, one short message, close, repeat
    GW-->>UI: pages until every summary is observed
    UI->>UI: fail if the observed count is short of the seed
```

## The seeded builder

`seededWorkspace(spec)` builds during the call. The spec carries `seed` (uint32), `now`, `sessions`, `longTranscripts`, `messages`, and `messageCharacters`. A spec that is not a whole run throws `SeededWorkspaceRefusal` with the field name: `seed`, `now`, `sessions`, `longTranscripts`, `messages`, `messageCharacters`, or `catalogue` when `defaultComposerModel` has nothing to return. `now` has to be a time `Date` can format, and so does every stored `updatedAt`, `startedAt`, and message time after the session index and the message span are subtracted. `1e20` is refused as `now`.

The draw is mulberry32. The same spec returns the same titles, previews, and the long transcript. A status draw uses that uint32's residue modulo 10: 0 is `needs-you`, 1 and 2 are `running`, and 3 through 9 are `idle`. Sessions spread across four channels (`load-desktop`, `load-release`, `load-reading`, `load-home`) by index, so 10,000 sessions are 2,500 in the largest channel.

Each session stores one opening message. The title is `titleFrom` of that message. A cut title gains an ellipsis. Those strings were not passed to `ConversationTitle::new`. The preview is the last text part of the last message (`SessionSummary.preview`, the last thing said). The first `longTranscripts` sessions are the long transcripts, and a long transcript has at least two messages: `messages: 1` with `longTranscripts > 0` is refused as `messages`. Those sessions store `messages` messages. Times run back from that session's `updatedAt`: the last message is at `updatedAt`, and each earlier message is one minute before the next. `updatedAt` is `now` minus the session index in minutes, so a message is not later than `now`. `startedAt` is one hour before `updatedAt`, or the first message's time when the transcript reaches further back than that hour. The last message's last text part has `messageCharacters` JavaScript characters of the ASCII sentence `The transcript line stays on the page. ` repeated and cut. `messageCharacters` above 1,048,576 is refused as `messageCharacters` before that string is built. That ceiling is this builder's allocation bound. It is not the 8192-byte send bound, and 9,000 is still stored. For that sentence, the character length equals the UTF-8 byte length. The report's `longPlainTextCharacters` and `longTranscriptUtf8Bytes` are measured from the stored parts, not copied from the request. `longTranscriptUtf8Bytes` sums text, code, list items, step label, and step detail. The dry run's parts have no list items.

The dry run is `src/desktop/workspace/adapters/in-memory/seeded-workspace.test.ts`. It asks for 10,000 sessions, one long transcript of 8 messages, and a 4,000-character ASCII plain part. That part is under the 8192-byte send bound and was not submitted to a gateway. A separate case stores a 9,000-character part, so the builder is not clipping to that bound. The 10,000-session case checks `consistentIndex` kept every session, a transcript for each kept id, titles equal `titleFrom`, a second call matches, the in-memory source's `index` and `transcript` return those counts, and the report's sizes match a recount of the stored strings. It does not write a file and it does not start a browser.

That test proves the UI seam can hold the dataset. It does not prove a frame time, a DOM size, or a gateway round trip.

## Journeys

`workspace-load.mjs` generates with an explicit seed at the start and records the seed, `seeded-workspace`, the git commit, counts, byte sizes, `process.version`, the browser, and the UI revision (`import.meta.url` on the seeded page). It does not check in the dataset and it does not start a gateway. The gateway half of the diagram above — inserting 10,000 conversations and timing that walk — is still not this measurement. The index walk itself is the observe pass in [How the desktop observes every owned summary](#how-the-desktop-observes-every-owned-summary).

| Journey | Surface that can show the count | Notes |
| --- | --- | --- |
| Initial load | Agents overview, which lists every filtered id. One channel's session list lists that channel. Sidebar "Show all" lists the channel. The collapsed branch does not. | Pass only when the rendered count equals the generated count for that surface. |
| Search and filter | Session list query and overview filter. | The query is the list's own state. |
| Scroll | The list or overview that actually mounted the rows. | |
| Open and switch | One session, then another. | On a gateway, do not leave more than the live slot cap open. |
| Type and send | The open long transcript. | Fixture send stays in `inMemorySource`. Gateway send stays within 8192 bytes. |
| Streaming | In-memory scripted reply, or the scripted agent. | No live model provider. |
| Split and drag | Existing pane gestures. | Frame budget stays the published 50 ms. Chromium supplies the calibrated frames. WebKit functional checks do not borrow that CPU throttle. |
| Close and reopen | The same session. | |
| Repeat navigation | Open and leave sessions. | Record retained DOM and, where the browser exposes it, heap. `performance.memory` is not a WebKit result. |

Metrics, each tied to the journey that produced it: time until the expected row count is in the document, interaction latency, frame maximum, median, and over-budget Long Animation Frame attribution on Chromium, DOM element count, and on a gateway run the list's `complete` flag, the row count, and the response timing. A gateway run also records whether `conversation.read` returned `truncated`.

Production preview, both layouts the frame budget already uses, Chromium and WebKit. The frame numbers that cite the 50 ms bound come from Chromium at 4× after calibration, the same rule as `perf-budget.mjs`. WebKit runs the functional journeys and is reported without that throttle.

## Gaps

- The seeded browser measurement is `workspace-load.mjs`. A recorded run's frame numbers are on the pull request that executed it. They are not copied here.
- Startup, a full pane cap, and the 24-message transcript on the sample workspace are `alpha-perf.mjs`. `--with-gateway` is the same three measurements against a scripted gateway whose list is complete. A recorded run's numbers are on the pull request that executed it. They are not copied here.
- No insert of 10,000 gateway conversations, and no timed catalogue walk. `conversation.observe` can page every stored summary (#607). That is not a rendered 10,000-row run. `alpha-perf.mjs` does not time that walk.
- The desktop cannot observe 10,000 summaries through one `conversation.list`. The index walks `conversation.observe` when `complete` is false.
- A UI transcript longer than 24 messages or 8192-byte parts is a renderer fixture. It is not what `conversation.read` returns.
- List and transcript virtualization are unmeasured. They are not proposed as the fix.
- Native WKWebView is not this investigation.

## Follow-up slices

Filed separately from #590. They do not change #370 or #583.

- #595 measures the desktop UI on the seeded workspace. `workspace-load.mjs` stays opt-in, outside the default `run-all` time. Pass means the rendered count matches the generated count on the surface under test. Performance findings from a run are further issues. The run is not a gateway 10,000-chat test.
- #596 is the observe pass above. The proof is a stored count above 500 where the observed count equals the stored count, and a truncated page does not. It does not raise `MAX_LISTED_CONVERSATIONS`. Listing and observing open no provider. The live slot cap still bounds how many conversations are open at once. A 10,000-row browser run remains out of this slice.
