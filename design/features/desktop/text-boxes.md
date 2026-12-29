# Desktop text boxes have no resize handle

## User intent

"i dont like these things in text box so close it" (Saurav, 2026-12-28, about the drag handle in the corner of New project's Instructions). A multi-line text box is never stretched by hand, on any screen.

## Observations and assumptions

- WebKit and Chromium draw the handle on every `textarea` unless a style says not to.
- One base rule in `src/desktop/styles.css` decides it for every window that loads the desktop styles. A single screen's styles don't.

## Requirements

- **TEXTBOX-001**: No text box in the desktop window can be resized by hand, also one whose own styles say nothing about it. The Instructions box in New project keeps its height when the text is longer than the box: the text scrolls inside, and what is below the box stays in the dialog's view.
  Required scenarios: text-boxes-have-no-handle, text-boxes-have-no-handle-in-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/text-boxes.ts` on a local world with the Chromium window, and `text-boxes-webkit.ts` with the WebKit window.

## Verification

- `verification/eval/desktop/stories/text-boxes.ts`
- `verification/eval/desktop/stories/text-boxes-webkit.ts`
