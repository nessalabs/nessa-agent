---
id: desktop-workspace-composer-draft-keep
title: Keep composer drafts after a restart
kind: statechart
status: proposed
parent: desktop-workspace
summary: Unsent text and messages still on their way are kept on this device per
  chat; a restart brings them back, and a message that was sent never comes back
  as a draft.
sources:
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/workspace/application/usecases/sessions.ts
  - src/desktop/workspace/adapters/store/session-commands.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ComposerDraftKeep.tla
  config: tla/services/desktop/workspace/ComposerDraftKeep.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-29T19:55:58.237Z
  config: tla/services/desktop/workspace/ComposerDraftKeep.cfg
  modelDigest: 65f99071b2d97fa660655c52385a9079087e0ad153da690efe47bc4fb5991c24
  states: 1660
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

This is a proposal, not available behavior. Today a draft lives in the window's memory, so it survives switching chats but not a restart.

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
    Same --> Removed: chat deleted / remove the record
    Changed --> Removed: chat deleted / remove the record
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
- **Dictated words** are in the record once they are in the draft.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `WrittenWordsStayOnDisk` | A word that reached the disk leaves it only when it was cleared or its message arrived. |
| `WrittenWordsComeBack` | After a restart those words are in the composer or in an unconfirmed message. |
| `ReadKeepsWhatWasTyped` | A late read never replaces something typed since the app opened. |
| `SentTextNeverReturns` | Text whose message the chat shows is not in the composer. |
| `NoWordsDroppedByRepeat` | A repeated id never carries words the first message did not have. |
| `DiskCatchesUp` | With nothing waiting, the disk holds what the window shows. |
| `DeletedIsForgotten` | A deleted chat leaves nothing on the disk. |

The model covers two typed pieces of text, one restart, one unconfirmed message
at a time, and either sending or clearing and deleting in one run. It assumes
that a request from a closed window has arrived or failed before the app opens
again, and that one window edits a chat. Typing that never reached the disk
before a crash is lost; the write starts on every change, so that is the last
moment before the crash. The negative controls are in
[composer-dictation.mjs](../../../../../scripts/state-docs/probes/composer-dictation.mjs).
