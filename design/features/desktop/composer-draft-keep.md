# Drafts that survive a restart

## User intent

What a person was writing is still there when they come back. Nessa may be
quit, updated, or crash with half a message in a composer, and the text, the
quotes and the attached files return to the same chat. A chat that was never
started returns through New chat, with its model and access. A message that was
sent never comes back as a draft, and one that was still on its way is shown as
not confirmed, never sent again by itself.

Sources, each quoted where a rule below rests on it:

- [Keep composer drafts after a restart](../../../docs/state/services/desktop/workspace/composer-draft-keep.md):
  the states, the record, and the seven rules its model checks.
- [Issue 1544](https://github.com/nessalabs/nessa-agent/issues/1544): lost
  drafts are a common complaint about composers, and dictated words need the
  same protection.

## Observations and assumptions

- Drafts stay on this device, in the window's own IndexedDB. They are never sent
  to a gateway.
- One record holds a chat's draft and its unconfirmed messages, and one
  transaction writes every change, so a text moving between them is never in
  neither place.
- The gateway accepts one message per id. A draft carries the id its message
  will have, so sending it twice cannot make two messages.
- One window edits a chat at a time.
- A request from a closed window has arrived or failed before the app opens
  again.
- Words typed after the last finished write are lost in a crash. A write starts
  with every change. A crash between Send and that write brings the message back
  as a draft under its own id, not as an unconfirmed message.
- When this device has no room for an attached file, the words and the file's
  name are still kept.
- A note left on a shared chat right before a crash can come back as a draft,
  because notes do not carry a message id.
- The draft of a shared chat whose sharing ended stays on this device, unseen,
  because nothing tells the window that it will never be shared again. So does
  the draft of a chat its gateway does not know, one small record for each.
- A chat that is deleted elsewhere after it left the list, and after its gateway
  said it was still there, is forgotten at the next start.

## Requirements

- **DRAFTKEEP-001**: The text, quotes and attached files of every composer come back after a restart, and a chat that was not started comes back in New chat with its model and access.
  Required scenarios: drafts-come-back-after-a-reload, chat-draft-comes-back, new-chat-draft-comes-back, draft-of-a-deleted-project, image-let-go

- **DRAFTKEEP-002**: Nothing is written before the kept drafts were read, a late read joins what was typed meanwhile, and a failed read or write is tried again until the device holds the newest text.
  Required scenarios: nothing-written-before-the-read, late-read-joins, newest-after-a-write, failed-write-tried-again, failed-read-tried-again, emptied-draft-removed

- **DRAFTKEEP-003**: A draft has the id its message will have. Kept text whose message the chat already shows is removed, also after it joined newer typing, unchanged kept text is sent under its first id, and edited kept text gets a new one.
  Required scenarios: sent-text-does-not-return, joined-text-leaves, same-id-until-edited

- **DRAFTKEEP-004**: A message that was still on its way comes back as one that may not have been sent. Only the person sends it again, under the same id, and a chat whose first message it was comes back with it. Its access is only how the chat starts, never a change to a chat that is there. A message or draft whose file could not be kept names that file, is not sent without it, and loses no words when it is dismissed.
  Required scenarios: unconfirmed-comes-back, unconfirmed-first-message, access-not-raised, file-not-kept, draft-file-not-kept, file-that-did-not-fit

- **DRAFTKEEP-005**: The draft of a deleted chat is forgotten, also when that happened while the app was closed. Only the gateway's own answer counts: a chat a list does not name, or stops naming while the app is open, a side chat, and a chat whose gateway has not answered keep their drafts.
  Required scenarios: deleted-is-forgotten, unlisted-is-not-gone, unlisted-while-open, old-answer-ignored, side-chat-over-restarts

- **DRAFTKEEP-006**: A draft is kept under the lasting name of its gateway, returns once when that gateway is there, also in another run, moves with its chat when the gateway comes back under a new name, and is forgotten when the person removes the gateway.
  Required scenarios: shared-chat-by-lasting-name, returned-once, gateway-leaves-and-returns, words-move-with-the-gateway, removed-gateway-forgotten

## Plan

- [x] `model` TLA+ model `docs/state/tla/services/desktop/workspace/ComposerDraftKeep.tla`.
- [x] `eval` Stories `verification/eval/desktop/stories/composer-draft-keep.ts` and
  `composer-draft-file-lost.ts` on a
  local world with the Chromium window and a mock agent.
- [x] `unit` `src/desktop/workspace/adapters/store/kept-drafts.test.ts` restarts
  the store on one disk.
- [x] `unit` `src/desktop/workspace/application/draft-keeper.test.ts` for the
  order of reads, writes and retries.

## Verification

- `verification/eval/desktop/stories/composer-draft-keep.ts`
- `verification/eval/desktop/stories/composer-draft-file-lost.ts`
- `src/desktop/workspace/adapters/store/kept-drafts.test.ts`
- `src/desktop/workspace/application/draft-keeper.test.ts`
