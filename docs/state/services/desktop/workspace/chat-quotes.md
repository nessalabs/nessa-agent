---
id: desktop-workspace-chat-quotes
title: Quote and comment on a selection
kind: statechart
status: implemented
parent: desktop-workspace
summary: Selecting words in a chat shows a Comment pill that puts them,
  with the comment, onto the composer as a chip. The chip opens a card that
  shows the passage and edits or removes the comment. Send writes the quotes
  into the message text, and the sent bubble reads them back as chips.
sourceRevision: "be2431b5e997ee4cdcf8c33b1338b1e01131b384"
sources:
  - design/features/desktop/chat-quotes.md
  - src/desktop/workspace/model/quoted-selections.ts
  - src/desktop/workspace/model/quoted-selections.test.ts
  - src/desktop/workspace/application/usecases/sessions.ts
  - src/desktop/workspace/application/usecases/composer-quotes.test.ts
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/workspace/adapters/store/session-commands.ts
  - src/desktop/workspace/ui/transcript/quote-selection.tsx
  - src/desktop/workspace/ui/transcript/message.tsx
  - src/desktop/ui/composer-quotes.tsx
  - verification/eval/desktop/stories/chat-quotes.ts
  - crates/nessa-protocol/src/conversation/domain/quoted_message.rs
  - crates/nessa-protocol/src/conversation/domain/conversation_summary.rs
  - crates/nessa-protocol/tests/fixtures/quoted-message.json
diagramLinks: {}
---
# Quote and comment on a selection

The person selects words in a chat they own. A pill offers Comment, which
adds one quote to that session's composer, shown as a chip beside any
pasted images. The workspace store owns the composer's quotes, as it owns its
images; the pill and the chips only dispatch.

## Who owns what

| Fact | Owner |
| --- | --- |
| The quotes waiting on a composer | `composerQuotes` in the workspace store, keyed by session |
| How quotes are written into a message and read back | `model/quoted-selections.ts`, the only writer and reader |
| Which quotes a Send took | `messageSent`, from the rendered `quoteIds`, checked against the live quotes |
| The quote list of a sent message | The message text itself; the bubble parses it on render |
| A quoted conversation's title and preview | `ConversationTitle` / `ConversationPreview` in nessa-protocol, reading the message's line through `QuotedMessage` |
| Which chip's card is open | The chips' own render state, dropped when its quote is gone |

No wire field changes: the agent receives the quotes as text. The gateway
reads the block only to name the conversation by its words, else its first
comment, else its first quote. The desktop and the gateway check the same
cases in `quoted-message.json`.

## The quote on the composer

```mermaid card=lifecycle title="One quote"
stateDiagram-v2
    [*] --> Selected: Person selects words in their own chat
    Selected --> [*]: Click elsewhere, Escape, or empty selection
    Selected --> Composing: Comment
    Composing --> Held: Add to message / quote with comment
    Composing --> Composing: Eight quotes held or no room in 8,192 bytes / keep the comment, show the limit
    Held --> Held: Edit comment in the card
    Held --> [*]: Remove quote
    Held --> Sent: Send admitted with matching quote ids and text / clear quotes
    Held --> Held: Send refused as stale / keep quotes
    Sent --> Returned: Refused message let go / parse its text back
    Returned --> Held: Quotes merged ahead of those held, none dropped
    class Selected start
    class Held waiting
```

The card edits the stored comment on every keystroke; the comment is clipped
to 2,000 bytes; an edit that would take the written quotes past 8,192 bytes
is not taken, and the card says the message has no room. The comment is trimmed only when the message is written. Send captures the quote
ids the composer rendered. The store admits the Send only when those ids match
the live quotes and the message text equals the text the format writes from
them, so a stale render cannot send a quote twice or drop one.

A session that is forgotten, rehomed or let go carries its quotes the same way
it carries its images, and a new chat's home composer shows and sends them as a
conversation's composer does. A message sent again (a retry) is sent as its
own text; only the composer's selection is written through the format.

## The message text

Each quote is a block ahead of the words:

```text
<chat-quote>
> first quoted line
> second quoted line

the comment
</chat-quote>

the words
```

A comment line that would close the block, or words that would open one, gets
a backslash, so every message reads back as exactly what was written. The pill
adds a quote while fewer than 8 are held and the written quotes fit the
gateway's 8,192 bytes; a quote is clipped at 4,000 bytes and a comment at
2,000, with an ellipsis. Writing and reading are O(length of the text).

## Verification

- `quoted-selections.test.ts` round-trips every message built from nine
  awkward pieces (quote markers, escapes, blank lines, block tags) to depth
  two, checks the exact text the format writes, the bounds and the clipping.
- `composer-quotes.test.ts` searches every state the real reducers reach from
  adding up to three quotes, editing, removing, typing, pressing Send with the
  rendered selection, and the Send being admitted or refused and let go. Each
  quote shows at most once, no quote is lost, quotes stay well formed and at
  Removing the id and text checks from `messageSent` fails it. A direct test
  checks forget, let go, rehome and panes carry quotes as they carry images.
- `quoted_message.rs` in nessa-protocol reads the shared cases and checks
  that a quoted message's title and preview are its line, never the tags.
- The eval story `chat-quotes.ts` (QUOTE-002) selects a passage in a real
  window on the mock agent, comments, edits through the card, sends, and
  checks the exact text the agent received and the chip on the sent bubble.
- The Lightbox flow `quote-selection.states.tsx` shoots each step.

Source review scope: the composer-quote paths above at the recorded revision.
The image and send paths are reviewed on their own pages.
