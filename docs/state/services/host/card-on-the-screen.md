---
id: host-card-on-the-screen
title: Show a card beside the spot it is about
kind: statechart
status: implemented
summary: One card at a time shows a line from the agent or a question that waits
  for the person. Each leaves by itself after a while, and the field of the
  ask is let go exactly once.
parent: host
sources:
  - design/features/desktop/on-screen.md
  - src/panel/model/card.ts
  - src/panel/application/screen-card.ts
  - src/panel/adapters/asked-place.ts
  - src/panel/adapters/card-asks.ts
  - src/card/application/card-page.ts
  - src-tauri/src/card/application.rs
  - src-tauri/src/card/domain.rs
sourceRevision: "d203bf7ae707283e1277025c35ad5e929714f470"
diagramLinks: {}
---
# Show a card beside the spot it is about

One chart follows the one card on the screen. It belongs to Nessa Panel's page.
The host only puts it somewhere, and the card's own page only draws it.

```mermaid
stateDiagram-v2
    [*] --> Nothing
    Nothing --> Line: the agent shows a line
    Line --> Line: the agent shows another / a new card, a new time
    Line --> UnderMouse: the mouse comes onto it / the time stops
    UnderMouse --> Line: the mouse leaves / the time starts again
    Line --> Nothing: its time is up and no question waits
    Line --> Question: its time is up or it is closed, and a question waits
    Nothing --> Question: a turn ended with a question for the person
    Question --> Line: the agent shows a line
    Question --> Sending: a choice is picked / carry the field on to the answer's turn
    Sending --> Question: the answer was not sent / carry the field back
    Sending --> Nothing: the answer was taken
    Question --> Nothing: a minute is up, closed, or answered somewhere else / let the field go
    Line --> Nothing: a new ask is said / let the field of a waiting question go
    Question --> Nothing: a new ask is said / let the field go
```

## Every card has a number

The page, the host and the card are three places that hear of each other late. A
press on a card names the number of the card it was on. A press on a card that
has been replaced meanwhile does nothing. The host drops a size that comes back
for an older card. The panel tells it about cards one after another, so it never
hides a newer one. Where the mouse
is belongs to a number too: a new card starts as not under the mouse, and the
host looks again.

## A question outlives its turn

The agent ends its turn after it asks the person, and the answer starts another
one. The gateway says which question was asked in the turn, in the same event
that says it is over. The panel then keeps the field until that question ends:
picked on the card, it goes on to the answer's turn; closed, answered in the
panel, left for a minute, or passed over by a new ask, it is let go. The
question itself is read from the list of chats, which may come before or after
that event. So the panel remembers the last few questions that left the list,
and keeps no field for one of them.

An answer to a question that no longer waits is given up: the card leaves, and
the field is let go. Any other answer that was surely not taken brings the field back, and can be picked
again. When that can't be told, the answer's turn may run, so the card leaves and
the field is let go.

If the panel loses its connection, all fields are let go, and the card of a
question with them. The question still waits in the panel.

## Who owns what

- **The question and its answer**: the gateway's owner ask.
- **What the card shows, and how long**: the panel's page.
- **Where the card is, and whether the mouse is on it**: the host. Only it can
  see the mouse while another app has the keyboard.
- **How large the card is**: the card's page.
- **The field**: the host, by the turn's id.

## Events

| Event | While | Then |
| --- | --- | --- |
| The agent shows a line | a question shows | The line shows, and the question comes back after it |
| The mouse comes onto the card | it shows | Its time stops, and starts anew when the mouse leaves |
| The cross is pressed | an answer is on its way | The card leaves, and the answer still counts |
| A new ask is said | an answer is on its way | The card leaves. If the answer isn't taken, the field is let go |
| The list no longer has the question | an answer is on its way | The card leaves, and the field stays with the answer's turn |
| A second question comes | the first still waits | The newer one shows, and the first one's field is let go |
| An older turn shows a line | a newer ask was said | It shows. It is the newest thing the agent said |

## Evidence

`src/panel/model/card.test.ts` walks every state that two turns, two questions
and all these events reach, and checks ONSCREEN-010 to 012 on every step. It
fails when a press on an older card counts, when a card leaves from under the
mouse, when an answer can be picked twice, and when a field is kept or let go
twice. The place of the card is checked in the host's own tests, and that it
never takes the keyboard by hand on a Mac.
