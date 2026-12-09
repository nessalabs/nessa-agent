# Covers stay opaque across motion changes and folds

## User intent

Nothing drawn over the desktop window lets what it hides show through on any
frame. Switching Settings › Appearance › Motion between Reduced, Full, and
System keeps Settings opaque and replays no entrance animation on elements
already on screen. Folding and unfolding the sidebar with `⌘B` while the Agents
overview is open keeps what the overview covers behind it on every frame.

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner.
- Frame sampling uses `requestAnimationFrame` to inspect `[data-cover]` opacity
  and `[data-under-cover]` `[data-flip-id]` bounds on every painted frame.

## Requirements

- **COVER-001**: Switching Motion across Reduced, Full, Reduced, System, and Full keeps Settings opaque on every frame with no replayed entrances and restores the prior preference; folding and unfolding the sidebar under the Agents overview keeps covered regions hidden on every frame and Escape leaves the overview.
  Required scenarios: covers-opaque-across-motion-and-fold

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/window-covers.ts` on a
  local world with the Chromium window. It replaces the stress step
  `seeThrough`.

## Verification

- `verification/eval/desktop/stories/window-covers.ts`
