# Nessa on your screen

## User intent

A person holds two keys in any app and asks for help with what is in front of
them. Nessa answers right there: its pointer goes to the spot it means, a small
card beside it says one thing or offers a few choices, and it can type into the
field the person was in. Command+Z takes the typing back. The cards look the
same every time, never take the keyboard away, leave by themselves, and can
always be closed.

Sources:

- Agreed with Saurav on 2026-12-30: the
  [mock](https://claude.ai/artifact/4PEW7Q3qro5GcQEihRpxbp), page 2, and the
  [findings](https://claude.ai/artifact/5kKmx6irHfLfNQwjfWrdPg).
- [Hold two keys to ask](hold-to-ask.md): the keys, the picture and the one chat.
- State page: [type into the field an ask was made from](../../../docs/state/services/host/type-where-asked.md).

## Observations and assumptions

- macOS only, like holding the keys.
- Reading and typing in another app needs the Accessibility permission, which
  belongs to Nessa Panel. macOS asks for it once, the first time it is needed.
- An app decides what it tells others about its fields. Some, such as Google
  Docs, tell nothing. There Nessa can type but can't read or check.
- Typing is one paste. It works in more apps than any other way, and every app
  makes one step of it for Command+Z.
- A password field is never read or typed in. macOS marks these.
- The person's hold is what lets Nessa act: a turn that no hold started has no
  field and no place on the screen, whoever started it.
- The checks in a browser use a made-up host. The other apps, the permission
  and the pointer are checked by hand on a Mac.

## Out of scope, decided

- Nessa never presses Return, Send or any other button in this part. It types,
  and the person sends.
- Sliders that control an app.
- A choice is still `ask_owner`, with its one record. The card beside the
  pointer is another place it shows and can be answered.

## One card for everything

The agent fills in a card and never lays one out. The card is one component
with fixed places: a line of text, one body, and a row of buttons. Its bodies
are ready-made too: choices, the typed-text actions, and later a drawing, a
guess and an answer to say or type. The host puts the card on the screen. So
spacing, buttons, closing and leaving are done once.

A drawing is a body with its own space. The agent gives shapes and labels in a
grid of 1000 by 1000, and the card draws them behind and around its text.

## Who owns what

| Fact | Owner |
| --- | --- |
| Which field and which screen an ask is about | The host, with the ask |
| Which running turn may use them | The gateway, from the panel's offer until the turn ends |
| What is in the field | The other app, read again before each use |
| Whether an agent may read, type or point | Cedar, `screen.use` |
| A question and its answer | The gateway's owner ask |
| What the card shows now, and whether it was closed | The panel's page, one pure model |
| Where the card and the pointer are | The host |
| The clipboard | The person |

## Orderings

| What happens | While | Then |
| --- | --- | --- |
| The agent types | the person changed the text, moved to another field, or holds the keys | Nothing is typed, and the agent gets the field as it is now |
| The agent types | the person clicked the card, so Nessa Panel is in front | The app gets the front back first, then the words |
| The person closes the card | a question waits in it | The question keeps waiting in the panel |
| The person closes the card | the turn goes on | It stays closed until the agent shows something new |
| A question is answered in the panel | the card shows it | The card leaves |
| Two cards want to show | | The newest shows. A waiting question comes back after a line of text |
| A new ask is held | a card shows | The card leaves |
| The turn ends | the card shows a line or the typed-text actions | The card leaves after its time |
| The connection drops | the agent waits for an answer from the screen | The agent hears that it isn't sure, and never that it failed |
| Nessa Panel quits | a turn runs | The turn goes on without the screen |

## Requirements

- **ONSCREEN-001** [model]: Nessa types only in the field that had the keyboard when the ask began, only during that turn, and never while the keys are held.
  Model rules: host-type-where-asked#OnlyTheAskedField, host-type-where-asked#NotAfterTheTurn, host-type-where-asked#NotWhileKeysAreHeld
- **ONSCREEN-002** [model]: Nothing is typed over text that changed since the agent read it. One request types at most once, and the answer says truly whether it did.
  Model rules: host-type-where-asked#NotOverWhatThePersonWrote, host-type-where-asked#TypedOnce, host-type-where-asked#RefusedTypedNothing, host-type-where-asked#TypedIsTrue, host-type-where-asked#TypingCanFinish
- **ONSCREEN-003** [model]: The person's clipboard comes back after typing, and something they copied meanwhile stays.
  Model rules: host-type-where-asked#OnlyNessasWords, host-type-where-asked#ClipboardComesBack, host-type-where-asked#WhatWasCopiedIsKept
- **ONSCREEN-004** [test]: A password field is never read, typed in or named.
- **ONSCREEN-005** [test]: Only the turn a hold started can use the screen, by the `screen.use` policy, and each use is recorded with its turn and outcome before it happens. The record leaves out the text.
- **ONSCREEN-006** [test]: Every card has a cross that shows when the pointer is over it, when it is clicked and when it has the keyboard. Pressing it, or Escape in the card, closes the card and nothing else.
- **ONSCREEN-007** [test]: A line of text or the typed-text actions leave by themselves. A waiting question stays, and nothing leaves while the mouse is over it.
- **ONSCREEN-008**: A question asked in a turn from a hold shows beside the pointer, and one press or the person's own words there answer it once, as in the panel.
  Required scenarios: choice-beside-the-pointer
- **ONSCREEN-009**: Asked to write, the agent puts the words in the field, and the card offers Undo.
  Required scenarios: types-where-asked
- **ONSCREEN-010** [test]: The card and the pointer stay on the screen the ask was made on, whole, and never cover the spot they point at.

## Plan

Each step is one pull request and adds its own checks.

- [ ] `typing` This file, the state page and its model; the field kept with the
  ask; the offer on the wire; `read_field` and `type_text`.
- [ ] `card` The pointer, the card with its cross and its time, a line of text,
  choices, Undo; `point_at`.
- [ ] `drawing` Marks on the screen and the drawing body.
- [ ] `learning` A guess before the answer, and an answer to say or type.
- [ ] `click` Click and browse for the person, with the train card in the
  colours each city publishes.
