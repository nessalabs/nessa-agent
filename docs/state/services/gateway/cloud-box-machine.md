---
id: gateway-cloud-box-machine
title: The machine of a Cloud Box
kind: statechart
status: implemented
parent: gateway
summary: A box asks its cloud for a machine under a key it saved first. A
  machine that may cost money is on the list until it is gone, and one that may
  hold work goes only when a person removes it.
sources:
  - crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/mod.rs
  - crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/bring_up.rs
  - crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/in_use.rs
  - crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/remove.rs
  - crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/sweep.rs
  - crates/nessa-gateway-machines/src/workspaces/domain/cloud_box.rs
  - crates/nessa-cloud-box-core/src/life.rs
  - crates/nessa-cloud-box-core/src/whose.rs
  - crates/nessa-machine-keys/src/lib.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudBoxMachine.tla
  config: tla/services/gateway/CloudBoxMachine.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T18:02:36.845Z
  config: tla/services/gateway/CloudBoxMachine.cfg
  modelDigest: 5426b7378923f42c0388acde4117ca3427a9087ea1e10a00818cbe6415e0e729
  states: 639
  held:
    - TypeOK
    - NothingCostsUnseen
    - UsedOnlyAfterSaved
    - WorkGoesOnlyWhenAsked
    - SameMachine
    - GoneIsTrue
    - GivenUpIsSaidFirst
    - OthersUntouched
    - GivenUpIsSwept
    - ExtraIsTold
    - RemovingGoesOn
  broke: []
  unchecked: []
---
# The machine of a Cloud Box

A Cloud Box is a gateway on a machine that the person's own cloud account pays
for. This page follows one box from the first wish to the last trace of its
machine. How the gateway inside is stopped and started again is on
[its own page](cloud-box-sleep.md). How one request behaves at the cloud is
[the SDK's page on machine keys](https://github.com/nessalabs/workspace-sdk/blob/main/docs/state/machine-key.md).

The box service owns the box's record and does one operation on a box at a time.
The cloud owns the machine. The store of given-up keys owns which keys may never
be used again.

## The box

```mermaid
stateDiagram-v2
    [*] --> Asking: a new key is saved
    Asking --> Asking: no clear answer, ask again with the same key
    Asking --> SettingUp: a good answer is saved
    Asking --> Removing: refused or several machines, and never used
    SettingUp --> SettingUp: interrupted, go on
    SettingUp --> Ready: the gateway answers
    SettingUp --> Refused: the machine isn't what was agreed
    Ready --> Refused: a wake is refused
    Refused --> Ready: tried again and it passes, or seen again
    Refused --> SettingUp: seen again, before it was set up
    Ready --> Removing: the person removes it
    Refused --> Removing: the person removes it
    SettingUp --> Removing: the person removes it
    Asking --> Removing: the person removes it
    Removing --> Removing: not gone yet, or the person removes it too
    Removing --> Failed: gone, and nobody asked for that
    Removing --> Removed: gone, the person asked
    Failed --> Asking: tried again, with a new key
    Failed --> Removing: the person removes the entry
    Removed --> [*]
```

| State | Is there a machine that costs money? | What the person can do |
| --- | --- | --- |
| Asking | Maybe | Try again, remove |
| SettingUp | Yes | Try again, remove |
| Ready | Yes, unless it sleeps | Open, put to sleep, remove |
| Refused, with the reason | Yes, until it is stopped, and it may hold work. No, if the cloud no longer has it | Try again, remove |
| Removing | Maybe, until the cloud says it is gone | Wait: the sweep goes on with it, and the screen offers no button until then. The service itself accepts a try again if nobody asked for the removal: it goes on with it and then gets a new key |
| Failed | No. One that still turns up is removed | Try again, remove the entry |
| Removed | No. One that still turns up is removed | |

## What is saved before what

1. The key and the request are saved before the cloud is asked. After a crash
   the box is on the list, and asking again under the key finds the same machine.
2. The cloud's good answer is saved before the machine is started and used.
   So a box without a saved answer has a machine that nobody has used.
3. "Removing" is saved before the key is given up, and the key is given up
   before the machine is deleted. So no box that looks usable has a machine that
   is on its way out.

An unclear answer never ends a key by itself: the box stays at Asking. Nessa
gives up a key without being asked in one case only. The cloud refused the
machine for good, or found several under the key, and no good answer was ever
saved. A refusal that passes ("the machine is still being set up") isn't such a
case: the machine is stopped, and the box stays at Asking.

## Each machine on the account is somebody's

The SDK finds a box's machine by its saved id, so it doesn't notice a second one
under the same key. That happens when the first request arrives late, after a
second one was answered. And a request can still arrive after its key was given
up. So one place per connected cloud account lists all its machines, at the
start, after a removal and then from time to time. Each goes into the first row
that fits:

| The machine | What happens |
| --- | --- |
| Its key was given up | It is deleted |
| Its id is saved with a box, or it has the key of a box that saved no id yet | It is that box's |
| It has a box's key, and another id | The box shows it as an extra machine that may cost money |
| It has another key | Shown as a machine Nessa doesn't know. Another computer of the person may use it |
| It has no key | The same. The person made it, or a Nessa from before the keys |

Nessa deletes only those of the first row. An extra machine goes with its box,
since removing deletes everything under the key. To delete only the extra one,
the person uses the cloud's own site: the SDK can't delete one of several.

When the machine with the saved id is gone, the SDK answers with another one that
has the key. That one is empty, and must not pass for the box. So the box
compares the id before each wake, and a box that was ready also compares which
gateway answers. It is never set up a second time. If they differ, it says that
its machine is gone and that another one exists.

A wake takes seconds, so a move or a folder request doesn't wake a box that
somebody here already uses. All of them share its one connection
(`cloud_boxes/in_use.rs`). It is given up when nobody holds it, when a call finds it
lost, when the saved box no longer runs or no longer stays, when it is asked to
sleep, or when somebody reaches for it on another account. The next one who needs
the box wakes it. A move asks for the box at each step, so a box being removed
is refused between two steps. Nothing is compared for a connection that is
shared, so a label that goes missing meanwhile is noticed by the list of the
account, not by the move.

"Nothing has the key" isn't yet "gone". A machine can lose its label, or get
another one, and still cost money. So before a box says that its machine is gone,
it looks for the saved id among all machines of the account. If it is there, the
box says that the machine lost its label. Nessa can neither use nor delete it, and
the person does that on the cloud's site. When the label is back, so is the box.

The listing also goes on with every box at Removing. It holds the box's lock
while it does, and also while it deletes a machine whose key a box still names,
because the SDK takes the operations on one key one at a time. A key that no box
names any more needs no lock, since only the sweep uses it.

## Another account

A box keeps the name of the cloud account it was made with. With another account
connected, or none, nothing is asked about the box: "not found" there would say
nothing. The box stays on the list as "on another account", also while it is
being removed.

Boat's sign-in names the account. A pasted Boat token and an Agent37 key don't.
There, a changed key counts as another account until it finds a machine with a
box's saved id. Then that box goes on with it. If the person knows that the
machine is gone, they can take the entry off the list. The words then say that
Nessa didn't check. The key isn't given up, so a machine that turns up after all
is shown as one that Nessa doesn't know, and is never swept.

One gap stays. A box is removed while its first request was never answered, the
account is then disconnected, and the machine arrives. Nobody sees it until the
account is connected again. Then it is swept.

## Model coverage

The model has one box with two keys. The first key gets two requests and the
second one, and each arrives late or never. It also has one stranger's machine,
machines that vanish, a sweep that runs beside the box service, and a service
that stops at every step.

Not in the model:

- Which account is connected. An account that isn't there only means that a step
  waits. Believing another account is one of the controls.
- Taking an entry off the list while its account isn't connected. The machine may
  stay, and is shown as one that Nessa doesn't know once the account is back. That
  is the one way out of `NothingCostsUnseen`, and only a person takes it.
- Putting to sleep, and stopping a refused machine. Both are on the
  [sleep page](cloud-box-sleep.md) or in the feature's rules.
- What happens when the store of keys can't answer. The SDK then does nothing
  and answers `Records`.
- That a step is taken in the end. The last three rules say that the next step
  is always open to Nessa, not when it comes. The code tries again on a timer.

| Rule | Holds that |
| --- | --- |
| `NothingCostsUnseen` | A machine that exists, or may still be made, belongs to a box on the list or to a key that is given up |
| `UsedOnlyAfterSaved` | A box without a saved good answer has a machine nobody used |
| `SameMachine` | Only the machine whose id was saved is used as the box |
| `WorkGoesOnlyWhenAsked` | A machine that was used is deleted only when the person asked |
| `GoneIsTrue` | A box is said to be gone only when no machine has its key at that moment |
| `GivenUpIsSaidFirst` | A box whose key is given up says so |
| `OthersUntouched` | Nothing deletes a machine with another key |
| `GivenUpIsSwept` | A machine under a given-up key can be swept, however old the key |
| `ExtraIsTold` | A second machine under a box's key can be told |
| `RemovingGoesOn` | A box at Removing always has its next step open, also after a restart |

Each rule has a control in `scripts/state-docs/probes/cloud-box-machine.mjs`
that breaks it.
