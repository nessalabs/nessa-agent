---
id: desktop-workspace-browser-bridge-effect
title: Run a browser effect on the approved document
kind: statechart
status: proposed
summary: The page checks the document token and performs the effect in one task.
  The host runs each request id at most once and enforces the deadline. A lost
  answer is unconfirmed, it may have happened. The gateway takes only the answer
  that carries the request id it is waiting on.
parent: desktop-workspace
sources:
  - design/features/desktop/browser.md
  - docs/state/tla/services/desktop/workspace/BrowserBridgeEffect.tla
  - crates/nessa-browser-contracts/src/caps.rs
  - src-tauri/src/preview_pane.rs
  - crates/nessa-browser-desk/src/desk.rs
  - crates/nessa-browser-desk/src/desk/effects.rs
  - src-tauri/src/preview_pane/bridge.rs
  - src/desktop/browser/browser-surface.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserBridgeEffect.tla
  config: tla/services/desktop/workspace/BrowserBridgeEffect.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-12T21:15:25.354Z
  config: tla/services/desktop/workspace/BrowserBridgeEffect.cfg
  modelDigest: 482dd4948e810ffba71ad50626510c4c4c2e7ce950c222c65e571f8d8bb5d593
  states: 813
  held:
    - TypeOK
    - EffectOnApprovedDoc
    - NoFalseRefusal
    - OkIsItsOwn
    - NoRunAfterGiveUp
  broke: []
  unchecked: []
---
# Run a browser effect on the approved document

The chart follows one approved command on one page. The model carries two
request ids, so a second command can be in flight after the first has
settled. The feature file is
[In-app browser](../../../../../design/features/desktop/browser.md).

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pending: approved for the document on the card
    Pending --> Sent: the host holds the request
    Sent --> Answered: the page checks the token and acts, or refuses, in one task
    Pending --> Unconfirmed: the deadline passes with no answer
    Sent --> Unconfirmed: the deadline passes after the host has the request
    Answered --> Idle: the gateway takes the answer that carries this request id
```

## One task in the page

The check and the effect run as one task inside the page, in an isolated
script world. The script compares the page's token with the approved one and
acts only on a match. A navigation that commits between a host-side check and
a later script is the failure the control "host checks on receipt, page runs
later" produces.

wry runs scripts in the page's own world on every OS. The isolated world is a
patch: `evaluateJavaScript:inFrame:inContentWorld:` on macOS, `world_name` on
WebKitGTK, and the DevTools protocol `Page.createIsolatedWorld` on Windows,
which has no content worlds. Until that works, `browser_act` stays off on
Windows. The model treats the check and the effect as one step. It does not
prove that the patch exists.

## The deadline and the request id

Each command carries the time it may take to start, `BRIDGE_ALLOWANCE`. The
host counts it from the moment the command arrives, checks it before it runs
anything, and gives the page what is left. The page checks it before each step.
The gateway waits longer, `BRIDGE_ANSWER_WAIT`, so nothing starts after the
agent was told "unconfirmed". A command whose sender already hung up is not
started either. The deadline is a timing assumption: the host reads a command
within a second of its being sent, and the computer's clock is not set back
while a page is busy. The model has no clock.
`Expired` is the outcome "unconfirmed", and a run after that outcome is
`lateRun`.

Each request id runs at most once. A resend gets the stored answer. A resend
after the effect landed is that answer, not a second run and not a refusal.

A lost answer (the window is gone, the connection dropped, or the page is
slow) is told to the agent as "unconfirmed, it may have happened". It is never
told as "refused". The gateway takes only the answer whose id is the request
it is waiting on.

Nothing the page holds is sent along: cookies, storage, headers and
credentials stay on the machine (BROWSER-031). Every request is audited
(BROWSER-030). The model does not carry those bytes.

## The model

`BrowserBridgeEffect.tla` checks safety over two request ids. A document
changes at most once (`MaxDoc = 1`): once the page has navigated, a later
approval is for the new document, and nothing can invalidate it again.
Deadlock checking is off.

- **EffectOnApprovedDoc.** Every effect landed on the document its request
  was approved for.
- **NoFalseRefusal.** A request whose effect landed is never reported as
  refused.
- **OkIsItsOwn.** "ok" is reported only for a request whose own effect landed.
- **NoRunAfterGiveUp.** Nothing runs after the agent was told "unconfirmed".

## Negative controls

The probes are `scripts/state-docs/probes/browser-bridge-effect.mjs`.

| Control | Rules it breaks |
| --- | --- |
| host checks on receipt, page runs later | EffectOnApprovedDoc. The receipt checks the token, and the page task no longer does |
| host ignores the deadline | NoRunAfterGiveUp |
| a resent request runs again | NoFalseRefusal. The second run is reported as refused |
| timeout told as refused | NoFalseRefusal |
| answer taken without its id | OkIsItsOwn, NoFalseRefusal |
