# A window's end of a live document

## User intent

Someone types in a document that others type in too. Their connection drops,
the gateway restarts, or they close the tab right after the last word. What they
typed is still saved, once and in order, and they see what the others wrote. If
something can't be saved, they are told.

## Sources

- Saurav, 2026-12-22 08:04Z: the Nessa Cloud build, with live documents.
- [Live documents](../gateway/live-docs.md) owns the gateway's end: saving,
  merging, versions and who may read or write. This page owns the window's end.
- The live editor (nessa_ui PR 218) reads `DocSession` and is not merged. This
  part needs nothing from it, and nothing in the window opens a live document
  until the editor is mounted.

## Observations

- One document and one open editor make one delivery. Several documents share
  the window's connection.
- A join is one `doc.join` and the reading of its state. Its live id is good on
  that connection only, and each join gives a new number to write as.
- An answer can arrive after changes that others made later, or before changes
  that others made earlier.
- Sending a Yjs update twice is harmless.
- The merge of several updates into one is given to the session, because the
  window has no Yjs of its own.

```mermaid
stateDiagram-v2
    [*] --> Away
    Away --> Joining: connected, or the wait is over
    Joining --> Reading: the gateway gave a live id
    Reading --> Together: the whole state is read
    Together --> Together: a save answered, a change heard
    Joining --> Away: no answer
    Reading --> Away: no answer, or the gateway ended it
    Together --> Away: connection lost, save unanswered, a change missing
    Away --> Ended: left for 30 seconds and still not saved
    Together --> Ended: left with everything saved, no access, deleted
    Reading --> Ended: no access, deleted
    Joining --> Ended: no access, not a document
    Ended --> [*]
```

What is unsaved is a list beside this chart. It grows with typing in every state
but the last and shrinks only when a save is answered.

| Event | What happens |
| --- | --- |
| Typing | It joins the unsaved list. If nothing is being saved, all of the list goes out as one save, up to 1 MiB. |
| A save is answered | Those changes leave the list, and what was typed meanwhile goes next. |
| A save has no answer, or the document ended with `behind` or `reload` | Join again and send the list again. |
| An answer from an earlier join | Dropped. A join answered too late is left at once. |
| `missing_changes` | Join again once. The second time in a row, the save counts as refused. |
| `too_large`, `invalid_change` | The same changes go out one by one. The refused one and what was typed after it can't be saved: the person is told, and the document starts over from what is saved. What is typed until it has started over goes with it, and the person is told again. |
| The updates can't be merged | They go out one by one. |
| `read_only` | The person is told that they can only read, and what was not saved. The document starts over. |
| A change is missing before a later one | Wait two seconds for it, and on while it is arriving in pieces, or while a save that was sent before the gap has no answer, since the missing change can be that one. Then join again. |
| A change or an ending can't be read | Join again, with the longer waits below. Presence that can't be read is passed over. |
| The document ends with typing unsaved | The person is told what is lost, then that it ended. |
| The editor's callback fails | It is logged, and everything else goes on. |
| A join fails for now | Wait half a second, then twice as long each time, up to 30 seconds. The first try after a working connection is at once. |
| The editor closes | Nothing more is told to it. The list is saved first, for at most 30 seconds, then the document is left. A gateway too busy to be left is asked again, up to five times. |

## Who owns what

| Fact | Owner |
| --- | --- |
| What is unsaved, and when to save, wait and join | `src/desktop/live-docs/model/delivery.ts` |
| The document's bytes on the wire: base64, 32 KiB pieces, the parts of a state | `packages/nessa-client/src/presentation/docs-api.ts` |
| Whether the window is connected | the client, read by `adapters/gateway/doc-link.ts` |
| The text, its merge and the caret | the editor behind `DocSession` |
| What a refusal code means | the gateway; `adapters/gateway/doc-session.ts` maps every code |

The size of a piece is the protocol's (`maxLength` in `protocol/product/v1.json`),
and `docs-api.test.ts` fails when the two differ.

## The port

`DocSession` in `application/ports.ts` is what a live editor reads. Only bytes
cross it.

- `joined` comes first, and again after each new connection. `writer` is the Yjs
  client id to write as. `update` is what `have()` lacks, or the whole document.
  With `startOver` the local text goes and `update` is the whole document.
- `change` takes each update once. It may be called while away.
- `people` lists everyone else, one entry for each window (`key`), with one `id`
  for a person's windows.
- After `ended` or `leave` the editor is told nothing more, and it stops taking
  typing. What it hands over after `ended` is passed over.
- A caret is not kept while away. The editor gives its caret again after each
  `joined`.
- `notSaved` goes to whoever opened the session, not to the editor, because it
  can come after `leave`. `unreachable` means that the last typing may not be
  saved: the save may have been done and its answer lost.

## Requirements

- **DOCWIRE-001**: In every order of typing, answers, changes by others, lost connections and restarts, each change a person typed is saved, still in the list, or told as not saved. That holds for what was typed before the document ended, and after it was left too. Changes are saved in the order typed. A window with nothing left to send shows what the gateway has. A connected window is never without a next step, and nothing is told after the end.
  Required scenarios: every-order, a-save-that-fails, typed-while-away, another-connection
- **DOCWIRE-002**: One save is out at a time, and it holds all that waited, up to 1 MiB.
  Required scenarios: one-at-a-time, a-large-backlog, can-not-merge
- **DOCWIRE-003**: A change that is refused for good takes nothing typed before it along, and the person is told why.
  Required scenarios: the-refused-one-only, read-only, refused-for-good, missing-twice, typed-while-starting-over, the-reason-it-was-refused
- **DOCWIRE-004**: A change that stays missing makes the window join again, and a change in pieces is shown once it is whole.
  Required scenarios: a-missing-change, in-pieces, still-arriving, answered-late
- **DOCWIRE-005**: The window joins again by itself, with longer waits, unless the gateway says that it never can.
  Required scenarios: waits-longer, asks-again, told-to-join-again, no-such-document, unreadable, unreadable-while-typing, a-listener-that-fails
- **DOCWIRE-006**: After it leaves or ends, the session tells the editor nothing and holds nothing open. What was typed last is saved first, or told as not saved.
  Required scenarios: leaving-while-away, leaving-right-after-typing, closed-before-it-opened, nothing-after-the-end, ends-with-typing, leaves-when-busy, gives-up-leaving, left-while-starting-over
- **DOCWIRE-007**: Two windows on one document show the same text.
  Required scenarios: two-windows
- **DOCWIRE-008**: The editor is told of everyone else here, one entry for each window, and none while away. The newest caret goes out. Older ones that waited don't, and neither does one from before the document was joined again.
  Required scenarios: who-is-here, newest-caret, a-caret-from-before

## Decisions

- **Leaving waits for the last save**, for at most 30 seconds. Closing the whole
  app does not wait, so typing done while away is lost with it. Keeping it on
  disk is a later step.
- **A refused change starts the document over.** Later typing builds on the
  refused change, so it can't be saved without it.
- **`artifact_not_found` ends as "no access".** The gateway gives the same answer
  for a deleted document and one the person may not open.
- **An agent and the person it works for are two people here**, since the person
  can be in the document as well.

- **A join whose answer never arrives** stays open on the gateway until the
  connection closes, since its live id is not known. Others see that person twice
  until then.

## Verification

`model/delivery.test.ts` runs the state machine against a gateway in every order:
two changes typed, one by someone else, leaving, and one fault, one refusal,
both or two refusals. A fault is a lost connection or answer, a failed save, a
restart or the document being deleted. Each search ends by itself, and six planted mistakes must each be caught.
`adapters/gateway/doc-session.test.ts` runs the session against
`testing/docs-room.ts`, a gateway in memory that can refuse, fail or lose an
answer. The evaluation story comes with the editor, because until then no one
can open a live document in the window.
