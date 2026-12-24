# Words drawn as pills in the panel's composer

## User intent

A person pastes or types a GitHub link, a skill or a file into the menu-bar
panel's composer and sees it as a pill. The pill is only how the word is drawn:
it edits like text, and the agent receives the word itself.

Sources, each quoted where a rule below rests on it:

- Saurav, 2026-12-24: "we want to show them as pills, but like style them as
  pills, but also show them as normal text", and "Maybe there's just one place,
  where they say, oh, if you see this type of link, this is the function you
  use to show ... and then this is the icon you use, and then it just works."

## Observations and assumptions

- How a pill edits (caret, selection, deleting, copy, undo) belongs to Nessa
  UI's `ChatComposerMarkdownEditor` and is tested there. Nessa owns which words
  become pills, in `src/conversation/ui/composer-chips.ts`, and what is sent.
- A pasted text of 500 characters or more stays a pill of its own that opens,
  and is a separate part of the message. Every other pill is sent as its text.
- The desktop window's composer is a plain text box and draws no pills.

## Requirements

- **COMPPILL-001**: In the panel's composer a pasted GitHub link, a `/skill` that opens the message and an `@file` with an extension each become a pill, one press of an arrow key steps over a pill, letters typed while the chat is still loading are kept, and Send delivers the message with every word as it was typed.
  Required scenarios: pills-sent-as-their-words

## Plan

- [x] `unit` `src/conversation/ui/composer-content.test.ts`: a pill's text joins
  the text around it, and only a pasted text is a part of its own.
- [x] `eval` Story `verification/eval/desktop/stories/composer-pills.ts` on a
  local world with the Chromium desktop-host window and mock Codex.

## Verification

- `src/conversation/ui/composer-content.test.ts`
- `verification/eval/desktop/stories/composer-pills.ts`
