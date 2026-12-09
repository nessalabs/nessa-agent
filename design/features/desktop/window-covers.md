# Covers stay opaque across motion changes and folds

## User intent

Nothing drawn over the desktop window lets what it hides show through on any
frame. Switching Settings › Appearance › Motion between Reduced, Full, and
System keeps Settings opaque and replays no entrance animation on elements
already on screen. Folding and unfolding the sidebar with `⌘B` while the Agents
overview is open keeps what the overview covers behind it on every frame.

Sources, each quoted where a rule below rests on it:

- [Covers](../../../CODING_STANDARDS.md#covers):
  "Apply Covers to anything drawn over something that stays painted beneath it.
  Is it opaque from its first frame, with only its contents arriving? Does what
  it hides move with it on every motion (a fold, a resize, a panel), or is it
  left where it lands while the cover slides? Does a setting change (motion,
  theme, layout) restart an animation on what is already shown?"
- [Desktop verification checklist — Covers](../../../verification/desktop/CHECKLIST.md#covers):
  "A cover is opaque from its first frame"; "What a cover hides moves with it:
  with the Agents overview or the New channel flow up, ⌘B folds and unfolds the
  sidebar and every moving part of the covered session list and panes starts
  inside the cover on every frame."
- Tracking issue `#1974` (`#2045`).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner.
- Frame sampling uses `requestAnimationFrame` to inspect `[data-cover]` opacity
  and `[data-under-cover]` `[data-flip-id]` bounds on every painted frame.

## Requirements

- **COVER-001**: Switching Motion across Reduced, Full, Reduced, System, and Full keeps Settings opaque on every frame with no replayed entrances and restores the prior preference; opening and closing Settings (`⌘,`), and folding and unfolding the sidebar (`⌘B`) under the Agents overview, New channel flow, and Places view keep covered regions hidden on every frame.
  Required scenarios: covers-opaque-across-motion-and-fold

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/window-covers.ts` on a
  local world with the Chromium window. It replaces the stress step
  `seeThrough` and `verification/desktop/scripts/covers.mjs`.

## Verification

- `verification/eval/desktop/stories/window-covers.ts`
