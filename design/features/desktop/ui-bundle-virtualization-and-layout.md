# Desktop startup bundle, large-workspace virtualization, and layout fixes

## User intent

Keep the desktop window fast to start, responsive with thousands of chats, and
free of hidden horizontal overflow or stale focus frames: desktop startup should
not eagerly bundle two markdown engines, the model picker's open popover/slider,
or the dictation runtime before a person opens or presses them; large workspaces
should virtualize `SessionList` and `AgentsOverview` instead of mounting every
row or stepping one row per animation frame; and a closed right panel should not
expand `.workspace` horizontal scroll width.

## Requirements

- **UIBUNDLE-001**: `src/conversation/ui/agent-markdown.tsx` exports only `ReplyMarkdown`-backed `AgentMarkdown`, `agentMarkdownElements`, and `agentDocumentImage`, while `AgentMessageMarkdown` (`react-markdown`) and `agentFileRenderers` (`FilePreviewMarkdown`) live in separate modules so `desktop.html` startup JS does not eagerly bundle `MessageMarkdown`.
  Required scenarios: desktop-markdown-decoupled-from-message-markdown
- **UIBUNDLE-002**: `ComposerModelPicker` and `CatalogueModelPicker` render a lightweight closed trigger button at startup and lazy-load `@nessa-ui/react/model-level-picker` on first interaction or controlled `open`, preserving trigger accessibility, labels, fast-mode indicator, and full popover/slider behavior once opened.
  Required scenarios: model-picker-lazy-loads-popover-on-open
- **UIBUNDLE-003**: Desktop dictation (`lazyDictation` in `src/desktop/dictation/adapters/lazy-dictation.ts`, wired in `src/desktop/main.tsx`) stays idle at startup and dynamically imports `DictationController`, `hostSpeech`, and `dictationMicrophone` on first `press()`, forwarding subscriptions, shown sessions, and failure notices cleanly.
  Required scenarios: dictation-lazy-loads-on-first-press
- **UIVIRT-001**: `SessionList` virtualizes its rows so a large channel renders a bounded slice of DOM nodes instead of all rows at once, while preserving group headers, coordinator start row, terminal rows, search filtering, and keyboard navigation (`ArrowDown`, `ArrowUp`, `Home`, `End`).
  Required scenarios: session-list-virtualizes-large-channel
- **UIVIRT-002**: `AgentsOverview` removes the `rowsPerOpenFrame = 1` `requestAnimationFrame(() => flushSync(...))` progressive mount loop and virtualizes its rows with `VirtualStack` so thousands of sessions mount immediately in bounded DOM nodes while preserving `data-overview-listed`, group headings, keyboard navigation, selection, and peek behavior.
  Required scenarios: overview-virtualizes-without-one-row-per-frame-loop
- **UILAYOUT-001**: Closed `WorkspacePanel` parks via `useParkedAfterSlide` (`data-parked`) and collapses off-screen horizontal displacement once closed so `.workspace` does not carry `+376 px` horizontal overflow while preserving open/close transitions and focus return.
  Required scenarios: closed-right-panel-parks-without-overflow
- **UILAYOUT-002**: `ProjectTabStrip` cancels any pending post-close focus `requestAnimationFrame` on unmount or subsequent close so a retired frame never moves focus.
  Required scenarios: tab-strip-cancels-pending-focus-frame
- **UIBUNDLE-004**: `nessa-ui-revision` tracks the merged `nessa_ui` commit with `document-editor` CSS loaded lazily on document surfaces, and `pnpm build && pnpm bundle:check` passes.
  Required scenarios: nessa-ui-revision-bumped-and-bundle-budget-green

## Plan

- [ ] `unit` Split `AgentMessageMarkdown` and `agentFileRenderers` out of `src/conversation/ui/agent-markdown.tsx` into separate modules.
- [ ] `unit` Lazy-load `@nessa-ui/react/model-level-picker` in `src/desktop/ui/catalogue-model-picker.tsx` behind a lightweight closed trigger.
- [ ] `unit` Add `lazyDictation` adapter in `src/desktop/dictation/adapters/lazy-dictation.ts` and wire it in `src/desktop/main.tsx`.
- [ ] `unit` Virtualize `SessionList` (`src/desktop/workspace/ui/session-list/session-list.tsx`) and `AgentsOverview` (`src/desktop/workspace/ui/overview/overview.tsx`) using `VirtualStack` / `VirtualList`.
- [ ] `unit` Park closed `WorkspacePanel` (`src/desktop/workspace/ui/chrome/right-panel.tsx`, `right-panel.css`) and cancel pending focus rAF in `src/desktop/issues/ui/tab-strip.tsx`.
- [ ] `unit` Bump `nessa-ui-revision` once `nessa_ui` merges, wire lazy `document-editor` CSS, and verify `pnpm build && pnpm bundle:check`.

## Adversarial review

- **Stale dictation press/cancel race**: Calling `cancel()` or `leave()` while `lazyDictation` is still awaiting the dynamic import must abort the pending start so the microphone does not open after the user already cancelled or switched away.
- **Model picker first-click focus and controlled open**: Clicking the closed trigger must open the loaded `ModelLevelPicker` on the same interaction without requiring a second click; a controlled `open={true}` prop must trigger loading immediately; and disabled triggers must not load or open.
- **Virtualization scroll-to-focused and keyboard navigation**: Navigating with `ArrowDown`/`ArrowUp`/`Home`/`End` to a row outside the currently mounted virtual window must scroll the row into range and land focus without silently dropping keyboard movement.
- **Overview `data-overview-listed` contract**: Browser verification (`responsive.mjs`, `command-order.mjs`) waits on `data-overview-listed` and expects immediate readiness once `ready` is true; removing the `rowsPerOpenFrame = 1` loop must preserve `data-overview-listed` and initial focus landing.
- **Closed right panel transition vs parking**: Parking `WorkspacePanel` must wait for any active close slide animation via `useParkedAfterSlide` (just like `SidebarFrame`), and reopening must clear `data-parked` synchronously on the opening render.
