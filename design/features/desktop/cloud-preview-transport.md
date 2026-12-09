# Feature: Cloud preview conversation lifecycle

## User intent

From [open-resize-expand-and-restore-the-right-panel.md](../../../docs/state/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.md): a conversation serving a preview endpoint streams its turn into the desktop workspace, opens the preview URL in a desktop browser tab, and cleans up from the sidebar immediately when deleted.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| CLOUDPREV-001 | A conversation referencing a live HTTP preview endpoint commits, opens its URL in a desktop browser tab, and removes its sidebar row cleanly when deleted. | `spec-test: verification/eval/desktop/stories/cloud-preview-transport.ts` |

## Scenarios

- `preview-conversation-streams-and-cleans-up-on-delete` (`CLOUDPREV-001`): serve a local HTTP preview fixture, complete a conversation turn referencing its URL, open a browser tab from Pane Actions and submit the preview URL, delete the conversation, and confirm its sidebar row detaches with zero window errors.
