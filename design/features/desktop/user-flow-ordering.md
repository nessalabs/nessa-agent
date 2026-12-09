# Feature: Cross-chat composer draft and send ownership

## User intent

From [settings-action-owners.md](../../../docs/state/services/desktop/workspace/settings-action-owners.md): sending and clearing turns in one conversation must never clear or overwrite an unsent composer draft held by another conversation.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| FLOWORDER-001 | Sending a turn in chat A and clearing its composer leaves an unsent draft in chat B intact when switching back to chat B. | `spec-test: verification/eval/desktop/stories/user-flow-ordering.ts` |

## Scenarios

- `cross-chat-drafts-and-in-flight-sends-preserve-ownership` (`FLOWORDER-001`): create two conversations in the desktop workspace, draft text in chat B, send a turn in chat A, switch back to chat B, and assert chat B's composer still holds its exact unsent draft.
