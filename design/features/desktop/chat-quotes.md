# Quote and comment on words in a chat

## User intent

Saurav, 2026-12-20, with screenshots of Claude's and Codex's selection pills:
"when we select a tooltip and write something it shows up as that attachment
and when we click on it we can see and edit that piece. We have nessa tooltip
component, maybe we can use that?" A person selects words anywhere in a
desktop chat, comments on them in the pill that appears, and the quote rides
the next message as a chip. Clicking the chip shows the whole quote and lets
the comment be edited or the quote removed. The agent reads each quote with
its comment before the message; the sent bubble shows the same chips.

Saurav, 2026-12-30, about the menu-bar panel: "when i select stuff in floating
panel chat as well i should see that option to comment or talk about it"
(`#3362`). The panel offers the same pill as the main window.

## Observations and assumptions

- The quotes travel inside the message's words, in a block the agent reads as
  written (`<chat-quote>`, quote lines prefixed `> `, a blank line, the
  comment, `</chat-quote>`), followed by the person's words. No wire or SDK
  field changes.
- The desktop window and the panel write and read that block in one pure module
  (`src/conversation/model/quoted-selections.ts`); the gateway reads it
  only to title and preview a conversation (`nessa-session-view`
  `QuotedMessage`), by the message's words, else its first comment, else its
  first quote. Both read the shared cases in
  `crates/nessa-session-view/tests/quoted-message.json`, so neither can
  change the block without the other.
- An element picked on a page is a quote of another kind, written as
  `<page-element>` with the same lines ([picking one](page-element.md)). It
  shares the chips, the card, the limits and the shared cases.
- The phone shows the block as written.
- The pill and what it does with a selection are one piece
  (`src/conversation/ui/use-quoted-words.ts`, `quote-pill.tsx`). The main window
  adds its microphone button to it.
- In the panel a quote is a part of the message being written (`QuotePart` in
  `MessageContent`), so it moves, waits, fails and comes back with the words and
  files beside it. It shows as a tile beside attached files. Opening a tile uses
  the panel's sheet, as an attached file does.
- The workspace store owns the quotes on a session's next message
  (`composerQuotes`), kept and let go with the session's typed words and
  images. A press of Send captures the quote ids it showed; the message takes
  them only while the composer still holds exactly those.
- The pill is the kit's `SelectionTooltip`; the edit card is the kit's
  `PopoverSurface` placed by the window's tooltip placement.

## Domain rules

- **QUOTE-001**: A quoted message reads back exactly the passages, comments and words it was written from, for every text, including text that looks like the block itself; words with no quotes are sent as typed, except that a first line that is the opening tag gets a backslash. A conversation's title and preview are its words, else its first comment, else its first quote, never the tags. A message sent again (a retry) is sent as its own text, never written a second time.
  Required scenarios: format-round-trip, resend-keeps-quotes
- **QUOTE-002**: Selecting words in a reply offers Comment; a comment puts one chip on the composer; the chip opens a card that shows the quote and edits the comment; Send gives the agent the quote, its comment, then the words, clears the chips, and the sent bubble shows the chip and never the raw block. A new chat's first message carries its chips too. A comment refused for room stays in the field with a note saying why.
  Required scenarios: quote-comment-edit-send
- **QUOTE-003**: In every interleaving of add, edit, remove, typing, Send pressed, the message taken, and a refused message let go, each quote is in the composer or in one message, never both and never lost; a press takes nothing when the composer changed after it; a let-go message's quotes come back before those held, none dropped.
  Required scenarios: composer-quote-states
- **QUOTE-004**: The pill is offered only for words selected inside the chat (not in a field), sits inside the transcript and scrolls with it, flips below near the top, stays in view and points at the words when they reach past an edge, animates in only for a pointer's selection, and goes on Escape, a press elsewhere, or once its quote is on the composer.
  Required scenarios: pill-chip-card, pill-stays-in-view
- **QUOTE-005**: Selecting words in the panel's chat offers the same Comment pill. A quote is held on the message being written until it is sent, removed, or moved to a new tab with it, whatever is typed meanwhile. The agent gets the text QUOTE-001 describes, a sent message shows its quotes and never the block, and a message sent again is not written a second time. When the pill cannot be opened, a note with Try again and Close stands in its place and the chat keeps working.
  Required scenarios: draft-keeps-quotes, sends-with-quotes, written-once, panel-quote-comment-edit-send

## Bounds

The gateway takes at most 49,152 UTF-8 bytes of message text. The pill adds a
quote only while fewer than 8 are held and the quotes written together stay
within those 49,152 bytes; a quote is clipped at 4,000 bytes and a comment at
2,000, and an edit that would take the written quotes past that bound is not taken,
so what was written is never cut. Words typed
beside them are bounded by the gateway, as any message is. Writing and reading
a block is O(n) in its length. Adding, editing or removing a quote is O(q·n)
in the quotes held, since the bound is measured over the written text.

## Checks

| Rule | Check |
| --- | --- |
| QUOTE-001 | `src/conversation/model/quoted-selections.test.ts` format-round-trip (every text of up to two lines from nine pieces, 10,000+ cases, and the shared cases); `crates/nessa-session-view/tests/quoted_message.rs` (the shared cases, titles and previews); `src/desktop/workspace/adapters/store/session-commands.test.ts` resend-keeps-quotes |
| QUOTE-002 | `verification/eval/desktop/stories/chat-quotes.ts` quote-comment-edit-send (Chromium and WebKit: focus, card above its chip, the agent's echo); `src/desktop/ui/composer-quotes.test.tsx` (the card says when the store keeps the old comment, a same-length Unicode edit included) |
| QUOTE-003 | `src/desktop/workspace/application/usecases/composer-quotes.test.ts` composer-quote-states (BFS over the store's own reducers; removing the press guard fails it; forget, let go, rehome and panes carry quotes as images, and dropping one fails it) |
| QUOTE-005 | `src/conversation/application/usecases/draft-quotes.test.ts` draft-keeps-quotes, sends-with-quotes, written-once; `src/conversation/ui/quote-selection.test.tsx` pill-failure-retries, pill-failure-closes (the load fails once); `verification/eval/desktop/stories/panel-chat-quotes.ts` and `panel-chat-quotes-webkit.ts` panel-quote-comment-edit-send (Chromium and WebKit: pill inside the panel, edit in the sheet, the exact text the agent got, a quote taken to a new tab) |
| QUOTE-004 | `src/desktop/workspace/ui/transcript/quote-selection.states.tsx` pill-chip-card (Lightbox flow on the sample window); `src/conversation/ui/selection-place.test.ts` pill-stays-in-view; `src/conversation/ui/quote-selection.test.tsx` keyboard-pill-is-still |
