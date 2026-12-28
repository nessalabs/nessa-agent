# Feature: Swipe to go back and forward

## User intent

Saurav, 2026-12-24, after the Dia browser: "when we are in our browser view, like swiping left should bring up like back buttons like this subtly, and if we hold on to it, it can bring up like the list of previous pages … Make it go one by one on each kind of like scroll … and it also have some haptic feedback." On the prototype: "it shouldn't go to another page until I let go", "first let that buttons mature on its own show its full form and if i still drag after that point then show me that", and for the list, "if I leave it at a particular tab for like … 2 second, or something that I can arrange myself, then only take it … or when I click on it". Agreed on the last prototype, with the Drop shape: "looks good lets do it". And on speed: "if it's a quite quick swipe users do, like we don't need to show that full thing coming in. It can just be like quick. But if they pull it out slowly, and then we can show them that." Tracked in #2853.

## Observations and assumptions

- A browser page is a native view above the window's HTML. The drop and the list are HTML over the page's picture, by the [page cover](../../../docs/state/services/desktop/workspace/browser-page-cover.md) menus already use. Until the page is hidden they are held unseen, so a very quick flick may go back before the drop is drawn.
- Only the operating system knows when fingers lift. On macOS a scroll event carries its phase, so the gesture is read there. Linux and Windows keep the Back and Forward buttons.
- Only the page knows whether it can still scroll sideways, or handled the swipe itself. It is asked once per gesture, in the isolated script world the page cannot reach. No answer, or an answer about an older movement, means the page keeps the gesture. A frame from another site is not heard, so a swipe over one stays with the page.
- Back is the direction that brings in what is to the left, as Safari and Chrome read it, so it follows the Mac's natural scrolling setting. When the Mac's own "Swipe between pages" is off, or set to three fingers, Nessa does not take the gesture either.
- A page's own history starts again when a tab is restored, while the tab's kept history does not ([everyday browser](../../../docs/state/services/desktop/workspace/browser-everyday.md)). The trail joins them. The page's own history is the truth for every page this view opened, and what the tab kept from before the view stands on each side of it. Pages are never matched by address, because sites redirect, rewrite their address, and are visited twice. Back, Forward and a swipe all take their step from this one trail, on the native side. One step inside a view that never loaded a kept page is the view's own step, because only the view knows which pages a script added by itself and passes over them. On Linux and Windows the page's own history cannot be listed, and Back and Forward work as before.

## Primitives

| Primitive | Owner | What it gives |
| --- | --- | --- |
| A trackpad gesture over a native page | `GestureDesk` in `crates/nessa-browser-contracts/src/everyday/gesture.rs`, fed by `src-tauri/src/preview_pane/swipe.rs` | who has the gesture, and its began, moved, lifted and cancelled |
| A tap on the trackpad | `Host::tap_trackpad` | full, list, row and end |
| A tab's trail | `Trail` in `crates/nessa-browser-contracts/src/everyday/trail.rs`, one per page view | pages back or forward, nearest first, and where each one is |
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
    Undecided --> Window: sideways, while the arrow is still drawn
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
    List --> Rest: swiped back, clicked outside, Esc, focus left, or its pages changed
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
| the page moved on its own | – | ignored, the step starts from the new page | Rest, if the list no longer holds | Rest, if the list no longer holds |
| an address was opened, or the pane closed or went out of view | – | Rest | Rest | Rest |

Between the page and the native side:

| Order | Outcome |
| --- | --- |
| fingers lift before the page answers | the answer still counts: the swipe begins and lifts at once |
| a new gesture begins before the answer | the late answer names the older gesture and is dropped |
| the pane closes during a gesture | the window is told it was cancelled, and nothing more |
| a second swipe begins while the arrow leaves | it is the window's at once, though the page is still hidden behind its picture |
| a second step is taken before the first page came | it starts from the page the first one is going to |
| the first page never came | the next step starts from the page still there |
| the page redirects, or rewrites its address | it takes the place of the one asked for, and Back leaves it |
| a kept page is loaded | the pages opened until then stand after or before it, and are loaded when gone to |
| the person clears the browsing history | every tab keeps only the page it shows |
| two tabs are on their way at once | each lands by itself |
| the list closes while fingers are down | the rest of that gesture is swallowed and does nothing |
| the page navigated after the list was read | the host finds another page at that place and refuses, nothing moves |

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PAGESWIPE-001 | A gesture belongs to the page or to the window for its whole length. The window gets it only when it is sideways and the page has nowhere to scroll that way and did not handle it, when the arrow of the last one is still drawn, or when the list is already open. Up or down is the page's unless the list is open. While the window has it the page hears none of its movement, only that the fingers lifted, and the glide after it goes nowhere. A mouse wheel is never taken. | `crates/nessa-browser-contracts/src/everyday/gesture_tests.rs` (every reachable state) |
| PAGESWIPE-002 | A page that can scroll that way keeps the swipe: the document, or any box under the pointer. So does one that prevented the event, or that says its sideways overscroll goes nowhere. | `src/desktop/browser/browser-swipe-script.test.ts` |
| PAGESWIPE-003 | The arrow shows from the first movement, however slow. Nothing opens while fingers are down. Letting go before the arrow is full does nothing, and letting go with it full moves exactly one page. A swipe that has lasted less than 220 ms shows only a small part of the drop, so a quick one goes back at once and leaves at once. Held longer, the drop springs out to where the fingers are. With no page that way the arrow resists and never fills. | `src/desktop/browser/model/page-swipe.test.ts` (every reachable state) |
| PAGESWIPE-004 | The list opens only by dragging 50 px further after the arrow is full, shown whole, and has had 280 ms to grow. One scroll steps one row. The first row is the nearest page, and the ends hold. | `src/desktop/browser/model/page-swipe.test.ts` |
| PAGESWIPE-005 | Letting go of the list opens nothing by itself. A row opens after resting on that one row for the chosen time, on a click, or on Enter. The count starts at letting go, starts again on every step, and waits while fingers are down, or while a pointer that moved onto the list is still on it. Scrolling takes over from the pointer. "Only on click" never counts. | `src/desktop/browser/model/page-swipe.test.ts`, `src/desktop/browser/swipe-rest.test.ts` |
| PAGESWIPE-006 | A swipe back the way it came, a click or focus anywhere else, and Esc each close the list, change no page and close nothing under it. The keys are the list's only while it has focus. It also closes when the tab's pages that way are no longer the ones it shows, when an address is opened, and when the pane closes. | `src/desktop/browser/model/page-swipe.test.ts`, `verification/eval/desktop/stories/browser-swipe-back.ts` |
| PAGESWIPE-007 | The trail is the pages this view opened, as its own history has them, then what the tab kept from before the view, nearest first. A link pop-up kept as a tab keeps its pages. Going to a row goes to that page and no other: if the tab has moved since, nothing happens. The kept history is then on that entry, even when the address appears twice, and has lost none. Back, Forward and one swipe go to the first row. | `crates/nessa-browser-contracts/src/everyday/trail_tests.rs` (every order of six events), `src-tauri/src/preview_pane/everyday/tests.rs` |
| PAGESWIPE-008 | The arrow never leaves the drop and stays on its centre: one depth decides both. | `src/desktop/browser/model/drop-shape.test.ts` |
| PAGESWIPE-009 | In the window, a swipe over a live page draws the drop over the page's picture, letting go goes back one page, five quick swipes one after another go five pages, dragging further opens the list, and resting on a row opens that page. A trackpad tap is asked for when the arrow fills, when the list opens and on each row. | `spec-test: verification/eval/desktop/stories/browser-swipe-back.ts` |

## Scenarios

- `browser-swipe-back` (`PAGESWIPE-009`)
