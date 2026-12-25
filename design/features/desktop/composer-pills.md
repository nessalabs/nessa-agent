# Words drawn as pills in the composer

## User intent

A person pastes or types a GitHub link, a skill or a file into the menu-bar
panel's composer, or a chat's in the desktop window, and sees it as a pill. The pill is only how the word is drawn:
it edits like text, and the agent receives the word itself.

Sources, each quoted where a rule below rests on it:

- Saurav, 2026-12-24: "we want to show them as pills, but like style them as
  pills, but also show them as normal text", and "Maybe there's just one place,
  where they say, oh, if you see this type of link, this is the function you
  use to show ... and then this is the icon you use, and then it just works."

## Observations and assumptions

- How a pill edits (caret, selection, deleting, copy, undo) belongs to Nessa
  UI's composer editors and is tested there. Nessa owns which words
  become pills, in `src/conversation/ui/composer-chips.ts`, and what is sent.
- A pasted text of 500 characters or more stays a pill of its own that opens,
  and is a separate part of the message. Every other pill is sent as its text.
- The desktop window's draft is plain text: `ChatComposerEditor`, which formats
  nothing. The panel's is Markdown: `ChatComposerMarkdownEditor`.
- The editor is too large to load before the window shows. Until it is loaded,
  and if it cannot be, the window's composer is a text box over the same draft
  (`src/desktop/ui/composer-field.tsx`). It changes over only when that cannot be
  noticed: before anyone has focused or scrolled the box, or once its message is
  sent and it has the focus, and never during a word of an input method. A draft
  begun in the first moments therefore keeps its box, and with it its caret,
  scroll and undo; the next message shows pills. Leaving the box is no sign that
  it is done with: a press on Send leaves it, and the quick switcher comes back.
- The text box is always drawn first, and the editor takes its place in the same
  frame. An editor drawn as part of a slow update, such as a pane filling in, can
  be thrown away by its library before it is shown, and the window fails with it.
- The Agents overview's one-line reply stays a text box.

## Requirements

- **COMPPILL-001**: In the panel's composer a pasted GitHub link, a `/skill` that opens the message and an `@file` with an extension each become a pill, one press of an arrow key steps over a pill, letters typed while the chat is still loading are kept, and Send delivers the message with every word as it was typed.
  Required scenarios: pills-sent-as-their-words
- **COMPPILL-002**: In the desktop window's composer the text box shown while the editor loads gives way to it only before the box is used or once its message is sent, with the same draft and height, without moving the chat above it or taking focus from another pane, the same words become pills, and Send delivers the message exactly as it was typed, with no character read as formatting.
  Required scenarios: window-draft-becomes-pills
- **COMPPILL-003**: In the desktop window the Return that confirms a word of an input method only confirms it, in the composer and in every other field where Return sends, saves or picks by what is typed, and the next Return sends.
  Required scenarios: word-confirmed

## Plan

- [x] `unit` `src/conversation/ui/composer-content.test.ts`: a pill's text joins
  the text around it, and only a pasted text is a part of its own.
- [x] `eval` Story `verification/eval/desktop/stories/composer-pills.ts` on a
  local world with the Chromium desktop-host window and mock Codex.
- [x] `eval` Story `verification/eval/desktop/stories/composer-window-pills.ts` on
  a local world with the Chromium window and mock Codex.
- [x] `unit` `src/desktop/ui/composer-field.test.tsx`: when the box gives way, what
  it hands on, that its room is kept until the editor is laid out, and that the
  editor is drawn in an update of its own. LONGMSG-002 and DASHBOARD-007 fail in
  the window without the last two.
- [x] `unit` `src/desktop/ui/composing.test.ts`: which key presses belong to a
  word still being composed, asked by every field through
  `src/desktop/ui/composing.ts`. WebKit, which the Mac app runs on, ends the word
  before it reports that Return, so only key code 229 tells it apart.
- [x] `unit` `src/desktop/ui/composer.test.tsx` and
  `src/desktop/workspace/ui/overview/reply-pill.test.tsx`: such a Return sends
  nothing, and the next one sends.
- [x] `unit` `src/desktop/workspace/ui/quick-switcher/quick-switcher.test.tsx`:
  such a Return picks nothing, and the next one picks.
- [x] `unit` `src/desktop/ui/composer-editor.test.tsx`: an editor handed the focus
  puts the caret after the draft.

## Verification

- `src/conversation/ui/composer-content.test.ts`
- `verification/eval/desktop/stories/composer-pills.ts`
- `verification/eval/desktop/stories/composer-window-pills.ts`
- `src/desktop/ui/composer-field.test.tsx`
- `src/desktop/ui/composer-editor.test.tsx`
- `src/desktop/ui/composing.test.ts`
- `src/desktop/ui/composer.test.tsx`
- `src/desktop/workspace/ui/overview/reply-pill.test.tsx`
- `src/desktop/workspace/ui/quick-switcher/quick-switcher.test.tsx`
