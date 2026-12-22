# Deleting and renaming a chat from its row

## User intent

A person deletes a chat they no longer want from its row's More menu. Nessa
asks first, and nothing is gone until they confirm. Once they do, the chat
is gone everywhere: the gateway refuses it, its list drops it, and the window
drops its row, while every other chat stays. A person renames a chat from the
same menu. The new title is what the gateway's list and the window say from
then on, and a later message does not put the old title back.

Sources, each quoted where a rule below rests on it:

- [Find, archive, or delete a conversation](../../../docs/state/services/desktop/chat/find-archive-or-delete-a-conversation.md):
  "Delete asks for confirmation, blocks further work under that identity, and
  starts cleanup. Tabs are removed after confirmed deletion."
- `conversation.rename` in the product schema (`packages/nessa-client/src/generated/product.ts`):
  "Rename a conversation: the title conversation.list and a read show from
  now on. A later message does not rename it back."

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the
  owner. Each chat gets one message first, because the list holds only chats
  something was said in or an app saved a file in. That is one rule: a chat is
  listed exactly when it has a summary, and archiving makes none. The list's
  bound is applied after ownership and the archive filter, and the list says
  whether it is whole.
- The gateway's view is read through `@nessa/client`: a deleted chat's read
  is refused `conversation_deleted`.
- [Rename a tab and inspect conversation details](../../../docs/state/services/desktop/chat/rename-a-tab-and-inspect-conversation-details.md)
  still says renaming "does not rename the server conversation"; the
  product schema above and the old stress step both say it does, and the
  story follows the product (#2029 refreshes the page).

## Requirements

- **CHATROW-001**: Delete from a chat's row asks first and changes nothing until confirmed; once confirmed the gateway refuses the chat `conversation_deleted`, its list and the window's rows drop it, and every other chat stays.
  Required scenarios: delete-asked-once
- **CHATROW-002**: Rename from a chat's row is the title the gateway's list and the window's row show, and a message sent afterwards from that chat's composer in the window keeps it.
  Required scenarios: rename-kept

## Plan

- [x] `eval` Stories `verification/eval/desktop/stories/chat-delete.ts` and
  `chat-rename.ts` on a local world with a mock Codex and the Chromium
  window. They replace the stress steps `delete` and `rename`.

## Verification

- `verification/eval/desktop/stories/chat-delete.ts`
- `verification/eval/desktop/stories/chat-rename.ts`
