# Feature: Desktop capability manifests

## User intent

From [browser.md](../../../verification/specs/browser/browser.md): desktop capability manifests under `src-tauri/capabilities/` grant host privileges only to local app content and never define a `remote` grant for remote web content.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PREVIEW-008 | The desktop capability manifests grant host privileges only to local app content. | `spec-test: verification/eval/desktop/stories/preview-capabilities.ts` |

## Scenarios

- `desktop-capability-manifests-forbid-remote` (`PREVIEW-008`): read every `src-tauri/capabilities/*.json` manifest, verify at least one manifest is present, and assert that none owns a `remote` capability grant.
