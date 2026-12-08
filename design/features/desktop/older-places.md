# What a gateway does with chats an older build placed

## User intent

A person upgrades Nessa and every chat they had is still listed. A chat that
ran on this computer keeps running. A chat an older build placed on another
computer, which no build runs any more, stays readable with its history, and
a new message to it is refused rather than lost or run somewhere else.

Sources, each quoted where a rule below rests on it:

- [ADR 1417, gateways everywhere](../../../docs/adr/todo/1417-gateways-everywhere.md):
  "`Place` holds only here"; "a conversation an older build placed elsewhere
  is refused `environment_not_configured` with its history readable".

## Observations and assumptions

- An older build kept a chat that ran here as `places/<id>.json`
  `{schemaVersion: 1, placed: "here"}`, and a chat on a paired worker as
  `placements/<id>.json` naming `peer:<id>`. The story writes those files
  while the gateway is stopped, then starts it again.
- The old stress step `upgrade` also had the window reconnect after the
  restart and send a message. That is not about older place records: a
  window that survives a gateway restart is the stress step `restart`'s
  check, which area turns (A1) moves to eval/turns. PLACE-001 reads the
  place records through the client only.

## Requirements

- **PLACE-001**: A gateway started on an older build's place records lists every chat it listed before; a chat placed here still runs, and a chat placed on another computer keeps its history and refuses a new message `environment_not_configured` without changing it.
  Required scenarios: older-places-kept

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/upgrade-older-places.ts`
  on a local world with a mock Codex. It replaces the stress step `upgrade`.

## Verification

- `verification/eval/desktop/stories/upgrade-older-places.ts`
