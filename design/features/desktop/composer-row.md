# Composer layouts, the + menu, and the Full access shade

## User intent

The composer is one calm line: +, the draft, and Send. It grows to
two rows only when what a person writes or attaches needs the room. Files and
the voice call live in the + menu, and access and the model stand under the
composer. One prop chooses between three
layouts, so the choice can change later without rebuilding the composer: the
model inside the line, the model and access under the composer, or always two
rows. Turning on Full access raises a red shade from under the composer once,
which then fades and leaves nothing behind. The access label says that it is on.

Sources, each quoted where a rule below rests on it:

- [Personalize the home header and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  composer controls and the page a long first message opens.
- [Issue 1544](https://github.com/nessalabs/nessa-agent/issues/1544): the
  composer redesign and dictation.
- Tracking issue `#1974` (`#2045`, replacing the `composer` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent.
- Whether a draft fits one line is measured in the one-line shape itself, so
  going back and forth cannot flicker between the two.
- A line whose field would be narrower than 120 px takes two rows, so a narrow
  pane never cuts the draft to a few letters.
- Whether the shade rises is decided by the person's own pick in this composer.
  A chat that opens with Full access already on shows only its access label.

## Requirements

- **COMPOSER-001**: The composer names the model short and stands as one line of +, field and Send with access and the model under it, takes two rows while its draft does not fit, goes back to one line when it is emptied, renders square provider marks inside the model picker, opens the + menu clear of the draft, keeps the chat above at its end while a long paragraph is written, and folds unfocused empty stacked panes into a circle that focuses and unfolds its pane on click while keeping drafted panes unfolded.
  Required scenarios: one-line-that-grows-and-stacked-fold

- **COMPOSER-002**: One `layout` prop places the controls: `line` keeps the model inside, `below` puts access and the model under the composer, and `rows` always takes two rows. `below` is the one used unless a place asks for another. `line` and `below` take two rows for a second line, words past the end, an attachment, the page, or a field narrower than 120 px.
  Required scenarios: grows-for-its-contents, narrow-field, one-prop-places-the-controls

- **COMPOSER-003**: Choosing Full access when it was off raises the shade once, and nothing of it stays once it has faded. Leaving Full access, or opening a chat that already has it, raises nothing.
  Required scenarios: rises-when-turned-on, leaves-nothing-red-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/composer-row.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `composer`.
- [x] `unit` `src/desktop/model/composer-layout.test.ts` for the shape.
- [x] `component` `src/desktop/ui/composer.test.tsx` and
  `src/desktop/ui/composer-access.test.tsx` for the placement and the shade.

## Verification

- `verification/eval/desktop/stories/composer-row.ts`
- `verification/eval/desktop/stories/full-access-shade-webkit.ts`
- `src/desktop/model/composer-layout.test.ts`
- `src/desktop/ui/composer.test.tsx`
- `src/desktop/ui/composer-access.test.tsx`
