---
id: desktop-workspace-chat-quotes
title: Quote and comment on a selection
kind: statechart
status: implemented
parent: desktop-workspace
summary: Selecting words in a chat shows a Comment pill that puts them,
  with the comment, onto the composer as a chip. The chip opens a card that
  shows the passage and edits or removes the comment. Send writes the quotes
  into the message text, and the sent bubble reads them back as chips. The
  menu-bar panel opens a reply field instead and sends the quote and the reply
  at once, beside its draft.
sourceRevision: "fdd09b59e2606a209e6024927a085f4c7b7469cb"
sources:
  - design/features/desktop/chat-quotes.md
  - design/features/desktop/page-element.md
  - src/conversation/model/quoted-selections.ts
  - src/conversation/model/quoted-selections.test.ts
  - src/desktop/workspace/application/usecases/sessions.ts
  - src/desktop/workspace/application/usecases/composer-quotes.test.ts
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/workspace/adapters/store/session-commands.ts
  - src/conversation/ui/use-quoted-words.ts
  - src/conversation/ui/reply-pill.tsx
  - src/conversation/ui/quote-pill-boundary.tsx
  - src/conversation/ui/quote-selection.tsx
  - src/conversation/ui/quote-selection.test.tsx
  - src/conversation/application/usecases/draft-quotes.ts
  - src/conversation/application/usecases/draft-quotes.test.ts
  - src/panel/ui/use-quotes.ts
  - src/desktop/workspace/ui/transcript/quote-selection.tsx
  - src/desktop/workspace/ui/transcript/quote-selection-pill.tsx
  - src/desktop/workspace/ui/transcript/message.tsx
  - src/desktop/ui/composer-quotes.tsx
  - src/desktop/ui/quote-card.tsx
  - src/desktop/browser/element-target.ts
  - src/desktop/browser/model/pointing.ts
  - src/desktop/browser/use-pointing.tsx
  - src/desktop/workspace/ui/panes/element-target.ts
  - verification/eval/desktop/stories/chat-quotes.ts
  - verification/eval/desktop/stories/page-element-to-chat.ts
  - verification/eval/desktop/panel-quotes.ts
  - verification/eval/desktop/stories/panel-chat-quotes.ts
  - verification/eval/desktop/stories/panel-chat-quotes-webkit.ts
  - crates/nessa-session-view/src/domain/quoted_message.rs
  - crates/nessa-session-view/src/domain/conversation_summary.rs
  - crates/nessa-session-view/tests/quoted-message.json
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
| The quotes waiting on a composer in the main window | `composerQuotes` in the workspace store, keyed by session |
| The quotes on a message that came back to the panel | The draft itself: `quote` parts of `Conversation.draft` |
| Where the pill or the reply field sits, its words and what it refuses | `useQuotedWords`, for both surfaces |
| How quotes are written into a message and read back | `src/conversation/model/quoted-selections.ts`, the only writer and reader |
| Which quotes a Send took | `messageSent`, from the rendered `quoteIds`, checked against the live quotes |
| The quote list of a sent message | The message text itself; the bubble parses it on render |
| A quoted conversation's title and preview | `ConversationTitle` / `ConversationPreview` in nessa-session-view, reading the message's line through `QuotedMessage` |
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
    Composing --> Composing: Eight quotes held or no room in 49,152 bytes / keep the comment, show the limit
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
to 2,000 bytes; an edit that would take the written quotes past 49,152 bytes
is not taken, and the card says the message has no room. The comment is trimmed only when the message is written. Send captures the quote
ids the composer rendered. The store admits the Send only when those ids match
the live quotes and the message text equals the text the format writes from
them, so a stale render cannot send a quote twice or drop one.

A session that is forgotten, rehomed or let go carries its quotes the same way
it carries its images, and a new chat's home composer shows and sends them as a
conversation's composer does. A message sent again (a retry) is sent as its
own text; only the composer's selection is written through the format.

## An element of a page

A page opened from a chat, with that chat at its side, offers Select element.
The picked element joins the same composer as a quote of kind `element`, with a
picture of the page when one was read in time. The quote and its picture come
and go together; when a refused message is let go, the picture returns beside
what the composer already holds, within the message's image limits. The pop-up decides whether picking is offered; the browser only
adds, edits and removes through the target it is handed.

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> Pointing: Select element
    Pointing --> Commenting: Element picked and held by the composer
    Pointing --> Pointing: No room on the message / say so, add nothing
    Commenting --> Pointing: Add to message, Return, Escape, click away, discarded, or the page moved
    Commenting --> Off: Chat hidden or pop-up closed / keep what the message holds
    Pointing --> Off: Escape, Stop selecting, chat hidden or pop-up closed
    class Off start
    class Commenting waiting
```

## In the menu-bar panel

Selecting words opens the reply field over them at once. It does not take the
focus, so Command+C still copies the words; typing a letter or a click goes into
it. Return sends the quote and the reply beside the draft, as `sayBesideDraft`
does for every message that is not the draft, and answers whether the chat took
it.

```mermaid title="A reply in the panel"
stateDiagram-v2
    [*] --> Offered: Person selects words in the chat
    Offered --> [*]: Click elsewhere, Escape, or empty selection
    Offered --> Writing: Type or click the field
    Offered --> Speaking: Press the microphone
    Writing --> Speaking: Press the microphone
    Speaking --> Writing: Return or Done / the words land in the field
    Speaking --> Writing: Escape / the words are left out
    Writing --> [*]: Escape or click elsewhere
    Writing --> Writing: Return, the chat cannot take it / keep the words, the panel says why
    Writing --> Sent: Return / quote and reply, draft untouched
    Sent --> [*]
    class Offered start
```

A message that fails after it was sent stays in the chat and can be sent again,
or put back into the message box, quotes included. There a quote is a part of
the draft: typing replaces the text parts and keeps the rest, so it stays until
it is removed, sent, or taken to a new tab with Command+Return. It shows as a
tile beside attached files; its sheet edits the comment or removes it. A message
read from the gateway is split into quotes and text by the same module, so
sending it again writes the block once.

The field's code loads on the first selection. If it does not load or stops, a
note with Try again and Close takes its place, and the chat stays usable. The
main window does the same through its own `SurfaceBoundary`.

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

An element is written the same way between `<page-element>` and
`</page-element>`. Its first line is its name.

A comment line that would close the block, or words that would open one, gets
a backslash, so every message reads back as exactly what was written. The pill
adds a quote while fewer than 8 are held and the written quotes fit the
gateway's 49,152 bytes; a quote is clipped at 4,000 bytes and a comment at
2,000, with an ellipsis. Writing and reading are O(length of the text).

## Verification

- `quoted-selections.test.ts` round-trips every message built from nine
  awkward pieces (quote markers, escapes, blank lines, block tags) to depth
  two, checks the exact text the format writes, the bounds and the clipping.
- `composer-quotes.test.ts` searches every state the real reducers reach from
  adding up to three quotes, editing, removing, typing, pressing Send with the
  rendered selection, and the Send being admitted or refused and let go. Each
  quote shows at most once, no quote is lost, quotes stay well formed and
  within bounds.
  Removing the id and text checks from `messageSent` fails it. A direct test
  checks forget, let go, rehome and panes carry quotes as they carry images.
- `quoted_message.rs` in nessa-session-view reads the shared cases and checks
  that a quoted message's title and preview are its line, never the tags.
- The eval story `chat-quotes.ts` (QUOTE-002) selects a passage in a real
  window on the mock agent, comments, edits through the card, sends, and
  checks the exact text the agent received and the chip on the sent bubble.
- `pointing.test.ts` searches every state of picking. The eval story
  `page-element-to-chat.ts` (PAGEPOINT-001) picks on a real page, removes one,
  sends from the chat, and checks the exact text the agent received.
- `draft-quotes.test.ts` checks the panel's draft (QUOTE-005): quotes stay while
  typing, go with the words, move to a new tab, and are written once, and a reply leaves
  the draft alone. The
  stories in `panel-quotes.ts` do it in the real panel page, in Chromium and
  WebKit.
- `quote-selection.test.tsx` opens the reply field, types, speaks and sends in it,
  keeps a reply that was not taken, and fails the field's load once: Try again opens it, and
  after Close the next selection loads it afresh.
- The Lightbox flow `quote-selection.states.tsx` shoots each step.

Source review scope: the composer-quote paths above at the recorded revision.
The image and send paths are reviewed on their own pages.
