# UI performance and runtime stability fixes

## User intent

Keep desktop and panel UI interactions responsive and error-free: switching
sessions in the desktop transcript should not leak entrance-tracking state or
falsely animate loaded messages, ambient lighting should paint directly on
canvas without DOM layout probes or synchronous PNG data-URL encoding, the
browser page script should not run continuous 60fps `elementsFromPoint` loops
on active SPAs, streaming panel transcripts should not re-parse historical tool
JSON on every chunk, non-streaming prose and context providers should avoid
needless work, and preview pages should render without runtime crashes,
serialization errors, or mobile horizontal overflow.

## Requirements

- **UIPERF-001**: Switching `sessionId` in the desktop `Transcript` resets `shownBefore`, `stayPut`, and `arrived` before seeding the new session so previous session message IDs are not retained and loaded messages of the target session do not animate as fresh arrivals.
  Required scenarios: session-switch-resets-entrance-tracking
- **UIPERF-002**: `DesktopAmbient` computes the `70vmax` circle size directly without DOM probe elements, paints directly onto `<canvas>` elements without calling `canvas.toDataURL`, and coalesces `ResizeObserver` notifications into animation frames.
  Required scenarios: no-dom-probe-no-data-url-raf-resize
- **UIPERF-003**: `browser-page.js` stops after a single unchanged frame on unrelated subtree mutations and throttles sustained SPA DOM churn to a bounded cooldown with a trailing check, while preserving immediate `repainted` notifications for genuine top-edge changes and explicit events.
  Required scenarios: mutation-churn-throttled-with-trailing-check
- **UIPERF-004**: `agentTranscript` caches parsed tool JSON payloads and per-turn event conversion via `WeakMap` so streaming chunks into an active turn do not re-parse historical tool payloads while still reflecting changed tool inputs or structured outputs.
  Required scenarios: streaming-reuses-historical-tool-parse
- **UIPERF-005**: Preview entrypoints use `sessionId` on `ConversationSummary` rows (`messages-preview.tsx`), constrain panel cards responsively for 390px mobile viewports (`transcript-preview.tsx`), and prepend Redux `listenerMiddleware` (`shares/fixture/preview.tsx`, `issues/fixture/preview.tsx`) so `DecisionAnswersProvider` listener registration does not emit non-serializable action errors.
  Required scenarios: preview-fixtures-valid-and-responsive
- **UIPERF-006**: `AgentProse` skips `useMessageStreamText` pacing work for non-streaming messages and memoizes `withNamesOutOfMaths`, while `McpServersProvider`, `GithubProvider`, and `GithubFeedProvider` memoize their context values.
  Required scenarios: non-streaming-prose-skips-pacer-and-context-memoized

## Plan

- [x] `unit` Reset `shownBefore`, `stayPut`, and `arrived` on `sessionId` change in `src/desktop/workspace/ui/transcript/transcript.tsx` with regression coverage in `src/desktop/workspace/ui/transcript/transcript.test.tsx`.
- [x] `unit` Paint `DesktopAmbient` directly onto `<canvas>` elements using `ambientCirclePx()` and rAF-coalesced `ResizeObserver` in `src/desktop/ui/ambient-light.tsx` with regression coverage in `src/desktop/ui/ambient-light.test.tsx`.
- [x] `unit` Throttle unrelated `MutationObserver` loops with a trailing check in `src-tauri/src/browser-page.js` with regression coverage in `src/desktop/browser/browser-page-script.test.ts`.
- [x] `unit` Memoize tool `JSON.parse` and per-turn event lists with `WeakMap`s in `src/conversation/adapters/agent-stream/transcript.ts` with regression coverage in `src/conversation/adapters/agent-stream/transcript.test.ts`.
- [x] `unit` Fix `messages-preview.tsx`, `transcript-preview.tsx`, `shares/fixture/preview.tsx`, and `issues/fixture/preview.tsx`, plus `AgentProse` and context provider memoization, with regression tests.

## Adversarial review

- **Session switch while loading**: If `sessionId` changes while the next session's transcript is still `undefined`, `stayPut.current` must stay `null` until the new transcript loads so the first loaded snapshot seeds `stayPut` cleanly without leaking IDs from the previous session.
- **In-place mutation of tool objects**: Caching tool `JSON.parse` results by object identity alone could return stale values if a caller mutates `tool.input` or `tool.structuredContent` in place. Comparing the cached raw strings against the current properties prevents stale reads while keeping `WeakMap` GC safety.
- **Mutation during cooldown**: Suppressing mutations during cooldown without a trailing check could miss a modal or fixed header added 50 ms after an unrelated mutation. Recording `mutationPending` and running one trailing check when the cooldown expires guarantees bounded latency without 60fps hit-testing.
- **Resize storm and backing-store churn**: Reassigning `canvas.width` on every frame reallocates the canvas bitmap even when the texture size has not changed. Assigning dimensions only when changed and coalescing `ResizeObserver` callbacks through `schedule()` avoids both layout probes and redundant allocations.
