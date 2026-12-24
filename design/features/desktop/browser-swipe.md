# Feature: Swipe to go back and forward

## User intent

Saurav, 2026-12-24, after the Dia browser: "when we are in our browser view, like swiping left should bring up like back buttons like this subtly, and if we hold on to it, it can bring up like the list of previous pages … Make it go one by one on each kind of like scroll … and it also have some haptic feedback." On the prototype: "it shouldn't go to another page until I let go", "first let that buttons mature on its own show its full form and if i still drag after that point then show me that", and for the list, "if I leave it at a particular tab for like … 2 second, or something that I can arrange myself, then only take it … or when I click on it". Agreed on the last prototype, with the Drop shape: "looks good lets do it". Tracked in #2853.

## Observations and assumptions

- A browser page is a native view above the window's HTML. The drop and the list are HTML over the page's picture, by the [page cover](../../../docs/state/services/desktop/workspace/browser-page-cover.md) menus already use. Until the page is hidden they are held unseen, so a very quick flick may go back before the drop is drawn.
- Only the operating system knows when fingers lift. On macOS a scroll event carries its phase, so the gesture is read there. Linux and Windows keep the Back and Forward buttons.
- Only the page knows whether it can still scroll sideways, or handled the swipe itself. It is asked once per gesture, in the isolated script world the page cannot reach. No answer, or an answer about an older movement, means the page keeps the gesture. A frame from another site is not heard, so a swipe over one stays with the page.
- Back is the direction that brings in what is to the left, as Safari and Chrome read it, so it follows the Mac's natural scrolling setting. When the Mac's own "Swipe between pages" is off, or set to three fingers, Nessa does not take the gesture either.
- A page's own history starts again when a tab is restored, while the tab's kept history does not ([everyday browser](../../../docs/state/services/desktop/workspace/browser-everyday.md)). The trail joins them.

## Primitives

| Primitive | Owner | What it gives |
| --- | --- | --- |
| A trackpad gesture over a native page | `GestureDesk` in `crates/nessa-browser-contracts/src/everyday/gesture.rs`, fed by `src-tauri/src/preview_pane/swipe.rs` | who has the gesture, and its began, moved, lifted and cancelled |
| A tap on the trackpad | `Host::tap` | full, list, row and end |
| A tab's trail | `trail` in `crates/nessa-browser-contracts/src/everyday/trail.rs` | pages back or forward, nearest first, and where each one is |
| What the swipe means | `stepSwipe` in `src/desktop/browser/model/page-swipe.ts` | the arrow, the list, and when a page opens |

## State

Who has the gesture:

```mermaid
stateDiagram-v2
    [*] --> Undecided: fingers go down over a page
    Undecided --> Page: mostly up or down
    Undecided --> Page: the page can scroll or handled it
    Undecided --> Page: lifted with no answer
    Undecided --> Window: the page has nowhere to scroll
    [*] --> Window: fingers go down while the list is open
    Window --> [*]: lifted
    Page --> [*]: lifted
```

What the swipe means:

```mermaid
stateDiagram-v2
    [*] --> Rest
    Rest --> Pull: the swipe came to the window
    Pull --> Rest: let go before the arrow is full
    Pull --> Rest: let go with it full, one page back or forward
    Pull --> List: full, grown, and dragged further
    List --> List: a step up or down, a pointer over a row
    List --> Rest: rested on a row, clicked, or Enter
    List --> Rest: swiped back, clicked outside, Esc, or the page moved
```

## Events and orders

| Event | Rest | Pull | List, fingers down | List, let go |
| --- | --- | --- | --- | --- |
| began | Pull | start again | – | fingers down, the count stops |
| moved sideways | ignored | the arrow follows | against the way in: closes | – |
| moved up or down | ignored | ignored | steps a row | – |
| lifted | ignored | full: go one; else Rest | the count starts | – |
| cancelled | ignored | Rest | the count starts | – |
| the trail arrived late | ignored | no page that way: the arrow never fills | ignored | ignored |
| time passes | – | the arrow grows for 280 ms | – | rested long enough: opens |
| the page moved on its own | – | Rest | Rest | Rest |

Between the page and the native side:

| Order | Outcome |
| --- | --- |
| fingers lift before the page answers | the answer still counts: the swipe begins and lifts at once |
| a new gesture begins before the answer | the late answer names the older gesture and is dropped |
| the pane closes during a gesture | the gesture ends and nothing more is sent for it |
| the list closes while fingers are down | the rest of that gesture is swallowed and does nothing |
| the page navigated after the list was read | the host finds another page at that place and refuses, nothing moves |

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PAGESWIPE-001 | A gesture belongs to the page or to the window for its whole length. The window gets it only when it is sideways and the page has nowhere to scroll that way and did not handle it, or when the list is already open. While the window has it the page hears none of its movement, only that the fingers lifted, and the glide after it goes nowhere. A mouse wheel is never taken. | `crates/nessa-browser-contracts/src/everyday/gesture_tests.rs` (every reachable state) |
| PAGESWIPE-002 | A page that can scroll that way keeps the swipe: the document, or any box under the pointer. So does one that prevented the event, or that says its sideways overscroll goes nowhere. | `src/desktop/browser/browser-swipe-script.test.ts` |
| PAGESWIPE-003 | The arrow shows from the first movement, however slow. Nothing opens while fingers are down. Letting go before the arrow is full does nothing, and letting go with it full moves exactly one page. With no page that way the arrow resists and never fills. | `src/desktop/browser/model/page-swipe.test.ts` (every reachable state) |
| PAGESWIPE-004 | The list opens only by dragging 50 px further after the arrow is full and has had 280 ms to grow. One scroll steps one row. The first row is the nearest page, and the ends hold. | `src/desktop/browser/model/page-swipe.test.ts` |
| PAGESWIPE-005 | Letting go of the list opens nothing by itself. A row opens after resting on that one row for the chosen time, on a click, or on Enter. The count starts at letting go, starts again on every step, and waits while a pointer is over the list or fingers are down. "Only on click" never counts. | `src/desktop/browser/model/page-swipe.test.ts`, `src/desktop/browser/swipe-rest.test.ts` |
| PAGESWIPE-006 | A swipe back the way it came, a click outside, Esc, and the page moving on its own each close the list and change no page. | `src/desktop/browser/model/page-swipe.test.ts` |
| PAGESWIPE-007 | The trail is the page's own history that way, nearest first, then the tab's kept history beyond it, with no page twice at the join. Going to a row goes to that page and no other: if the tab has moved since, nothing happens. The kept history is then on that page and has lost none. | `crates/nessa-browser-contracts/src/everyday/trail.rs`, `src-tauri/src/preview_pane/everyday/tests.rs` |
| PAGESWIPE-008 | The arrow never leaves the drop and stays on its centre: one depth decides both. | `src/desktop/browser/model/drop-shape.test.ts` |
| PAGESWIPE-009 | In the window, a swipe over a live page draws the drop over the page's picture, letting go goes back one page, dragging further opens the list, and resting on the third page opens that page. A trackpad tap is asked for when the arrow fills, when the list opens and on each row. | `spec-test: verification/eval/desktop/stories/browser-swipe-back.ts` |

## Scenarios

- `browser-swipe-back` (`PAGESWIPE-009`)
