# Feature: Browser header takes the page's colour

## User intent

Saurav, 2026-12-21: with a web page open, the browser's header and address box should be exactly the colour beneath them, so the header and the page read as one surface.

## Observations and assumptions

- The page is a native view drawn over the window, so only the page itself knows its colour. The read that already answers its title and icon answers its colour too, every 800 ms while shown and every second while hidden. A shown page also says when its top may have changed, and is read then (`BROWSERTINT-006`).
- The read runs inside the visited page, so its canvas follows that page's origin and CORS rules. Only a small raster icon, the title and the colour ever cross back into the header.
- The colour is the one painted at the page's top edge, so it follows a fixed header and the scroll position. Where a picture, gradient or video covers most of that edge, no style names its colour, so the host reads the painted pixels themselves (`BROWSERTINT-007`); on Windows, where it can't, the page's `theme-color` stands in, then its background. A dark page that names no colour, and a page that has shown nothing yet and set none, answer none; a page that is still loading answers as soon as it shows something. Not seen by the read: a colour painted by `::before`/`::after`, by an element that ignores the pointer, or inside a closed shadow root; what lies under it answers instead.
- A reply for an earlier address never reaches the window: the host drops a read whose address moved, and the window drops one whose navigation or owner moved.
- The page chooses the colour, so nothing it sends is used but six hex digits, and the text over it is picked by contrast, never by the page.

## State

One owner, `stepTint` in `src/desktop/browser/model/page-tint.ts`.

```mermaid
stateDiagram-v2
    [*] --> None
    [*] --> Tinted: a page let go to make room is shown again
    None --> Tinted: a read answers a colour
    Tinted --> Tinted: a read answers a colour (takes it)
    Tinted --> Tinted: the same page answers none (kept)
    Tinted --> Held: another page answers none
    Held --> Tinted: a read answers a colour
    Held --> None: another page answers none for the third read on the clock
    Held --> Held: another page answers none to a read it asked for
    Tinted --> None: the page is gone
    Held --> None: the page is gone
```

### When a page is read

One owner, `stepReads` in `src/desktop/browser/model/page-reads.ts`. The page's
script (`src-tauri/src/browser-page.js`) says `repainted` in the frame its top
changes, and once more when it has been still for ten frames. It sends no
colour: the same read stays the only one that answers it.

The script looks at what covers the top edge (each layer's colour, fade and
picture, down to the first opaque one) once a frame, but only after something
that could change it: an element or attribute changed, a transition or
animation began, or one of the events below. It stops after ten frames with no
change, once no animation or transition is running at the top, so a page at rest costs nothing, and a page that is busy elsewhere is
looked at but never read.

| What happened | A look sees it | The page asks for a read |
| --- | --- | --- |
| A layer, its colour, fade, picture or place changed | yes | in that frame |
| A fade is running at the top | yes, in every frame | in every frame, up to 60 in a row, then 20 a second |
| A scroll; an animated picture at the top (a filter, say); a picture, transition or animation finished there; the page is built, loaded, shown again, or paints first | not always | in the next frame, at most every 100 ms |
| Anything else changed | no difference | no |

A change no element or event tells of (a hover that repaints the top, or one
inside a closed shadow root) waits for the clock. A read the page asked for is
a `glance`: it answers the same but leaves the browsing history alone, so
a glance writes nothing.

| While | The clock asks | The page asks | The read answers |
| --- | --- | --- | --- |
| Nothing is read | read | read | cannot happen |
| A read runs | read again after it, as the clock's | read again after it | done |
| A read runs and one waits | the waiting one becomes the clock's | the waiting one stands | start the waiting one |

A hidden tab has its own read every second, outside this. A page that is hidden, closed or moved on is not read for an ask, and an answer
that arrives after any of these is dropped.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| BROWSERTINT-001 | The header's colour is one its page reported last; an answered read shows at once; another page's colour is held for at most two unanswered reads on the clock, however many the page itself asks for, so moving between pages does not flash; a page that is gone, signed out of included, leaves none. | `src/desktop/browser/model/page-tint.test.ts` (every reachable state) |
| BROWSERTINT-002 | The header's ink is black or white, whichever contrasts more, and is 4.5:1 or better on every colour; quieter text (the page's title) is 72% of it where that still reads at 4.5:1 on the shaded address box, else all of it, with the box shaded away from the ink. | `src/desktop/browser/model/page-tint.test.ts` |
| BROWSERTINT-003 | The header, address box and, where there is no tab strip, the sidebar's button, with the sidebar hidden, take the page's colour and its ink, and the titlebar's Add is a solid pill of that ink with its label in the opposite one, with no line under the header and Back clear of the sidebar's button; a page that answers no colour gives the header back to the app, where Add is the same solid pill in the app's own ink. | `spec-test: verification/eval/desktop/stories/browser-header-page-color-chromium.ts`, `verification/eval/desktop/stories/browser-header-page-color-webkit.ts` |
| BROWSERTINT-004 | The read answers the colour painted at the page's top edge, and a page that breaks the colour read still answers its title and icon. | `spec-test: verification/eval/desktop/stories/browser-page-top-color-chromium.ts`, `verification/eval/desktop/stories/browser-page-top-color-webkit.ts` |
| BROWSERTINT-005 | The host passes on a colour only when it is `#` and six hex digits. | `src-tauri/src/preview_pane/page_color.rs` |
| BROWSERTINT-006 | When the top of the shown page changes, for whatever reason in the table above, the header follows without waiting for the clock, the same way there and back: the page asks for a read in the next frame and once more when it is still, and asks for none while its top stays the same; every ask is answered by a read that began after it, one at a time. | `src/desktop/browser/model/page-reads.test.ts` (every reachable state), `src/desktop/browser/browser-page-script.test.ts`, `src-tauri/src/preview_pane/everyday/tests.rs`, `spec-test: verification/eval/desktop/stories/browser-header-follows-page-chromium.ts`, `verification/eval/desktop/stories/browser-header-follows-page-webkit.ts` |
| BROWSERTINT-007 | Where a picture covers the page's top edge, the header takes the colour most of that edge is painted in, or its mean when no colour holds a third of it, never the background behind the picture. | `src-tauri/src/preview_pane/page_color.rs`; that the read tells a picture apart: `spec-test: verification/eval/desktop/stories/browser-page-top-color-chromium.ts`, `verification/eval/desktop/stories/browser-page-top-color-webkit.ts` |

## Scenarios

- `browser-header-takes-page-color-chromium`, `browser-header-takes-page-color-webkit` (`BROWSERTINT-003`): open a dark page, hide the sidebar, then open a light page, then one that answers no colour, and read the header's, address's and Add's computed colours.
- `browser-page-top-color-read-chromium`, `browser-page-top-color-read-webkit` (`BROWSERTINT-004`): run the host's own probe script in pages with a plain, layered, see-through, pictured and broken top edge, and in pages that show something but have not finished loading.
- `browser-header-follows-page-chromium`, `browser-header-follows-page-webkit` (`BROWSERTINT-006`): change the top of three pages six times each, one that scrolls to a gray body, one that recolours its fixed header 50 ms after a scroll, and one that opens and closes a box over itself, with the host's own page and probe scripts, and time the header each way; then scroll steadily and count the reads.
