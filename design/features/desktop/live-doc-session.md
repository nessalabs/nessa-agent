# A window's end of a live document

## User intent

Someone types in a document that others type in too. Their connection drops,
the gateway restarts, or they close the tab right after the last word. They may
also close the whole app, or it is killed, before the connection is back. What
they typed is still saved, once and in order, without opening the document
again, and they see what the others wrote. If something can't be saved, they are
told, with their own words, so that they can use them elsewhere.

## Sources

- Saurav, 2026-12-22 08:04Z: the Nessa Cloud build, with live documents.
- Saurav, 2026-12-23 00:24Z: typing done offline is kept by the sync engine, the
  way Linear does it. Written to disk first, kept in a queue, sent after a
  restart.
- The queue is `@nessalabs/nessa-sync-web`, in
  [sync-engine](https://github.com/nessalabs/sync-engine/tree/main/clients/web).
- [Live documents](../gateway/live-docs.md) owns the gateway's end: saving,
  merging, versions and who may read or write. This page owns the window's end.
- The live editor in nessa_ui reads `DocSession`.
  [The document view](live-doc-view.md) owns when it is shown.

## Observations

- One document and one open editor make one delivery. Several documents share
  the window's connection.
- A join is one `docs.join` and the reading of its state. Its live id is good on
  that connection only, and each join gives a new number to write as.
- An answer can arrive after changes that others made later, or before changes
  that others made earlier.
- Sending a Yjs update twice is harmless.
- The merge of several updates into one is given to the session. The window
  loads Yjs for it only when it is needed, with the editor.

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
    Away --> Ended: left for 30 seconds, neither saved nor on disk
    Together --> Ended: left with everything saved, no access, deleted
    Reading --> Ended: no access, deleted
    Joining --> Ended: no access, not a document
    Ended --> [*]
```

What is unsaved is in the engine's queue, not in this chart. The chart only knows
whether something is owed and whether all of it is on disk.

```mermaid
sequenceDiagram
    participant E as Editor
    participant Q as Queue (engine)
    participant D as Disk
    participant G as Gateway
    E->>Q: a change
    Q->>D: sealed with the person's key for this document
    D-->>Q: on disk
    Q->>G: sent, in order, one batch at a time
    G-->>Q: saved
    Q->>D: cleared
    Note over Q,D: The app is killed anywhere above
    participant C as Next start, no editor
    C->>D: what did windows that are gone leave?
    C->>G: the key, then the changes
    G-->>C: saved, or already saved
    C->>D: cleared
```

| Event | What happens |
| --- | --- |
| Typing | It joins the queue, which writes it to disk. Once it is there, and nothing is being saved, all that waits goes out as one save, up to 1 MiB. |
| The disk fails, or has no room | Typing goes on and is saved as before. It is then only in memory. |
| A save is answered | Those changes leave the queue and the disk, and what was typed meanwhile goes next. |
| A save has no answer, or the document ended with `behind` or `reload` | Join again and send the same changes again. |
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
| The editor closes | Nothing more is told to it. What is owed is saved first, then the document is left. What is on disk waits as long as the window is there, and after that for the next one. What isn't on disk is given up after 30 seconds, and the person is told. A gateway too busy to be left is asked again, up to five times. |

## Who owns what

| Fact | Owner |
| --- | --- |
| When to save, wait, join and give up | `src/desktop/live-docs/model/delivery.ts` |
| The document's bytes on the wire: base64, 32 KiB pieces, the parts of a state | `src/desktop/live-docs/adapters/gateway/gateway-docs.ts` |
| What is unsent, its order, and what of it is on disk | the engine's `Outbox`, one for each open editor |
| Which window may send what a closed one left | the engine, through Web Locks |
| The key that locks what one person typed | the gateway, `docs.getPersonKey` ([LIVEDOC-021](../gateway/live-docs.md)). The system's keychain remembers it, for [opening without a connection](live-doc-offline.md). |
| Sending what closed windows left | `adapters/gateway/courier.ts`, when the app has started and its code has loaded, and when a document is opened. It looks again after two seconds, then less and less often, down to every five minutes |
| Whether the window is connected | the client, read by `adapters/gateway/doc-link.ts` |
| The text, its merge and the caret | the editor behind `DocSession` |
| What a refusal code means | the gateway; `adapters/gateway/doc-session.ts` maps every code |

The size of a piece is the protocol's (`maxLength` in `protocol/product/v1.json`),
and `bounds.test.ts` of the client fails when the two differ.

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
  can come after `leave`, or after a restart. It gives the reason and the
  person's words, and is answered once they closed the notice. Until then the
  words stay on disk, and they are shown again after a restart. `unreachable`
  means that the last typing may not be saved: the save may have been done and
  its answer lost.

## Requirements

- **DOCWIRE-001**: In every order of typing, answers, changes by others, lost connections and restarts, each change a person typed is saved, still in the queue, or told as not saved. That also holds when the app is killed at any moment, for every change that was on disk. That holds for what was typed before the document ended, and after it was left too. Changes are saved in the order typed. A window with nothing left to send shows what the gateway has. A connected window is never without a next step, and nothing is told after the end.
  Required scenarios: every-order, a-save-that-fails, typed-while-away, another-connection
- **DOCWIRE-002**: One save is out at a time, and it holds all that waited, up to 1 MiB.
  Required scenarios: one-at-a-time, a-large-backlog, can-not-merge, not-on-disk-yet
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
- **DOCWIRE-009**: Typing is on disk before it is sent, and stays there until it is saved or the person has seen that it can't be. After a restart it is sent once and in order, without the document being opened, by one window only. It is locked with a key that only its own person gets from the gateway, so nobody else can read it or send it.
  Required scenarios: killed-while-away, sent-only-from-disk, killed-after-the-save, killed-while-sending-what-was-left, left-while-away, can-not-be-opened-now, two-windows, one-window-takes-over, opened-again, another-person, signed-in-as-another, signed-in-as-another-without-a-disk, signed-in-as-another-same-connection, key-later, nothing-readable-on-disk, moved-on-disk, disk-fails, disk-recovers, gateway-removed, gateway-called-otherwise, looks-again-soon, sent-without-opening-the-document, killed-and-started-again, killed-and-started-again-in-webkit
- **DOCWIRE-010**: Typing that can't be saved is shown to the person in words, with the reason, until they close the notice, also after a restart.
  Required scenarios: gone-meanwhile, not-seen-yet, access-ends-while-typing, the-words, words-unreadable, sends-while-shown, deleted-while-the-app-was-closed
- **DOCWIRE-011**: The code for live documents is not part of what the window needs to start. It is asked for once, when the window is put together, and what closed windows left is sent when it arrives. A document opened before that joins when it arrives, unless it was closed again. If it doesn't load, the document says that it can't be opened right now, and typing that is on disk stays there for the next start.
  Required scenarios: asked-for-at-once, opened-before-it-loaded, closed-before-it-loaded, did-not-load
- **DOCWIRE-012**: A window can ask for a version of the document now. It is saved once everything typed before is on the gateway, so it holds all of it, and an answer is never about a version that was asked for earlier. Within 10 seconds the window hears which version it is, or why there is none: the person may only read, the document has as many versions as it can hold, or the gateway is away.
  Required scenarios: all-that-was-typed, asked-for-twice, says-why-not, answers-in-time

## Decisions

- **The queue is the engine's.** This window has no list of its own and no store
  of its own for unsent typing.
- **What closed windows left is sent apart from the open editor.** The gateway
  tells an editor every change but its own, so an editor that sent an earlier
  window's typing would not show it. Sent apart, it arrives like anyone else's.
- **Removing a gateway leaves its unsent typing.** Its key goes from memory and
  from the keychain, so what is on disk can't be read until the same person adds
  the gateway again. It is sent then. Typing that somebody else left is passed
  over.
- **A session never goes on as another person.** Each time it joins, before it
  sends anything, it asks for the key again. When that is another person's key,
  the session ends and its typing stays on disk. The same connection can come
  back as somebody else, since the tabs of a browser share one sign-in.
- **Typing behind an open notice waits for it.** The words in a notice and what
  was typed after them are in one queue of one window. When the document's
  session has ended, the rest is sent once the notice is closed, or after a
  restart.
- **One key for a person, not one for each document.** Opening a document without
  a connection needs a key that this computer already has, also for a document
  whose key was never asked for. Each piece on disk is still bound to its own
  document, so it can't be passed off as part of another one.
- **A disk that fails is tried again**, after one second and then less often, up
  to once a minute. Typing goes on meanwhile.
- **What was typed on a gateway that was removed stays on disk**, locked, and is
  sent when that gateway is set up here again. Once the document is closed, that
  gateway is no longer asked for.
- **On disk a gateway has its lasting name.** The id of a gateway that somebody
  else shares holds a number that changes each time it is offered
  (`lastingGatewayId` in `shares/application/reached-gateways.ts` leaves it
  out). Which id it has now is asked each time the window connects.
- **Opening a document while offline is not here yet.** What was typed before a
  restart is safe on disk, and is shown once the document can be opened.
- **What a crash can still take** is a change that was typed in the last
  milliseconds, before its write was done, and typing done while the disk
  failed or the key could not be had.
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
restart or the document being deleted. In further searches the app is killed, once or twice, also together with a fault or a refusal, and the disk fails. The queue in it is the engine's own (`@nessalabs/nessa-sync-web/model`). Each search ends by itself, and eight planted mistakes must each be caught.
`adapters/gateway/doc-session.test.ts` runs the session against
`testing/docs-room.ts`, a gateway in memory that can refuse, fail or lose an
answer, and `kept-typing.test.ts` beside it kills windows that share one disk. `adapters/loaded-live-docs.test.ts` opens and closes documents before the code has loaded. `verification/eval/desktop/live-doc-killed.ts` does it with a real gateway and a real browser: it stops the gateway, types, closes the window, and starts both again. The engine checks its own store, and kills a real browser, in its repository. [The document view](live-doc-view.md) has the evaluation story.
