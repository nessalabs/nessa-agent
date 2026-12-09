# Uploaded input files retained in conversation

## User intent

PDF, ZIP, and plain-text files uploaded into a conversation via the composer
are persisted on the gateway conversation view, rendered in the desktop
transcript, and retained across page reload.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Storage state](../../../docs/state/services/storage/README.md)

## Requirements

- **INPUTFILES-001**: Uploaded PDF, ZIP, and text files appear in the conversation transcript, persist on the gateway view once the turn completes, and survive a desktop page reload.
  Required scenarios: input-files-pdf-zip-txt-retained-across-reload

## Plan

- [x] `spec-test` Eval story uploading PDF, ZIP, and text files via the desktop composer, waiting for turn completion, verifying transcript rendering and gateway persistence, and reloading the page.

## Verification

- `verification/eval/desktop/stories/input-files-retained.ts`
