# Feature: Browser pane toolbar order

## User intent

From [open-resize-expand-and-restore-the-right-panel.md](../../../docs/state/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.md): opening a browser tab from Pane Actions renders the browser toolbar with Back, Forward, Reload, Web address, Downloads, Private browsing and More controls in canonical order. With one browser tab in the General space there is no tab strip, so the toolbar is the window's top row; its Downloads and Private browsing buttons must stay clear of the titlebar's Add.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| BROWSERTAB-002 | Opening a browser tab from Pane Actions renders the `.workspace-browser-toolbar` controls in the exact order Back, Forward, Reload, Web address, Downloads, Private browsing, More. | `spec-test: verification/eval/desktop/stories/native-browser-toolbar.ts` |
| BROWSERTAB-003 | In the Issues layout, a General space whose only tab is a browser tab (no tab strip, panel closed) ends `.workspace-browser-actions` at or before the left edge of the titlebar's Add and panel toggle, with its buttons' vertical middle and the toolbar band's middle (above its bottom rule) each within 0.5 px of the Add's, and the Add as far (within 0.5 px) from the card's inner top edge as from its inner right edge, at the window's width and at 900 px, in Chromium and WebKit. | `spec-test: verification/eval/desktop/stories/browser-toolbar-titlebar-add-chromium.ts`, `verification/eval/desktop/stories/browser-toolbar-titlebar-add-webkit.ts` |
| BROWSERTAB-004 | With a pointer that can hover, the browser header rests as the page's address with Back, Forward and Reload dimmed (fainter still while they cannot act); Downloads, Private browsing and More show when the pointer or keyboard focus is in the header or its menu is open. Private browsing stays shown while on, and so does Close sign-in. Downloads and Private browsing sit inside the address box, whose text is cut short before them. Without hover, every control shows. In a bar 560 px wide or less, Downloads, Private browsing and the page title fold away, and at 400 px or less Forward and Reload do too; each control that folds is in More. Private browsing while on and Close sign-in never fold. | `spec-test: verification/eval/desktop/stories/browser-toolbar-quiet-chromium.ts`, `verification/eval/desktop/stories/browser-toolbar-quiet-webkit.ts` |

## Scenarios

- `browser-tab-toolbar-order-and-address-input` (`BROWSERTAB-002`): click Pane Actions, choose Open Browser Tab, wait for `input[aria-label="Web address"]`, and assert the toolbar control `aria-label` sequence matches `["Back", "Forward", "Reload", "Web address", "Downloads", "Private browsing", "More"]`.
- `stripless-browser-toolbar-clears-titlebar-add-chromium` and `stripless-browser-toolbar-clears-titlebar-add-webkit` (`BROWSERTAB-003`): switch to the Issues layout, press New tab in the sidebar, open `example.com`, hover the toolbar, and assert the actions' right edge is at or left of the titlebar controls' left edge, and the buttons and the toolbar band share the Add's vertical middle and the Add's top and right gaps to the card match, at the window's width and at 900 px.
- `browser-toolbar-rests-quietly-chromium` and `browser-toolbar-rests-quietly-webkit` (`BROWSERTAB-004`): open a page with a very long title, read which controls show at rest, under the pointer, after it leaves and with keyboard focus, and assert the title ends before Downloads.
