---
id: desktop-gateway-entry-cloud-box
title: Find a Cloud Box that stopped answering
kind: statechart
status: implemented
summary: A lost Cloud Box connection asks the cloud where the box is. A running
  box is woken, a sleeping or ended one is left. A wake or sleep holds the entry
  until the cloud answers, and a lookup sent before one started changes nothing.
parent: desktop-workspace
sourceRevision: "440bfa355ddd6aaf7c6c18f427e9296169914fb9"
sources:
  - src/desktop/workspace/model/gateway-entry.ts
  - src/desktop/workspace/model/gateway-entry.test.ts
  - src/desktop/workspace/adapters/gateway/gateway-registry-adapter.ts
  - src/desktop/workspace/adapters/gateway/gateway-registry-adapter.test.ts
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Lost
    section: Asking where the box is
  - diagram: 0
    node: Waking
    section: A wake or sleep holds the entry
  - diagram: 0
    node: Stopping
    section: A wake or sleep holds the entry
  - diagram: 0
    node: Silent
    section: Asking where the box is
model:
  spec: tla/services/desktop/workspace/CloudBoxFind.tla
  config: tla/services/desktop/workspace/CloudBoxFind.cfg
  steps:
    Init: The entry's first mount is connecting and its box is running.
    Answer: The cloud answers a lookup, wake or sleep from the box as it is then. A
      wake or sleep changes the box even when its reply says it failed.
    Deliver: An answer reaches the reducer, in any order, exactly once. A stale
      lookup's answer changes nothing.
    Says: The current mount reports that its connection opened, is reconnecting by
      itself, or closed.
    BoxEnds: The cloud ends the box from outside, refusing or deleting it.
    PressWake: The person presses Wake.
    PressSleep: The person presses Sleep.
    PressReconnect: The person presses Reconnect, or a new address is saved.
    PressRepair: The person pairs the gateway again, or removes it and adds it back,
      which replaces the entry with a new reducer.
modelCheck:
  sourceRevision: "440bfa355ddd6aaf7c6c18f427e9296169914fb9"
  checker: tlc-1.7.4
  date: 2026-11-29T14:22:19.550Z
  config: tla/services/desktop/workspace/CloudBoxFind.cfg
  modelDigest: 4261e5205c1e7251d54acb5d9b5f5d5e4507ff5e72157415b70edac73badb9c7
  states: 313
  held:
    - TypeOK
    - AsleepMeansAsleep
    - SleepHolds
    - AutoWakesBounded
    - OneEffect
    - TwoAtMost
  broke: []
  unchecked: []
---
# Find a Cloud Box that stopped answering

This is the cloud half of [one owner for a remote gateway's status](gateway-entry.md). When a Cloud Box's connection closes or cannot open, the entry asks the gateway that made the box where it is, and acts on the answer. The person's Wake and Sleep go through the same reducer, `stepGatewayEntry` in `src/desktop/workspace/model/gateway-entry.ts`.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Connecting
    Connecting --> Connected: Connection opens
    Connected --> Connecting: Reconnecting by itself
    Connecting --> Lost: Connection fails [under the auto-wake cap] / ask where the box is
    Connected --> Lost: Connection closes [under the auto-wake cap] / ask where the box is
    Connecting --> Silent: Connection fails [cap reached]
    Connected --> Silent: Connection closes [cap reached]
    Lost --> Lost: Box unknown, or the question failed / ask again on the next failure
    WakeFailed --> Lost: Connection fails [under the cap] / ask where the box is
    Lost --> Waking: Box is running / wake it, lookups go stale
    Lost --> Asleep: Box is sleeping
    Lost --> Gone: Box was refused or deleted
    Lost --> Connected: Connection opens
    Silent --> Connected: Connection opens
    WakeFailed --> Connected: Connection opens
    Waking --> Connecting: Wake answered / new mount
    Waking --> WakeFailed: Wake failed
    Connected --> Stopping: Sleep pressed / lookups go stale
    Lost --> Stopping: Sleep pressed / lookups go stale
    Stopping --> Asleep: Sleep answered
    Stopping --> Connecting: Sleep failed [mount dropped] / new mount
    Stopping --> Connected: Sleep failed [mount stayed connected]
    Asleep --> Waking: Wake pressed
    Gone --> Waking: Wake pressed
    Silent --> Waking: Wake pressed
    WakeFailed --> Waking: Wake pressed
    Connected --> Waking: Wake pressed
    Connecting --> Waking: Wake pressed
~~~

## Asking where the box is

One lookup is out at a time, and at most one every 30 seconds. A running box is woken, which restarts what ended and answers its current address. A sleeping box is left asleep and its row says Sleeping. A box the cloud refused or deleted is Gone, and is not asked about again until the person presses Wake. An answer that the box is still being made, or a lookup that fails, leaves the entry Lost; the mount's next failure asks again. A box woken three times in a row without its gateway answering goes Silent and waits for Wake. Silent and WakeFailed keep their mount trying, so a gateway that finishes a slow boot still shows Connected, and that resets the count.

## A wake or sleep holds the entry

The reducer can drop an answer, but it cannot undo what the cloud already did. So a wake holds the entry in Waking, and a sleep in Stopping, until the cloud answers it. Meanwhile nothing else is offered: no Sleep during a wake, no Wake during a sleep, and no Reconnect, since a lookup under the new mount could not tell that the box is about to change. The registry also refuses to pair the gateway again, or to remove it, while one is out: either would replace the entry with a new reducer that holds nothing. Delete is a stop exactly like Sleep, held in Deleting, and ends in Remove; it is left out of the model to stay inside the checker's state limit. While a sleep or delete is out the mount keeps running, and the reducer remembers its last word. When the cloud refuses the stop (a box still at work, say), a mount that stayed connected is kept as it is; one that dropped is replaced, since the box may have moved. If the stop happened after all and only its reply was lost, the kept mount's own close finds the box asleep. A delete that fails from Refused, WrongGateway, Asleep or Gone returns there, so a refusal, or a box known to be asleep, survives it.

No hold lasts forever. A wake, sleep or delete with no answer after five minutes is taken as failed, which the model already allows (a failed answer may still have changed the box), and its late answer is dropped. A lookup with no answer after a minute counts as failed, so the mount's next failure asks again.

Wake is offered whenever nothing is carried out, even while connected: a gateway with no Cloud Box wakes its machine the same way, and the person may know better than the row.

Starting a wake or sleep also makes the lookup that is still out stale: its answer was read from the box before the change. In the code this is a ticket the reducer gives each lookup and bumps when a wake or sleep starts. A lookup sent under an older mount needs no other fence: no wake or sleep outlives its mount or its entry, so it reports a box that nothing changed since.

## What the model checks

[CloudBoxFind.tla](../../../tla/services/desktop/workspace/CloudBoxFind.tla) delivers every answer in any order, lets a reply that says a wake failed still wake the box, and lets the cloud end the box at any time. It checks:

| Rule | What it means |
| --- | --- |
| `AsleepMeansAsleep` | The row never says Sleeping for a box that is running. |
| `SleepHolds` | After the person's Sleep is answered, nothing this entry does wakes the box until they press Wake. |
| `AutoWakesBounded` | The box is woken by itself at most the cap times in a row. |
| `OneEffect` | A wake and a sleep are never carried out together. |
| `TwoAtMost` | At most one lookup and one wake or sleep are out. |

The canonical run uses a cap of one auto-wake so that its negative controls fit the checker's 2,000-state limit. The same model passes with a cap of two (524 states) and with the product's cap of three (735 states) when run directly with TLC 1.7.4 outside the harness. Seven negative controls here each remove one guard (the stale ticket, the cap, the two holds, the Reconnect hold, the pairing hold, the one-lookup rule) and each breaks its rule. The Reconnect control also leaves out pairing again, only to fit the state limit. The next state of the model has at most two jobs out; the design never has more, so the bound only stops a broken design.

The model assumes only this entry wakes or sleeps the box. If another device wakes it while the row says Sleeping, the row stays Sleeping until a Wake or Reconnect: these rules say what this entry's own answers can do, not what the world does. The 30 second throttle and the next lookup after an unknown answer are timing, not safety, and the reducer's tests check them. The reducer's own random-order test (`gateway-entry.test.ts`) replays the models' rules against the code: a small world answers jobs from the box as it is, in any order, lets every old mount speak, and lets the cloud end the box, over 3,000 seeds.

## Review findings and how they were resolved

| Finding | Resolution |
| --- | --- |
| Reconnect during a wake let a later sleep race it | Reconnect waits for the wake or sleep; control "Offer Reconnect while a wake is carried out" |
| A blip had no event | `reconnecting`, with no lookup |
| No state for a box refused, deleted, still being made, or a failed lookup | Gone, and an unknown answer that leaves Lost |
| Silent and WakeFailed ignored an open connection | Both keep trying and accept it |
| A version per connection does not match the code | A version per mount, on the parent page |
| The rules held by assuming the world | Restated as what this entry's answers do |
| A version is not a job id | Each lookup carries its own ticket; an answer is delivered once |
| Bounds | Cap of three checked off-harness; controls fit the limit |
| A control froze versions | Removed; the Reconnect hold has its own control |
| Merged refusals | Refused and WrongGateway are separate, on the parent page |
| Second review: pairing again or remove and add made a reducer with no hold | The registry refuses both during a wake or sleep; control "Pair the gateway again while a wake or sleep is carried out" |
| Second review: after an unknown answer, Lost never asked again | Lost asks again on the mount's next failure |
| Second review: the two models' phases were not mapped | Mapping table on the parent page |
| Code review: a refused Sleep or Delete dropped a connection that never failed | A failed stop keeps a mount that stayed connected; control on the parent page |
| Code review: a hung wake, sleep, delete or lookup held the entry forever | Five minute and one minute deadlines, each taken as a failed answer |
| Code review: a failed delete cleared a wrong gateway or a sleeping row | It returns to the phase it started from |
| Codex: credentials refused during a wake or sleep were retried after the answer | The mount stops at once and the hold ends in Refused; control on the parent page |

A negative control also caught a mistake in an earlier draft of the model: the auto-wake path could never be taken, so the cap rule held without being tested. That draft is gone.
