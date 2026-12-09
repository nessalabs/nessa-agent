# Sidebar Tasks and Places view

## User intent

The desktop window draws no side rail. Nessa's mark at the foot of the sidebar
flips the sidebar between Tasks and Places: Tasks stays mounted while hidden,
Devices is listed as the current place covering the inert workspace content,
the lit tile moves, and "nessa Studio" stays unchanged. Toggling the panel from
the titlebar or opening the Agents overview from Places returns the sidebar to
Tasks, and sending a message still works.

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent.

## Requirements

- **SIDEBAR-001**: The window draws no side rail and offers no side-rail switch in Settings; Nessa's mark flips the sidebar between Tasks and Places with Devices covering inert workspace content; toggling the panel or opening Agents overview from Places returns the sidebar to Tasks; a message sent afterward is answered.
  Required scenarios: sidebar-flips-between-tasks-and-places

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/sidebar-view.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `sidebarView`.

## Verification

- `verification/eval/desktop/stories/sidebar-view.ts`
