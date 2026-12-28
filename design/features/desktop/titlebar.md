# The window's titlebar row

## User intent

The top of the Nessa window behaves as any Mac title bar does: dragging it moves
the window and a double-click zooms it, on every page. Buttons, tabs, links and
fields in it keep working. It had been fixed for single pages and lost again with
the next page, so it is one rule of the window and not something a page provides.

## Observations and assumptions

- Tauri's own `data-tauri-drag-region` moves the window only from the exact
  element that carries it. Each page had to mark each of its elements, and text,
  a wrapper or a new page without the mark was dead.
- The titlebar's own strip takes no presses, so what lies under it stays in
  reach. A press in the row therefore lands on the page.
- A plugin's page is a sandboxed frame. Its presses never reach the window, but
  Nessa's own script in the page hears them and proves it is that script.
- The host is asked with Tauri's own two commands, `start_dragging` and
  `internal_toggle_maximize`. What macOS then does is not visible to a browser.

## Requirements

- **TITLEBAR-001**: In the native window, a press in the top row, as tall as `--desktop-titlebar-height`, on anything that is not a control moves the window once the pointer has gone 3px, and a double-click that stays put zooms it, on every page and in Settings, with no mark of the page's own.
  Required scenarios: every-page-moves-and-zooms, every-page-moves-and-zooms-webkit, free-row-moves-and-zooms
- **TITLEBAR-002**: A control keeps its press: a button, link, field, tab, resize edge, anything the keyboard can stop on, or an open menu. A scrollbar keeps it too. Beside other panes a pane's header carries its pane and never the window, and a double-click there still zooms.
  Required scenarios: controls-keep-their-press
- **TITLEBAR-003**: A plugin's page that reaches into the row moves and zooms the window the same way, only on a press that Nessa's own script in that page reports, and the page's own controls keep theirs. An element of the page that handles presses itself keeps them with a control's role, such as `role="application"` on a canvas.
  Required scenarios: plugin-page-moves-and-zooms, plugin-page-moves-and-zooms-webkit
- **TITLEBAR-004**: Decisions, which covers the whole window, starts its top row after the window's own controls and on their line, with its list open or closed. In a browser, where nothing is drawn there, it keeps no such gap.
  Required scenarios: decisions-clear-the-window-controls

## Plan

- [x] `src/desktop/model/titlebar-press.ts` decides what a press becomes;
  `src/desktop/adapters/titlebar.ts` hears the window's presses, before any page,
  and is the only place in `src/desktop` that moves the window.
- [x] The `nessa/one-titlebar` lint refuses `data-tauri-drag-region` in
  `src/desktop`.
- [x] `eval` Stories that open every page and press its row for real. The places
  and the Settings tabs are read from the window, so a new one is covered as it
  is added. The connecting splash, first launch and a shared project have no step
  of their own; the same listener serves them.

## Verification

- `src/desktop/model/titlebar-press.test.ts`
- `src/desktop/adapters/titlebar.test.ts`
- `scripts/eslint/one-titlebar.test.mjs`
- `verification/eval/desktop/stories/titlebar.ts`, `titlebar-webkit.ts`
- `verification/eval/desktop/stories/titlebar-plugin-page.ts`, `titlebar-plugin-page-webkit.ts`
- `verification/eval/desktop/stories/titlebar-decisions-clearance.ts`
- By hand on a Mac: the window follows the pointer, and a double-click fills the
  screen and puts it back.
