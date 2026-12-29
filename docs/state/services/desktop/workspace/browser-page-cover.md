---
id: desktop-workspace-browser-page-cover
title: Keep the page still under a card or menu
kind: statechart
status: implemented
sourceRevision: "4951413c1288fdcb0915363034fc9d889af62b46"
parent: desktop-workspace
summary: The native page is drawn above the window, so anything shown over it is
  hidden underneath. Before a tab card or the browser's More menu shows, the
  page is swapped for a full-size picture of itself taken at that moment, and
  only then hidden; when the card goes, the page is shown again before the
  picture is removed. Nothing on screen moves.
sources:
  - docs/state/tla/services/desktop/workspace/BrowserPageCover.tla
  - src/desktop/browser/page-cover.ts
  - src/desktop/browser/page-cover.test.ts
  - src/desktop/browser/overlay-hold.ts
  - src/desktop/browser/use-page-cover.ts
  - src/desktop/browser/page-cover-image.tsx
  - src/desktop/browser/browser-surface.tsx
  - src/desktop/browser/popup-window.tsx
  - src/desktop/browser/browser-viewport.ts
  - src/desktop/browser/browser-menu.tsx
  - src/desktop/browser/page-swipe.tsx
  - src/desktop/issues/ui/browser-tab.tsx
  - src/desktop/issues/ui/browser-tab-card.tsx
  - src/desktop/issues/ui/tab-strip.tsx
  - src-tauri/src/preview_pane.rs
  - src-tauri/src/preview_pane/snapshot.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserPageCover.tla
  config: tla/services/desktop/workspace/BrowserPageCover.cfg
modelCheck:
  sourceRevision: "706dabe10318444bb78d035d18fcd5e87e2ac40c"
  checker: tlc-1.7.4
  date: 2026-12-17T14:26:02.873Z
  config: tla/services/desktop/workspace/BrowserPageCover.cfg
  modelDigest: a192c601d4d4f4b6f20dc4ab42f3c1c443afb5517d7458570f3b4bfb9a4f27d3
  states: 1121
  held:
    - TypeOK
    - NeverBlank
    - OverlaySeenOverHiddenPage
    - PaintingIsCurrent
    - LatestPicture
  broke: []
  unchecked: []
---
# Keep the page still under a card or menu

A browser tab's page is a native web view placed over its slot, above all
of the window's HTML. A tab card ([browser tab preview](browser-tab-preview.md)),
the browser's More menu, the Downloads sheet or the Clear browsing data
dialog drawn over the page would be hidden under it, so while one overlaps the
page the page has to be hidden.

Before this page, the slot then showed the card's thumbnail: a 480px picture
up to 4s old, stretched to the slot. The page went blurry, shifted where its
layout had moved since, or went blank when no picture was fresh. That was the
movement seen when resting on a tab.

Now the swap is exact. The window asks the page for a full-size picture taken
now, draws it where the page is, waits until it has painted, hides the native
page, and only then lets the overlay be seen. When the overlay goes, the
native page is shown first and the picture removed after.

A window the page opened itself, such as a sign-in, is framed in HTML over the
page ([a site's own window](../../../../../design/features/desktop/browser-popup-window.md)).
Its frame is one more overlay, so the page under it stays pictured and hidden
for as long as that window is open, and runs on. The window's own view is
covered the same way, by the same hook, when a menu comes over its frame.

A page inside a dialog, such as the link pop-up, is covered only by what is
drawn after that dialog. What the dialog stands over never hides it. While a
tab or a pane is dragged, the drag's shield covers the whole window, so every
page shown is pictured and the card and the drop outline stay visible over it.

The link pop-up uses the same swap to close
([links pop up first](../../../../../design/features/desktop/link-preview.md)).
Asking its page to `leave` counts as an overlay that never goes, and answers
once the page is covered, or bare. While the pop-up itself is flying it carries
`data-page-flight`, and `browserPlace` gives its page no place. It starts to
move only when no page beneath holds it: `whenFree` in `overlay-hold.ts` waits
for the last hold on it to end. The copy that
flies back to the link is a `[data-browser-card]`, so a page under it stays
pictured until it has landed.

## Who owns what

| Fact | Owner | How it changes |
| --- | --- | --- |
| Where the cover is in the swap | `stepCover` in `page-cover.ts`, one per native view: a tab's page, and each window a page opened | `over`, `prepare`, `pictured`, `failed`, `painted`, `hidden`, `refused`, `shown`, `moved`, `reset` |
| The native request each state needs | `usePageCover` (`use-page-cover.ts`), once per request number and try | `snapshot {full: true}`, `place null`, `place bounds` |
| Which overlays are over the page | `browserPlace` in `browser-viewport.ts`, the one judge | every dialog, menu, list box and `[data-browser-card]` that intersects the slot, answered as the list of those elements |
| Whether those overlays may be seen yet | `holdOverlays` (`overlay-hold.ts`) | a surface names the overlays `browserPlace` found while its cover holds; each carries `data-browser-held` (opacity 0) until no surface names it |
| The page's picture | the native page | a full-size `snapshot`: PNG on Linux, JPEG on macOS and Windows |

So a card, the More menu, the Downloads sheet, the Clear browsing data
dialog and the drop of a [swipe between pages](../../../../../design/features/desktop/browser-swipe.md)
are all held the same way, by the same list that decides the page must
be swapped. Each of them tells the surfaces it opened or closed
(`useBrowserOverlay`), so the swap starts on the same frame instead of on the
next 100ms check.

## The swap

```mermaid
stateDiagram-v2
    [*] --> Live
    Live --> Asking: overlay came, or pointer on a tab or More (ahead)
    Live --> Painting: overlay came with a ready picture under 1.5s old
    Asking --> Painting: the latest picture came, of the same document
    Asking --> Bare: no picture in 800ms
    Painting --> Hiding: the picture painted
    Hiding --> Covered: the page is hidden
    Covered --> Revealing: the overlay went
    Hiding --> Revealing: the overlay went
    Bare --> Revealing: the overlay went
    Revealing --> Live: the page is shown
    Revealing --> Asking: the overlay came back while showing
    Painting --> Asking: the page moved to a new document
```

- **Asking** issues one `snapshot {full: true}` for the request number
  `ask`. A reply counts only if it answers the latest `ask` and the page has
  not moved since (same generation); anything else is dropped.
- **Painting** draws the picture at the page's own bounds and zoom, with
  `object-fit: fill`. The image's `load`, then `decode()`, then two animation
  frames mark it painted.
- **Bare** is the fallback when no picture arrives in 1.5s, or the picture
  cannot be drawn (an image error, or no paint in 1.5s): the page is hidden
  without a picture for that moment, as before.
- A picture taken ahead, on pointer-enter of a tab, More or Downloads, serves
  the next overlay for 1.5s if the page has not moved. It is painted under a
  new request number, so a paint report still coming from an earlier image of
  the same picture is dropped.
- A place request the native side refuses (`set_bounds` or `set_visible`
  fails) is never taken as done. The state stays where it is, keeping its
  picture and holding its overlays, and after 500ms (`retryMs`) the same
  request is sent again under the next try number, if the state still needs
  it. A refused show therefore keeps the picture on screen until the page is
  really back, and a refused hide keeps the overlay held while the page may
  still be on top of it.

`page-cover.test.ts` runs 600 seeded random worlds of 120 steps each, with
answers arriving late and in order, the page moving and overlays coming and
going at any time, and checks the same rules as the model.

## Model

`BrowserPageCover.tla` models one surface, two request numbers, two
documents (one move), two images put in the slot, the native view, and the
snapshot replies, place replies and decode reports in flight, each arriving
late. A place request can be refused, and is then asked again if the state
still needs it. A decode report makes the page painted only if it is from the image in
the slot; the window acts on it when it names the request being painted.
1,121 distinct states. Its invariants:

- **NeverBlank**: once the page is hidden, outside the no-picture fallback,
  its picture has painted.
- **OverlaySeenOverHiddenPage**: an overlay the surface has been told about
  is let through only once the page is hidden.
- **PaintingIsCurrent**: a picture being painted is of the page's current
  document.
- **LatestPicture**: the picture drawn answers the latest request.

Eight negative controls (`scripts/state-docs/probes/browser-page-cover.mjs`)
each remove one guard, and each breaks the invariant it protects. Not
modeled: `reset`, which happens when the tab leaves the front, where the page
is hidden for that reason; it moves the request number on, so every late
reply is dropped. A page already covered stays covered through it, with nothing
in flight, so a tab left with a site's own window open returns with its picture.

## Platforms

| | Full-size picture |
| --- | --- |
| Linux (WebKitGTK) | `snapshot` of the visible region, PNG, not scaled |
| macOS (WKWebView) | `takeSnapshotWithConfiguration` with no snapshot width, JPEG |
| Windows (WebView2) | `CapturePreview`, JPEG |
