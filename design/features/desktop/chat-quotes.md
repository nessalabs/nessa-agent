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

## Observations and assumptions

- Desktop only: the quotes travel inside the message's words, in a block the
  agent reads as written (`<chat-quote>`, quote lines prefixed `> `, a blank
  line, the comment, `</chat-quote>`), followed by the person's words. The
  gateway, the SDK and other clients see an ordinary message.
- One pure module writes and reads that block
  (`src/desktop/workspace/model/quoted-selections.ts`); the composer's send
  writes it and the sent bubble reads it back, so the two cannot drift.
- The workspace store owns the quotes on a session's next message
  (`composerQuotes`), kept and let go with the session's typed words and
  images. A press of Send captures the quote ids it showed; the message takes
  them only while the composer still holds exactly those.
- The pill is the kit's `SelectionTooltip`; the edit card is the kit's
  `PopoverSurface` placed by the window's tooltip placement.

## Domain rules

- **QUOTE-001**: A quoted message reads back exactly the passages, comments
  and words it was written from, for every text, including text that looks
  like the block itself; words with no quotes are sent as typed.
  Required scenarios: format-round-trip
- **QUOTE-002**: Selecting words in a reply offers Comment and Quote; a
  comment puts one chip on the composer; the chip opens a card that shows the
  quote and edits the comment; Send gives the agent the quote, its comment,
  then the words, clears the chips, and the sent bubble shows the chip and
  never the raw block.
  Required scenarios: quote-comment-edit-send
- **QUOTE-003**: In every interleaving of add, edit, remove, typing, Send
  pressed, the message taken, and a refused message let go, each quote is in
  the composer or in one message, never both and never lost; a press takes
  nothing when the composer changed after it; a let-go message's quotes come
  back before those held, up to 8 on a message.
  Required scenarios: composer-quote-states
- **QUOTE-004**: The pill is offered only for words selected inside the chat
  (not in a field), sits inside the transcript and scrolls with it, flips
  below near the top, and goes on Escape, a press elsewhere, or once its
  quote is on the composer.
  Required scenarios: pill-chip-card

## Bounds

A message carries at most 8 quotes; a quote is clipped at 4,000 characters
and a comment at 2,000. Writing and reading a block is O(n) in its length.
Adding, editing or removing a quote is O(q) in the quotes held (q ≤ 8).

## Checks

| Rule | Check |
| --- | --- |
| QUOTE-001 | `src/desktop/workspace/model/quoted-selections.test.ts` format-round-trip (every text of up to two lines from nine pieces, 10,000+ cases) |
| QUOTE-002 | `verification/eval/desktop/stories/chat-quotes.ts` quote-comment-edit-send |
| QUOTE-003 | `src/desktop/workspace/application/usecases/composer-quotes.test.ts` composer-quote-states (BFS over the store's own reducers; removing the press guard fails it) |
| QUOTE-004 | `src/desktop/workspace/ui/transcript/quote-selection.states.tsx` pill-chip-card (Lightbox flow on the sample window) |
