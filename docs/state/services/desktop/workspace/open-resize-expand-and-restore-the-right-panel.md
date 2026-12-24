---
id: "desktop-workspace-open-resize-expand-and-restore-the-right-panel"
title: "open, resize, expand and restore the right panel"
kind: "statechart"
status: "implemented"
summary: "The right panel belongs to the chat in front and docks when another
  view opens."
parent: "desktop-workspace"
sourceRevision: "876fa6ab4f7606539193681bed0b3ba4634575cd"
sources:
  - "src/desktop/browser/browser-forwards.ts"
  - "src/desktop/workspace/ui/chrome/cloud-browser-source.ts"
  - "src-tauri/src/preview_forward.rs"
  - "crates/nessa-gateway-desk/src/previews/http.rs"
  - "crates/nessa-gateway-desk/src/previews/tickets.rs"
  - "crates/nessa-gateway-desk/src/previews/connections.rs"
  - "src/desktop/browser/browser-view.tsx"
  - "src/desktop/browser/browser-failure.tsx"
  - "src/desktop/browser/browser-surface.tsx"
  - "src/desktop/browser/browser-viewport.ts"
  - "src/desktop/browser/browser-residency.ts"
  - "src/desktop/browser/favicon-cache.ts"
  - "src-tauri/src/browser-favicon.js"
  - "src-tauri/src/preview_pane.rs"
  - "src-tauri/src/preview_pane/linux.rs"
  - "src-tauri/src/preview_pane/lifecycle.rs"
  - "src-tauri/src/preview_pane/content_process.rs"
  - "src-tauri/src/composition.rs"
  - "src-tauri/src/platform/other/mod.rs"
  - "verification/eval/desktop/stories/native-browser-toolbar.ts"
  - "src/desktop/workspace/ui/chrome/right-panel.tsx"
  - "src/desktop/workspace/ui/chrome/right-panel.css"
  - "src/desktop/workspace/ui/layouts/use-workspace-window.ts"
  - "src/desktop/workspace/ui/layouts/workspace-layout.tsx"
  - "src/desktop/workspace/ui/chrome/panel-content.tsx"
  - "src/desktop/workspace/model/chat-panel.ts"
  - "src/desktop/workspace/application/usecases/chat-panel.ts"
  - "src/desktop/workspace/adapters/store/selectors.ts"
  - "src/desktop/model/right-panel.ts"
  - "src/desktop/adapters/window-preferences.ts"
  - "src/desktop/model/right-panel.test.ts"
  - "src/desktop/workspace/ui/layouts/layouts.test.tsx"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.tla
  config: tla/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.cfg
modelCheck:
  sourceRevision: "c5432f75638030f8dfa3941db7a3c8626522be1a"
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:55.281Z
  config: tla/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.cfg
  modelDigest: 8f65239794d99e3abbd5f112ae835e12a00893197c9c5b4e25b60694b7413235
  states: 18
  held:
    - PerChatOwnership
    - FrontOwned
    - OneAppPerChat
  broke: []
  unchecked: []
---
# open, resize, expand and restore the right panel

The right panel is a column beside the panes, in both workspace layouts. Its
toggle at the titlebar's end, or ⌥⌘B, shows and hides it; its edge resizes
it, and dragging that edge far enough right folds it. Whether it is open and
its width are remembered between launches; the panes and side columns fit
the room left beside it.

Each chat has its own panel contents. Widgets and browser pages open as tabs,
or a note says that nothing is open. Chats themselves have no tabs, and a
widget never replaces a chat pane. Changing a panel tab keeps the same chat
in front.

Expanding the panel covers the workspace for that chat. The workspace stays
laid out and inert beneath, while the panel keeps its own tabs or empty note.
⌘N docks the panel and opens the new session in sight. A window command docks
it before acting; bringing another chat or pane, the overview, or a widget
over the window in front docks it too. Escape or Restore brings the columns
back as they were. An Escape a dialog, menu or list takes first is theirs,
and under Settings the window's Escape is Settings'. Expanded is not
remembered. A side rail item's full view hides the panel.

## Browser tabs

Choose **+** in the panel’s tab strip or **Pane Actions → Open Browser Tab** in a conversation. The browser page reaches the panel edges in docked and expanded views. Expanding brings its tab beside the window controls and keeps the page visible above the covered conversation. The tab shows the current website’s host and favicon. While an icon loads, the tab can reuse one from the same origin. The window retains up to 128 KiB of icon and origin strings across at most 64 origins. Recent visits take priority. Back, Forward and Reload precede the address field. Enter an HTTP or HTTPS address, including localhost, and press Return. **More → Open in default browser** opens the current URL in the default browser.

```mermaid
stateDiagram-v2
    [*] --> AddressBar: New browser tab
    AddressBar --> Visible: Visit a website
    AddressBar --> Failed: Cannot create the browser
    Visible --> Failed: Native view or page process fails
    Failed --> Visible: Try again and load succeeds
    Failed --> [*]: Close tab
    Visible --> Hidden: Hide panel or select another tab or chat
    Hidden --> Visible: Show panel with tab selected
    Hidden --> Parked: Five minutes hidden or live-view budget exceeded
    Parked --> Visible: Select tab and reload last URL
    Parked --> [*]: Close tab
    Visible --> Visible: Back, Forward, Reload or open externally
    Visible --> [*]: Close tab
    Hidden --> [*]: Close tab or remove its chat
```

A hidden tab retains its page and history until parked. Ten live webviews share a soft budget per window. When another view needs room, the least recently hidden view parks first. Visible views keep their native webviews. Parking releases Nessa’s native webview. Returning to it reloads the last observed URL with fresh page state and history. Closing the tab sends a command to the desktop event loop, which owns and disposes of its native webview. When the browser fails, its tab shows **Browser failed**. You can keep typing in chat, close the tab, or select **Try again** to create a fresh view. Reloading or destroying the desktop window disposes of the previous document’s native children.

### Preview a cloud dev server

In a conversation on a connected Linux gateway, enter the service’s HTTP address, such as `http://localhost:3000/report?q=1#chart`. The tab’s address bar shows the resulting laptop URL. **More → Open in default browser** opens that same address in the system browser. If another app occupies the requested laptop port, Nessa assigns a free loopback port. A standalone browser tab or a tab in a local conversation opens laptop addresses directly.

```mermaid
stateDiagram-v2
    [*] --> Requested: Enter cloud localhost URL
    Requested --> Unavailable: No authorized service in the worker group
    Requested --> Listening: Gateway admits service and desktop binds loopback
    Listening --> Listening: Another tab shares the listener
    Listening --> Released: Last owning tab closes
    Listening --> Released: Worker ends or connection is lost
    Released --> Requested: Enter the cloud address again
```

Hiding or parking a tab keeps its forward available to the system browser. Closing its last owning tab releases it for both browsers. The remote dev server may continue running. Changing the component’s forwarding source starts a fresh browser session.

[Boat verification screenshot](../../../../../verification/desktop/evidence/browser-pane/boat-preview.jpg)

## Source review scope

The recorded source checkpoint preserves the incoming per-chat widget tabs and
window-command behavior alongside the paired-reader integration. The owning
layout and widget tests and maintained browser checks cover expansion, new
sessions, docking, Escape and restoration. Test execution is reported separately;
this page does not claim native material or performance qualification.

```mermaid
stateDiagram-v2
    [*] --> Closed: no remembered place, or remembered closed
    [*] --> Open: remembered open
    Closed --> Open: toggle or ⌥⌘B / remember open
    Open --> Closed: toggle or ⌥⌘B, or edge dragged past its minimum / remember closed
    Open --> Open: edge dragged / remember width, panes refit
    Open --> Expanded: Expand
    Expanded --> Open: Escape or Restore
    Expanded --> Closed: toggle or ⌥⌘B / remember closed
    Expanded --> Open: other window command / dock before acting
    Expanded --> Open: another chat or view comes in front
    note right of Expanded
        The workspace under it keeps its layout and is inert.
        Only the chat in front's widgets appear in the panel tabs.
        Expanded is local to this window, never remembered.
    end note
```

## Further reading

[Source](../../../../../src/desktop/workspace/ui/chrome/right-panel.tsx) · [Related source](../../../../../src/desktop/model/right-panel.ts) · [Related tests](../../../../../src/desktop/workspace/ui/layouts/layouts.test.tsx)

## Bounded rule model

Two chats and two MCP App widgets check per-chat tab ownership and replacement of the previous app tab. Switching chat restores only its own widget selection. Multiple other-plugin tabs, close-neighbor order, resize/maximize geometry, keyboard focus and app bridge teardown are separate contracts; the app mount owner models teardown. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section remain outside verification.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.
