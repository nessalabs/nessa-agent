# Agent window-control tools and audit trail

## User intent

An agent arranges the desktop window through `nessa-agents` tools
(`arrange_window`, `open_thread`, `show_panel_tab`, `focus_pane`,
`close_pane`): folding and unfolding the sidebar and right panel, opening a
second chat beside, reporting `changed: false` on repeated state, switching to
Agents overview and back, refusing missing panel tabs (`tab_not_found`),
focusing and closing a pane, refusing a second close (`not_on_screen`), and
recording every destructive pane close request and outcome in the
window-control audit log.

Sources, each quoted where a rule below rests on it:

- [Open, split, resize, and close panes](../../../docs/state/services/desktop/workspace/open-split-resize-and-close-panes.md):
  pane layout changes requested by tools follow the workspace's pane rules and
  report applied or refused outcomes.
- Tracking issue `#1974` (`#2045`, replacing the `control` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent and `records.read` reading `audit.window-control`.

## Requirements

- **WINCTRL-001**: Agent window-control tools fold/unfold sidebar and panel, open and close panes beside, switch Agents overview, refuse missing tabs (`tab_not_found`) and already-closed panes (`not_on_screen`), and record destructive `close_pane` requests and outcomes in the window-control audit log.
  Required scenarios: agent-window-control-and-audit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/window-control.ts` on a
  local world with the Chromium window, mock Codex, and `auditRecords`. It
  replaces the stress step `control`.

## Verification

- `verification/eval/desktop/stories/window-control.ts`
