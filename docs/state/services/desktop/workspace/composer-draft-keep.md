---
id: desktop-workspace-composer-draft-keep
title: Keep composer drafts after a restart
kind: statechart
status: implemented
parent: desktop-workspace
summary: Unsent text and messages still on their way are kept on this device per
  chat; a restart brings them back, and a message that was sent never comes back
  as a draft.
sources:
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/workspace/application/usecases/kept-drafts.ts
  - src/desktop/workspace/application/draft-keeper.ts
  - src/desktop/workspace/adapters/storage/kept-draft-store.ts
  - src/desktop/workspace/adapters/store/effects.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ComposerDraftKeep.tla
  config: tla/services/desktop/workspace/ComposerDraftKeep.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-29T23:05:58.977Z
  config: tla/services/desktop/workspace/ComposerDraftKeep.cfg
  modelDigest: cdd5369fe0dc3a20720146dac954289654163f2dab097f93b91011b8690ef20b
  states: 1791
  held:
    - WrittenWordsStayOnDisk
    - WrittenWordsComeBack
    - ReadKeepsWhatWasTyped
    - SentTextNeverReturns
    - NoWordsDroppedByRepeat
    - DiskCatchesUp
    - DeletedIsForgotten
  broke: []
  unchecked: []
---
# Keep composer drafts after a restart

The window's state owns what the composers hold. The draft keeper compares it with what the device last took, and writes the difference as one batch at a time.

```mermaid
stateDiagram-v2
    [*] --> Reading: app opens
    Reading --> Same: nothing typed yet / show the kept draft
    Reading --> Changed: something typed already / kept text first, then the new text
    Same --> Changed: type, clear, send, or the chat shows a sent message
    Changed --> Writing: write the newest draft and unsent messages together
    Writing --> Same: written, nothing newer
    Writing --> Changed: written, but newer typing waits
    Writing --> Changed: write failed / try again
    Same --> Unlisted: chat leaves the list / keep its words, ask its gateway
    Changed --> Unlisted: chat leaves the list / keep its words, ask its gateway
    Unlisted --> Changed: still there, unknown, or no answer / keep the words
    Unlisted --> Removed: the gateway says deleted / remove the record
    Reading --> Waiting: its gateway is not here yet
    Waiting --> Changed: its gateway arrives / return the kept draft
    Waiting --> Removed: its gateway was removed / remove the record
```

- **One record per chat.** It holds the text, quotes, images, the channel and
  model of a chat that has not started, and the messages that were sent but not
  yet confirmed. They are written together, so a message moving out of the
  composer is never in neither place.
- **A draft has the id its message will have.** Send uses that id. After a
  restart, if the chat already shows a message with that id, the kept text is
  removed instead of being shown again.
- **Editing kept text gives it a new id.** The old message may have arrived, and
  the gateway refuses or ignores different text under an id it already has.
- **Unconfirmed messages come back as unconfirmed.** They are not sent again by
  themselves. The person can retry with the same id, as they can today.
- **Nothing is written before the record was read.** Otherwise the first
  letter typed after a restart would replace the kept draft.
- **A message the gateway accepted leaves the record** at once, before the chat
  shows it. From then on the gateway holds the words.
- **Only the gateway says that a chat is gone.** A list may arrive in parts, and
  a side chat is not in it, so a chat that is not on a list, or leaves it while the app
  is open, proves nothing. The window lets go of the chat and keeps its words,
  asks the gateway for the chat's fate, and forgets the words only when the
  answer is "deleted". A message on its way stops there as not confirmed.
- **A draft waits for its gateway.** The record is under the gateway's lasting
  name, because a shared chat's gateway gets a new name in every run. A record
  read from the disk waits in the keeper and is given to the window once, when
  the gateway is there. From then on the window holds the words, also while the
  gateway is away, and they move to the chat's new name in one step when it
  returns under another. Words in a composer on screen are never moved. They are
  removed when the person removes the gateway.
- **Files are kept beside the record** in the same transaction. When there is no
  room for all of them, the words are written first and then each file that
  fits. A file that did not fit is not tried again until another one leaves.
  After a restart it is still named in the draft, marked as lost, and the draft
  is not sent until the person removes it or attaches it again. A message that
  lost a file is not sent again; Dismiss puts its words and its files back
  before what the composer holds.
- **Joined text leaves with its message.** Kept text that joined newer typing
  is taken out again when the chat turns out to show its message.
- **Access returns only as the start of a chat.** It never changes the access of
  a chat the gateway already has.
- **Dictated words** are in the record once they are in the draft.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `WrittenWordsStayOnDisk` | A word that reached the disk leaves it only when it was cleared or its message arrived. |
| `WrittenWordsComeBack` | After a restart those words are in the composer or in an unconfirmed message. |
| `ReadKeepsWhatWasTyped` | A late read never replaces something typed since the app opened. |
| `SentTextNeverReturns` | Kept text whose message the chat shows is not in the composer, also after it joined newer typing. |
| `NoWordsDroppedByRepeat` | A repeated id never carries words the first message did not have. |
| `DiskCatchesUp` | With nothing waiting, the disk holds what the window shows. |
| `DeletedIsForgotten` | A deleted chat leaves nothing on the disk. |

The model covers two typed pieces of text, one restart, and one unconfirmed
message at a time. One run sends, one clears, one deletes the chat or lets a
list stop naming it, and in one its gateway leaves, returns, or is away when the
app opens. The model does not hold files, or how often a draft is given back:
the unit tests hold those. It assumes
that a request from a closed window has arrived or failed before the app opens
again, and that one window edits a chat. Typing that never reached the disk
before a crash is lost; the write starts on every change, so that is the last
moment before the crash. The negative controls are in
[composer-dictation.mjs](../../../../../scripts/state-docs/probes/composer-dictation.mjs).
