# Feature: Restored conversation history and missing-source refusal

## User intent

From [backup-restore.md](../../../docs/state/services/gateway/backup-restore.md): opening a restored conversation renders its saved transcript history, and attempting to send in a restored conversation whose source is no longer present surfaces the refusal while keeping the user's draft text.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| RESTORE-001 | A restored conversation renders its saved turn text, while a send into a restored conversation whose source is gone shows the refusal and preserves the user's draft. | `spec-test: verification/eval/desktop/stories/restored-conversation.ts` |

## Scenarios

- `restored-history-renders-and-missing-source-refuses-send-keeping-draft` (`RESTORE-001`): open a restored conversation and verify its saved turn text renders, then switch to a conversation whose source is missing, submit a draft, verify the `"no longer at its source"` refusal appears, and verify the draft text remains preserved.
