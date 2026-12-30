---
id: desktop-workspace-browser-tab-preview
title: Show a browser tab's card and its sound
kind: statechart
status: implemented
sourceRevision: "6f1b323c0086e34f8558b04bc5a09cee0dcb3efe"
parent: desktop-workspace
summary: Resting the pointer on a browser tab behind the front one shows a card
  with the page's title, its host and a picture of the page, and a tab whose
  page plays sound shows a speaker. The native page owns its address, title and
  sound; the window reads them and keeps a picture only from the latest request
  for the address it still knows.
sources:
  - docs/state/tla/services/desktop/workspace/BrowserTabPreview.tla
  - src/desktop/model/hover-card.ts
  - src/desktop/issues/model/tab-pages.ts
  - src/desktop/issues/ui/browser-tab.tsx
  - src/desktop/issues/ui/kept-pages.tsx
  - src/desktop/issues/ui/browser-tab-card.tsx
  - src/desktop/issues/ui/page-row-card.tsx
  - src/desktop/issues/ui/tab-strip.tsx
  - src/desktop/browser/browser-surface.tsx
  - src/desktop/browser/browser-view.tsx
  - src/desktop/browser/browser-viewport.ts
  - src/desktop/browser/left-pages.ts
  - src/desktop/browser/model/left-page.ts
  - src/desktop/browser/page-cover.ts
  - src-tauri/src/preview_pane.rs
  - src-tauri/src/preview_pane/snapshot.rs
  - src-tauri/src/browser-page.js
  - src-tauri/src/browser-probe.js
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserTabPreview.tla
  config: tla/services/desktop/workspace/BrowserTabPreview.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T04:48:24.794Z
  config: tla/services/desktop/workspace/BrowserTabPreview.cfg
  modelDigest: 7d68a1a7cd1314f7fe21e8d6c610ebcefead11cc3c983be231eab4e3de83dc4a
  states: 1124
  held:
    - TypeOK
    - CardBehindFront
    - ClosedForgotten
    - PictureIsThePage
    - LatestPicture
  broke: []
  unchecked: []
---
# Show a browser tab's card and its sound

A project's tab row ([project-tabs](project-tabs.md)) can hold browser tabs.
Each one is a native web view the window places over its slot. Two things
help tell them apart without switching to them:

- **A card.** Resting the pointer on a browser tab that is not in front shows
  a small card under it: the page's title, its host with the site's icon, and
  a picture of the page. The front tab shows no card, since its page is on
  screen already.
- **A speaker.** A tab whose page is playing sound shows a speaker, front or not. The card shows it too, and so does the sidebar row of
  the place the tab is in.

A browser tab is labelled with its page's title once the page has one, else
its host.

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| The page's address, title and sound | the native page | a `read` every 800ms while shown, every 1s while hidden (every 5s after half a minute without sound) |
| A picture of the page | the native page | a `snapshot`, answered with a PNG or JPEG data URL |
| The colour at the page's top edge | the native page; the header's tint is changed only by `stepTint` (`src/desktop/browser/model/page-tint.ts`) | the same `read`, asked for at once when the shown page says its top may have changed; see [the header's colour](../../../../../design/features/desktop/browser-page-tint.md) |
| Which request a picture answers | the browser surface (`asked`, `navigation`) | stamped on the request, checked on the reply |
| A tab's address, sound and picture, for its card and speaker | the window's kept pages (`ui/kept-pages.tsx`), for every project and Recents row at once, changed only by `stepTabPages` (`model/tab-pages.ts`) | `moved` from each location report, `pictured` from `onPicture`, `gone` from `onPageGone`, sent where the browser view lets its native page go |
| Whether a card is open, waiting or warm | the tab strip (`stepCard` in `src/desktop/model/hover-card.ts`) | pointer, timer and tab events |

The window never guesses a page's address or sound.
A tab keeps a picture only while it is of the address the tab is on. When the
native page goes away for any reason (its tab closes, a read fails, the tab
is parked, or a cloud page's connection closes), the browser view reports it
gone from the one place that lets the page go, and the tab forgets its
address, speaker and picture at once; the model's `Close` covers all of
these. `tab-pages.test.ts` runs random
orders of these events. A hidden page is still
read, because its tab shows its sound and its title. A hidden read that fails
lets the page go without a failure screen, and showing the tab loads it again;
a shown one that fails shows the failure screen. A parked tab
(one whose native view was let go to make room) has no page and
reports no sound.

A page let go to make room is pictured once more, whole, just before it goes,
and `src/desktop/browser/left-pages.ts` keeps that picture with the bar's
color, for the ten pages let go last. When the tab is shown again, the
picture stands where the page will be and the bar starts in that color, until
the page paints over it. The picture goes when the page moves to another
address, when its tab is left, or after ten seconds. Signing out of all sites
forgets every picture. When a page may still go once it is pictured is in
[the feature](../../../../../design/features/desktop/browser-tab.md).

On macOS a new native view is see-through until its page first paints
(`painted`, sent by `src-tauri/src/browser-page.js`) or has loaded, so what
stands behind it, that picture or the window's own color, shows instead of
WebKit's gray or white. Until then it answers a `snapshot` with no picture.

## The card

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Wait: pointer rests on a tab behind the front (not warm)
    Idle --> Shown: pointer rests on a tab behind the front (warm)
    Wait --> Shown: 500ms pass
    Wait --> Idle: pointer leaves, a tab is selected, the tab closes
    Shown --> Idle: pointer leaves, a tab is selected, the tab closes
    Idle --> Idle: 400ms after the last card (no longer warm)
```

The card's surface is opaque from its first frame, since it covers a
picture of the page; only its contents fade in, over 140ms. Once one card has shown, moving straight to the next tab opens its card at
once and without motion, the same as tooltips. `hover-card.test.ts` drives
random runs of every event and checks that a card only ever names an open tab
behind the front one.

A row in the sidebar's Recents that is one web page alone has a card of its own
(`src/desktop/issues/ui/page-row-card.tsx`). It follows the same `stepCard` with
no front row, so every row can have one, and waits 1.5 seconds instead of 500ms.
Its card has buttons the pointer must reach, so a row or a card that loses the
pointer sends `leave` only after 160ms, and not while the card's bookmark card is
open. Its rules are in
[bookmarks](../../../../../design/features/desktop/browser-bookmarks.md).

## The picture

A shown page is pictured 1.2s after it settles on a new address, again every
15s while it stays in front, and when the pointer starts resting on a tab (so
the page in front has a recent picture). The picture a tab leaves the front
with is the one its card shows. Each reply is kept only if:

1. it answers the latest request from that page (`asked`),
2. the page has not moved since the request (`navigation`): a visit and
   every move a read finds start a new generation, so a page that went from
   A to B and back to A drops a picture taken of the first A, and
3. its address is the address the window knows now.

Anything else is stale and dropped. When a read finds the page on a new
address, the old picture is dropped with it, so a card never shows one page's
picture under another page's title.

## The page under a card

The native page is drawn above the window's HTML, so nothing can sit over it.
While a card overlaps the page in front, the page is swapped for a full-size
picture of itself taken at that moment, drawn exactly where the page is, and
only then hidden; the card shows after that. When the card goes, the page is
shown again before the picture is removed. The swap and its model are
[keep the page still under a card or menu](browser-page-cover.md). The card's
own small picture is not used for this.

A chat's card ([its rules](../../../../../design/features/desktop/chat-hover-card.md))
follows the same `stepCard`, with a `parting` state because the pointer can go into
it, and holds the page still in the same way.

## Model

`BrowserTabPreview.tla` models one browser tab beside the lead with two
addresses and two numbered requests. Its invariants:

- **CardBehindFront**: a card shows only for an open tab behind the front.
- **ClosedForgotten**: a closed tab keeps no picture and no speaker.
- **PictureIsThePage**: the picture kept is of the page the window knows: its
  address, and no earlier visit to that address (the model counts the moves
  the window has read).
- **LatestPicture**: only the reply to the latest request is kept.

Six negative controls (`scripts/state-docs/probes/browser-tab-preview.mjs`)
remove one guard each and each breaks the invariant it protects.

## Platforms

| | Picture | Sound |
| --- | --- | --- |
| Linux (WebKitGTK) | `snapshot` of the visible region, scaled to 480px PNG | `is_playing_audio` |
| macOS (WKWebView) | `takeSnapshotWithConfiguration` at 480px, JPEG | WebKit's `_isPlayingAudio`, asked only where the view answers it; otherwise no speaker |
| Windows (WebView2) | `CapturePreview` as JPEG | `IsDocumentPlayingAudio` |

The native answer covers the whole web view, its frames included, and it is
the only answer: the window never adds a guess of its own from the page's
scripts, so a page that keeps an audio context running in silence shows no
speaker.
