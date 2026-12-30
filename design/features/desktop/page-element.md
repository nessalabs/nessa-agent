# Pick an element on a page and say what should change

## User intent

Saurav, 2026-12-30, with a recording of another app's preview: "for browser
that we show inside as artifact in the big modal can we add similar support so
users when debuggin their app can easily see these component select them and
send us to what needs to be fixed?" A person looking at their app in Nessa's
browser presses Select element, sees each element outlined as they point,
clicks one, and types what should change. The element goes onto the chat's next
message with a picture and what an agent needs to find it in the code.

## Scope

In: every browser view that belongs to a chat (the pop-up over the window, the
right panel's tabs, a project's browser tabs), any `http` or `https` page.

Out: drawing on the page, picking inside a frame of another site, picking in
the panel or on the phone, and agents driving the picker.

## Primitives

| Primitive | What it gives | Where |
| --- | --- | --- |
| Point at a page | One browser action, `point {on, keep}`. It turns the picker on or off, says which marks stay, and answers the one new pick. | `src-tauri/src/preview_pane/point.rs` |
| Element passage | A quoted passage of kind `element`, written as `<page-element>` in the message's words. Anything that can quote can carry one. | `src/desktop/workspace/model/quoted-selections.ts` |
| Element target | Where picks go: a chat's name, the elements it holds, add, edit, remove, and send when it can be sent. The browser knows no chat. | `src/desktop/browser/element-target.ts` |

A page, a simulator or another surface that can name what was picked composes
the last two without the first.

## Who owns what

| Fact | Owner |
| --- | --- |
| What is outlined, and the pick waiting to be read | The picker in the page's isolated world |
| Whether picking is on, which pick's box is open, where each mark sits | `stepPointing` in `src/desktop/browser/model/pointing.ts` |
| The picked elements, their comments and their pictures | The workspace store's composer (`composerQuotes`, `composerImages`); the browser keeps only ids |
| Which numbers stay on the page | Derived: picks whose element is still on the message |
| How an element is written and read back | `quoted-selections.ts`, and `QuotedMessage` for titles, on the same shared cases |

## State

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> Pointing: Select element
    Pointing --> Commenting: an element is picked and the message takes it
    Pointing --> Pointing: the message has no room, say so
    Commenting --> Pointing: Return, Escape, click away, removed, or the page moved
    Pointing --> Off: Escape, Stop selecting, or the view is hidden
```

While picking, a small bar under the page says how many elements the message
holds, with Send and a button to stop. Nothing is added above the page (Saurav,
2026-12-30: "i dont like the header that has send at the top"). The box opens
under the click, asks for words, and has the keyboard.

## Waits and failures

| Wait | Bound | When it fails |
| --- | --- | --- |
| The page's answer to a pick | 1 s | Nothing is added. The page keeps the pick, and the next look in 500 ms reads it. |
| The component's name and place in the code | 350 ms | The element is added without them. |
| The picture of the page | The snapshot's own bound | The element is added without a picture. |
| The page moved, or the chat changed, while waiting | none | The pick is dropped. |
| The message is full | none | The bar under the page says so, and nothing is added. |
| Send is refused | none | The bar says it was not sent, and the elements stay on the message. |

## Rules

- **PAGEPOINT-001**: While picking, pointing outlines an element and a click picks it without the page getting the click; lists on the page still scroll. A pick opens a box beside the element with the keyboard in it. Send from the browser sends a message that holds only picked elements, and the agent reads each one's name, page, component, selector, styles and HTML with the comment, never what was typed in the page's fields. Escape closes the box, then ends picking, then closes the pop-up, and the page has its clicks back.
  Required scenarios: pick-comment-send
- **PAGEPOINT-002**: Everything the page answers is read as untrusted: field by field, on one line each, within bounds, and an answer of another shape is nothing. The marks sent to the page reach it as text, never as code.
  Required scenarios: answer-read, passage-written, marks-reach-the-page-as-text-and-never-as-code, only-an-object-within-bounds-is-an-answer
- **PAGEPOINT-003**: In every order of start, stop, pick, comment, removal and page change, at most one box is open, only for an element still on the message, and nothing is kept once picking is off.
  Required scenarios: pointing-states
- **PAGEPOINT-004**: An element and its picture come and go together, on a new chat too, and a refused element leaves no picture behind. Its chip shows the picture and the element's name, and its card asks what should change.
  Required scenarios: picture-follows-element, chip-and-card

## Trust

The page's own code can read and change its page, so it can lie about what an
element is. It can't pick: only a real press inside the picker does, and the
person sees each element on the message before it is sent. The picker runs in
Nessa's isolated world. The component's name comes from the page's own world,
because React keeps it there, so it is bounded and treated as a hint. Values of
fields, nonces and `srcdoc` are left out of the HTML.

## Bounds

A message holds 8 elements and quotes together, within its 49,152 bytes. HTML
is cut at 1,800 characters. The page is asked every 500 ms and on each press,
only while picking is on. Describing an element is O(depth) for the selector and
O(size) for its HTML.

## Checks

| Rule | Check |
| --- | --- |
| PAGEPOINT-001 | `verification/eval/desktop/stories/page-element-to-chat.ts` pick-comment-send (Chromium and WebKit, the shipped page scripts in a real frame, the exact text the agent received) |
| PAGEPOINT-002 | `src/desktop/browser/model/page-element.test.ts` answer-read, passage-written; `src-tauri/src/preview_pane/point.rs` |
| PAGEPOINT-003 | `src/desktop/browser/model/pointing.test.ts` pointing-states (every reachable state) |
| PAGEPOINT-004 | `src/desktop/workspace/adapters/store/session-commands.test.ts` picture-follows-element; `src/desktop/ui/composer-quotes.test.tsx` chip-and-card |

How a passage is written and read back is [QUOTE-001](chat-quotes.md).
