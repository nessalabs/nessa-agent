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
  - src/panel/adapters/card-writing.ts
  - src/panel/adapters/card-replies.ts
  - src/card/application/card-page.ts
  - src/card/application/pen.ts
  - src/card/ui/screen-card.tsx
  - src/card/ui/click.tsx
  - src/card/ui/drawing.tsx
  - src/card/ui/guess-line.tsx
  - src/card/ui/reply.tsx
  - src/card/ui/sign.ts
  - src/card/ui/marks.tsx
  - src/card/ui/trips.tsx
  - src/conversation/ui/written-screen.tsx
  - src/conversation/ui/screen-picture.tsx
  - src/sketch/model/ink.ts
  - src/sketch/model/pieces.ts
  - src/sketch/model/text-size.ts
  - src/sketch/model/written.ts
  - src-tauri/src/card/application.rs
  - src-tauri/src/card/domain.rs
sourceRevision: "8fbd830d326be7ca2d0af602a3b0f2c1a8a7f040"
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

## Marks and drawings leave with their line

A line may bring marks over the app the ask was about, or a drawing with steps.
Both are part of the line, so whatever ends the line ends them.

```mermaid
stateDiagram-v2
    [*] --> Plain: a line alone
    [*] --> Marked: a line with marks, and each has the same thing under it as in the picture
    [*] --> Plain: a line with marks, and something else is under one, or it would lie on the panel / tell the agent
    [*] --> Step: a line with a drawing / the first step
    [*] --> Asking: a line with a drawing that asks for a guess / the first step, for a minute
    Asking --> Step: the guess is checked / the second step, with what is said about it
    Marked --> Plain: something else comes under one, or the panel comes onto one / the marks don't come back
    Step --> Step: Next, or Back after the first step / the time starts again unless the mouse is on the card
    Step --> Step: Next on the last step / the first step
```

The host notes which windows the newest picture shows when a new card comes, since the
turn may be over while its card still shows. Under each mark it finds the topmost
window, or the menu bar and its app, or the desktop, and compares that with what is there
now as it draws the card and on every tick. The panel counts as a window only when the picture showed it, and the card never does. The app in front does not count: an app can own the
menu bar without a window, and one that comes to the front may cover nothing. When
one differs the host draws the card without the marks and tells the panel, whose card
forgets them. When they never showed, the answer to the page's draw says so: the
card forgets them just the same, and the agent hears `moved` or `on_panel` instead of
`shown`. So a later step, a
reload of the card's page or a new size can't bring them back.

The pointer is one more mark here: it shows and leaves for the same reasons. The
host remembers the spot the card was put beside, so the card does not jump when
the pointer leaves. The page forgets it for that turn, so a question that follows
does not bring it back, and it forgets a spot from an older picture too.
It points from the side the panel is not on. The card's page draws it only while the
card has a spot, since the place the host gave may be from before it left. The pointer of a click is left alone, since a click looks at
its spot again by itself.

Before it asks what is under a mark, the host asks whether the line of the mark
would run over the panel, wherever the panel is now. The line counts, not what it
goes around, so a box around the panel shows. An arrow is a curve and a circle a
loop, and `src-tauri/tests/card/ink.jsonl` ties what the card's page draws to what
the host counts, with the width of the stroke. Once the sizes are known, the labels and the pointer itself count
too, on every tick.

## Lines written in the answer

An agent can also write for the screen, in a block of its answer. The panel reads
it from the same stream that draws the chat, so a line shows as soon as it is
complete. The block becomes one card, which changes while it is written.

```mermaid
sequenceDiagram
    participant Agent
    participant Gateway
    participant Panel as Panel's page
    participant Host
    participant Card as Card's page
    Agent->>Gateway: answer, a few words at a time
    Gateway->>Panel: turn event with the text so far
    Panel->>Panel: read the whole lines of the block
    alt the turn is this panel's and its card is not closed
        Panel->>Host: show the card, with one more stroke
        Host->>Card: the card
        Card->>Host: sizes of the card and the labels
        Host->>Card: places, and where the mouse is
        Card->>Card: the pen goes there and draws the stroke
        Host-->>Panel: shown, moved or on_panel
    end
    Panel->>Panel: keep the lines that did not show
    Gateway->>Panel: the turn is over
    Panel->>Host: choices can be pressed, and the time starts
    Note over Panel,Gateway: with the next message: what shows, and what did not
```

```mermaid
stateDiagram-v2
    [*] --> Writing: the first line of a block that shows something
    Writing --> Writing: one more line / the same card, the strokes before it stay drawn
    Writing --> Written: the block is closed / its time starts
    Writing --> [*]: closed, replaced, or the turn stopped or lost / the lines that follow show nothing
    Written --> Open: it has choices, and its turn is over
    Open --> Sending: a choice is pressed / carry the field on, as for a reply
    Sending --> Open: it was not taken
    Sending --> [*]: it was taken, or nobody can tell
    Written --> [*]: its time is up, closed or replaced
```

A block is known by its turn and its place in the answer, and one that was shown
once doesn't start again. The end of a turn can come before the last of its
text has been read, so the card hears of the end only after that, or after two
seconds. Strokes are marks in every other way: the same host rule takes them away,
and then the card shows only its words for as long as it stays.

The card keeps its place while lines arrive. The host tries the place it has first, and
looks for another only when something would lie under the card or the spot is another one.

The pen belongs to the card's page. It remembers how many strokes are drawn, so a
new one is added and none is drawn twice. It begins where the host says the mouse
is, and only the picture of a pointer moves.

The chat uses the same reader of the lines, and draws a small picture where the block is.

## How large the words are

One number in the host's settings file says it, for Nessa and Nessa Panel. The host
puts it on the card as the card is shown, so the card's page never shows one size and
then another.

```mermaid
sequenceDiagram
    participant Card as Card's page
    participant Panel as Panel's page
    participant Settings as Nessa's Settings
    participant Host as Nessa Panel's host
    participant File as settings.json
    alt "Aa" is pressed
        Card->>Host: the next size up, or the smallest after the largest
    else the agent wrote "text larger"
        Panel->>Host: read the size, then set the one beside it
    end
    Host->>File: keep it
    Host->>Card: the card that shows, with the new size
    Settings->>File: through its own host, when the slider moves
    Settings->>Host: the settings may have changed
    Host->>File: read it again, and draw the card that shows if the size is another
    Host->>Card: that card, with its size
```

The sizes themselves are one list in `src/sketch/model/text-size.ts`. The card's page
turns the size into the size of its root, from which everything on the card is counted. A
card that would be taller or wider than the screen gets the largest size that fits. That is not
kept, and the next card tries the person's size again.

A change gives the card another width, and the host may then put it somewhere else. So the page
leaves a pressed "Aa" where the mouse is, on the screen and not on the card. The host counts
the mouse as on the card while it is that close to the press, even when the card has shrunk away from
it. Both let go once the mouse moves on. After any change the host reads the size
from the file as it redraws, so the last of two changes at once shows.

## What the next message says of the card

As a message is sent, the panel's page reads the card as it shows and sends it
along: the line, the pointer and marks that are left, the step and the guess. The
card's model is the only place that knows them all. Spots are parts of one screen,
so the page asks the host whether the message is about the same screen as the card,
and leaves them out when it isn't, or when the host can't say. An ask with the keys held
reads it before it waits for its picture and takes the card away. The turn keeps what was read, so a
message sent again says the same. The gateway hands it to the agent with what
the turn can use, and saves neither.
Lines that did not show go along in the same way, and are told once.

While a drawing asks for a guess it has no Next, so nothing after the question
can show. The line is dragged in the card's own page, and only Check my guess
tells the panel. The model then writes what is said about it into the second
step, so from there on it is a drawing like any other, and the guess stays with
the card. A press that began on the card keeps the mouse on it until it is let
go, so a drag that slips off neither starts the time nor loses the clicks.

Next and Back name their card, like every other press. What a step shows is read
from the drawing and the number of the step alone, so Back shows exactly what was
there before.

## A picture to point in

A spot is a place in a picture, so a turn needs one before it can point. A hold
brings its own, when Nessa may take one and the model takes pictures. A message written in the panel brings none, and its turn takes
one when it wants to point. Either can take a newer one.

```mermaid
stateDiagram-v2
    [*] --> NoPicture: a message written in the panel is sent
    [*] --> Pictured: an ask is said with the keys held, with its picture
    [*] --> NoPicture: an ask is said with the keys held, without one
    NoPicture --> NoPicture: a spot or a mark is asked for / refused, look first
    NoPicture --> Looking: the agent looks
    Pictured --> Looking: the agent looks
    Looking --> Pictured: the gateway says the agent got the picture and its safe part / marks belong to the windows in it
    Looking --> NoPicture: it could not be / look again
```

The panel's page keeps whether there is one. The host keeps which windows it shows,
as they were just before and just after the agent took it, or once as a hold began, and writes that down only once the picture was taken. The panel uploads the
picture to the chat and always tells the gateway. The gateway reads it once and lets
go of it, whether or not the agent still waits for it.
It lets a turn look once at a time, so no look takes away what another is reading.

## A card that asks about a click

This card has no time of its own. It stays until the click is decided, its turn
ends, or another card or a new ask takes its place, and the host stops the click
once its card is gone. The host also keeps the countdown, so the panel can draw the
card again without starting it over
([click once, when it is right](click-when-asked.md)).

## An answer in the person's own words

A line may ask for an answer the person writes on the card. It is not a question
that waits: once the card has left, nothing remains of it.

```mermaid
stateDiagram-v2
    [*] --> Waiting: a line that asks for an answer / ten minutes at most
    Waiting --> Open: its turn has finished / a minute
    Waiting --> Plain: its turn asked a question, or lost the screen
    Open --> Sending: Check or Show me / carry the field on to a new turn
    Sending --> Open: it was not taken / carry the field back, and say so
    Sending --> [*]: it was taken, or nobody can tell
    Open --> [*]: closed, replaced, its time is up, or a newer message was taken in its chat / let the field go
    Waiting --> [*]: closed, replaced, or a newer message was taken in its chat / the turn's end lets the field go
```

The card takes the keyboard only here. The host keeps that as one fact beside
the card: a press in the open field sets it, and it ends with anything that ends
the card, the sending of the words, a click elsewhere, or ten minutes. While it
holds, or while the keys to ask are held, the host tells the panel that the card
is being used, as it does for the mouse, and its time stands still.

## Who owns what

- **The question and its answer**: the gateway's owner ask.
- **What the card shows, and how long**: the panel's page.
- **Where the card is, and whether the mouse is on it**: the host. Only it can
  see the mouse while another app has the keyboard.
- **How large the card and the labels of its marks are**: the card's page.
- **Where a mark is on the screen, and what is under it**: the host.
- **Which step of a drawing shows, and the guess**: the panel's page, with the card.
- **Whether a reply is open or on its way**: the panel's page, with the card.
- **The words being written**: the card's page.
- **Whether the card has the keyboard**: the host.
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
| Another app comes to the front | marks show | They leave if it covers one, and the line stays |
| Next or Back is pressed | a newer card took its place | Nothing |
| Check my guess is pressed | a guess was made, or a newer card took its place | Nothing |
| A line with a station sign shows | nothing is done | It leaves after a minute, or a minute after the mouse left. It has no states of its own |
| A reply is sent | it is sent already, or its turn still runs | Nothing |
| The connection drops | a reply shows | The card leaves |
| A line of a block arrives | its card was closed, or a newer one shows | Nothing |
| The turn is stopped | a block is half written | Its card leaves |
| An older turn shows a line | a newer ask was said | It shows. It is the newest thing the agent said |

## Evidence

`src/panel/model/card.test.ts` walks every state that two turns, two questions
and all these events reach, and checks ONSCREEN-010 to 012, 016, 019, 021 and 022 on every step. It
fails when a press on an older card counts, when a card leaves from under the
mouse, when an answer can be picked twice, and when a field is kept or let go
twice. The place of the card and its marks, and that marks leave with what is under them, are
checked in the host's own tests (`src-tauri/tests/card/card.rs`).
The host's tests also walk who has the keyboard, for ONSCREEN-023.
`src/sketch/model/ink.test.ts` checks that a mark is drawn within the room the host
keeps for it, `src/sketch/model/written.test.ts` that any cut of a block shows only whole
lines, `src/card/application/pen.test.ts` that the pen draws each stroke once, and `src/card/ui/sign.test.ts` that a line on a station sign can be
read. Two things are checked by hand on a Mac: that marks land where they should on a Retina and an outside
screen, and that the card
takes the keyboard for a reply alone and gives it back to the field it was in.
