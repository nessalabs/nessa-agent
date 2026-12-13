# Feature: Browser pane toolbar order

## User intent

From [open-resize-expand-and-restore-the-right-panel.md](../../../docs/state/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.md): opening a browser tab from Pane Actions renders the browser toolbar with Back, Forward, Reload, Web address, and Open in browser controls in canonical order.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| BROWSERTAB-002 | Opening a browser tab from Pane Actions renders the `.workspace-browser-toolbar` controls in the exact order Back, Forward, Reload, Web address, Open in browser, Downloads, Private browsing. | `spec-test: verification/eval/desktop/stories/native-browser-toolbar.ts` |

## Scenarios

- `browser-tab-toolbar-order-and-address-input` (`BROWSERTAB-002`): click Pane Actions, choose Open Browser Tab, wait for `input[aria-label="Web address"]`, and assert the toolbar control `aria-label` sequence matches `["Back", "Forward", "Reload", "Web address", "Open in browser", "Downloads", "Private browsing"]`.
