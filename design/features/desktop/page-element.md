# Pick an element on a page and say what should change

## User intent

Saurav, 2026-12-30, with a recording of another app's preview: "for browser
that we show inside as artifact in the big modal can we add similar support so
users when debuggin their app can easily see these component select them and
send us to what needs to be fixed?" A person looking at their app in Nessa's
browser presses Select element, sees each element outlined as they point,
clicks one, and types what should change. The element goes onto the chat's next
message with a picture and what an agent needs to find it in the code.

Saurav, the same day, on the first pictures: "I don't want that on every single
browser tab, right? So for something that the agent is working on, you know how
we have that view where it can show like artifacts on the left and chat on the
right. [...] So only on that view I'm on that. And if in the browser view for
some reason we want to select elements, I don't think we should allow that.
That should work like a normal browser for now."

## Scope

In: a page opened from a chat, in the big view, while its chat is at its side.
That is the [link pop-up](link-preview.md).

Out: browser tabs, panes and the right panel, which stay plain browsers. Also
drawing on the page, picking inside a frame of another site, picking in an HTML
artifact, and agents driving the picker.

## Primitives

| Primitive | What it gives | Where |
| --- | --- | --- |
| Point at a page | One browser action, `point {on, keep, taken}`. It turns the picker on or off, says which marks stay and which pick was read last, and answers the one new pick until it is read. | `src-tauri/src/preview_pane/point.rs` |
| Element passage | A quoted passage of kind `element`, written as `<page-element>` in the message's words. Anything that can quote can carry one. | `src/conversation/model/quoted-selections.ts` |
| Element target | Where picks go: the elements held, add, edit and remove. The browser knows no chat, and offers picking only where it is handed a target. | `src/desktop/browser/element-target.ts` |

A page, a simulator or another surface that can name what was picked composes
the last two without the first.

## Who owns what

| Fact | Owner |
| --- | --- |
| What is outlined, and the pick waiting to be read | The picker in the page's isolated world |
| Whether picking is on, which pick's box is open, where each mark sits | `stepPointing` in `src/desktop/browser/model/pointing.ts` |
| The picked elements, their comments and their pictures | The workspace store's composer (`composerQuotes`, `composerImages`); the browser keeps only ids |
| Whether the chat is at the page's side, and so whether the page may be picked from | The pop-up (`link-preview.tsx`) |
| Which numbers stay on the page | Derived: picks whose element is still on the message |
| How an element is written and read back | `quoted-selections.ts`, and `QuotedMessage` for titles, on the same shared cases |

## State

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> Pointing: Select element
    Pointing --> Commenting: an element is picked and the message takes it
    Pointing --> Pointing: the message has no room, say so
    Commenting --> Pointing: Add to message, Return, Escape, click away, discarded, or the page moved
    Pointing --> Off: Escape, Stop selecting, or the chat is hidden
```

The box opens under the click, asks for words, and has the keyboard. The element
shows on the message beside the page, and is sent from there: nothing is added
above or below the page (Saurav: "i dont like the header that has send at the
top"). It has Nessa's one microphone (`SpeakButton`), an Add to message button
once there are words, and a cross at its top that discards the element and its
comment (Saurav, 2026-12-30). Only a refusal is said, in the browser's own notice line.

## Waits and failures

| Wait | Bound | When it fails |
| --- | --- | --- |
| The page's answer to a pick | 1 s | Nothing is added. The page keeps the pick until a look says it was read, so the next look in 500 ms reads it. |
| The component's name and place in the code | 350 ms | The element is added without them. |
| The picture of the page | The snapshot's own bound | The element is added without a picture, as it is when the message has no room for one. |
| The page moved, the chat changed, or picking stopped (and may have started again) while waiting | none | The pick is dropped. |
| The page is left with picking on, and shown again from memory | none | The page lets go of picking as it is left. |
| The message is full | none | A notice under the bar says so, and nothing is added. |

## Rules

- **PAGEPOINT-001**: A page opened from a chat can have that chat at its side, and a local page has it at once. Select element is offered only while it does. While picking, pointing outlines an element and a click picks it without the page getting the click; lists on the page still scroll. A pick opens a box under it with the keyboard in it, and the element shows on the chat's message. Sent from there, the agent reads each element's name, page, component, selector, styles and HTML with the comment, then the words, never what was typed in the page's fields. Escape or hiding the chat ends picking and keeps the big view open, and the page has its clicks back. The same page as a browser tab offers no picking.
  Required scenarios: number-stays, pick-comment-send
- **PAGEPOINT-002**: Everything the page answers is read as untrusted: field by field, on one line each, within bounds, and an answer of another shape is nothing. The marks sent to the page reach it as text, never as code.
  Required scenarios: answer-read, passage-written, marks-reach-the-page-as-text-and-never-as-code, only-an-object-within-bounds-is-an-answer
- **PAGEPOINT-003**: In every order of start, stop, pick, comment, removal and page change, at most one box is open, only for an element still on the message, and nothing is kept once picking is off. A pick read before picking stopped, or before the page moved or loaded again, never reaches the message. Escape ends picking from the browser or the view around it, not from the chat.
  Required scenarios: pointing-states, late-pick, escape
- **PAGEPOINT-004**: An element and its picture come and go together, on a new chat too, and a refused element leaves no picture behind. Its chip shows the picture and the element's name, and its card asks what should change. The two stay together when a message comes back unsent.
  Required scenarios: picture-follows-element, chip-and-card, speak-send-discard

## Trust

The page's own code can read and change its page, so it can lie about what an
element is. It can't pick: only a real press inside the picker does, and the
person sees each element on the message before it is sent. The picker runs in
Nessa's isolated world. The component's name comes from the page's own world,
because React keeps it there, so it is bounded and treated as a hint. What was
typed in fields and editable text, nonces and `srcdoc` are left out of the HTML.

The picture is what the person sees, so it does show what they typed, and the
page's address keeps its query. Both are on the message before it is sent.
Picking is the person's own act on their own message, so no agent permission is
asked: `agentAccess` is about what an agent may read by itself.

## Bounds

A message holds 8 elements and quotes together, within its 49,152 bytes. HTML
is cut at 1,800 characters. The page is asked every 500 ms and on each press,
only while picking is on. Describing an element is O(depth) for the selector and
O(size) for its HTML.

## Checks

| Rule | Check |
| --- | --- |
| PAGEPOINT-001 | `src/desktop/browser/use-pointing.test.tsx` number-stays, component-named; `verification/eval/desktop/stories/page-element-to-chat.ts` pick-comment-send (Chromium and WebKit, the shipped page scripts in a real frame, the exact text the agent received) |
| PAGEPOINT-002 | `src/desktop/browser/browser-point-script.test.ts` answer-read; `src/desktop/browser/model/page-element.test.ts` answer-read, passage-written; `src-tauri/src/preview_pane/point.rs` |
| PAGEPOINT-003 | `src/desktop/browser/model/pointing.test.ts` pointing-states (every reachable state); `src/desktop/browser/use-pointing.test.tsx` late-pick, escape |
| PAGEPOINT-004 | `src/desktop/workspace/adapters/store/session-commands.test.ts` picture-follows-element; `src/desktop/workspace/application/usecases/composer-quotes.test.ts` picture-follows-element; `src/desktop/ui/composer-quotes.test.tsx` chip-and-card, speak-send-discard |

How a passage is written and read back is [QUOTE-001](chat-quotes.md).
