# Feature: Links pop up first

## User intent

Saurav, 2026-12-22: "For any links that users click inline … when they first click it, when they're in a website, or just in general, it shows up as this pop-up view. And if they wanna make it expanded, then it gets expanded as a tab. If not, it just closes so that it's easier to browse." On a website, "only the ones that go on a different site to start with". "Things are separate in 3-pane view or project view. So we should think about that and manage that properly." Tracked in #2447.

## Observations and assumptions

- A browser page is a native view drawn above the window's HTML. A page under the pop-up is swapped for its picture first, by the [page cover](../../../docs/state/services/desktop/workspace/browser-page-cover.md) that menus already use. The pop-up's own page is inside the pop-up, so the pop-up is not something drawn over it.
- One pop-up belongs to the window, whichever arrangement it is in. Only where a kept page goes differs, and the arrangement answers that.

| | Project view | Three-pane view and sessions in the sidebar |
| --- | --- | --- |
| Keep | Open as a tab: a tab of the project shown, or of a new General space when none is | Open in panel: a tab of the focused chat's right panel; not offered with no chat focused |
| Beside | Open Beside: a pane of the tab shown, where one fits ([browser tab split](browser-tab-split.md)) | not offered: the panel is beside the chat already |

- Two hosts are the same site when their registrable names match. The page's own script has no public suffix list, so it takes the last two labels, or three under a shared second level of a country domain such as `co`, `com` or `org` (`bbc.co.uk`). Where that guess is too wide (`a.github.io`, `b.github.io`), the link opens in place as it did before.
- Once a person clicks inside the pop-up's page, keys go to that native page and not to the window. The page's script hands on the two keys the pop-up answers. A frame inside the page keeps its keys.
- A page that handles a click itself keeps it: the script reads a click after the page has, and leaves one the page prevented.
- A chat in an ordinary web browser window has no native views, so its links stay as they were.
- Saurav, 2026-12-29, with a recording of another browser's peek: "expand the window and go back to the same link it came from nice animation we should put that in our browser quick peek thing". There the clicked link grows into the page's window, and closing shrinks the page back onto that link.
- A native page cannot be scaled or faded with the window's HTML, so only HTML ever flies: the page is drawn once the pop-up is still, and closing flies a copy of the pop-up holding the page's picture.
- A link clicked inside a web page or in an artifact hands on its address only, so there is no place to fly from or back to.
- Saurav, 2026-12-30: what an agent is working on opens "on the left and chat on the right". The pop-up is the kit's `FocusView`, as artifacts are, with the chat its link came from at its side. A local address opens with the chat showing; any other address opens without it, and a button shows it. A page that no chat opened has no such button.
- Links in Settings and other dialogs are not inline and still go to the default browser.

## State

One owner for what the pop-up shows, `stepPreview` in `src/desktop/browser/model/link-preview.ts`, held by the workspace slice.

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: a link to another site, or any chat link
    Open --> Open: the page moves, or another link replaces it
    Open --> Closed: closed, Esc, a click outside
    Open --> Kept: tab, panel or beside
    Kept --> [*]: the page belongs to its tab
```

One owner for the live page as it changes hands, `stepHandover` in `src/desktop/browser/model/page-handover.ts`.

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Offered: the pop-up is kept
    Offered --> Held: the pop-up's view lets go
    Held --> None: the tab takes the page
    Held --> None: nothing took it in time, the page is closed
    Offered --> None: withdrawn, or the tab came and found no page
```

One owner for whether the pop-up may fly and when the live page may be drawn, `stepFlight` in `src/desktop/browser/model/link-flight.ts`. It lives as long as its pop-up, so an answer meant for an earlier pop-up cannot reach a later one, and an answer after closing changes nothing.

```mermaid
stateDiagram-v2
    [*] --> Opening: the link can be seen
    [*] --> Open: no link to fly from, or reduced motion
    Opening --> Open: landed, the live page may be drawn
    Opening --> Flying: closed, turns round where it is
    Opening --> Closed: closed before it moved, or the link is gone
    Open --> Leaving: closed, ask for the page's picture
    Open --> Closed: closed, but the link is gone
    Leaving --> Flying: picture drawn and live page hidden
    Leaving --> Closed: no picture within 300 ms, or closed again
    Flying --> [*]: a copy lands on the link
    Closed --> [*]
```

The pop-up itself is closed the moment `Flying` starts: the keyboard is back on the link and the window takes clicks while the copy, which nothing can press, finishes its way.

| While | This happens | Then |
| --- | --- | --- |
| Opening | a live browser page lies under the pop-up | it keeps still and unseen until that page is pictured, then grows |
| Opening | close asked after it has started to grow | the copy starts from the size reached, the live page is never drawn |
| Opening, Open or Leaving | kept as a tab, panel or pane | the flight stops, the live page goes to its tab |
| Leaving | the picture is late, fails, or a sign-in window is open over the page | closes at once |
| Leaving | close asked again | closes at once |
| Opening or Flying | the link runs over several lines | the page flies to and from the clicked line without a copy of its words, fading over it, and the link stays drawn in its paragraph |
| Flying | another link is clicked | the new pop-up opens above the copy |
| Flying | a browser page lies under the pop-up | it stays pictured until the copy has landed |

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| LINKPOP-001 | A plain click on a web link in a chat, a task or an artifact opens the pop-up. Command-click opens it as a tab, or in the panel; in an artifact, whose editor hands on only the address, it pops up too. A click with another button or modifier, a link to a file, a link inside this app, and a click something already handled are left alone. | `src/desktop/browser/model/link-click.test.ts` |
| LINKPOP-002 | On a web page, a plain click on a link to a different site opens the pop-up and the page stays where it is. A link to the same site, one the page handled itself, a download, a link that is not to the web, a link too long for the page to hand on, and a link in a frame are left alone. | `src/desktop/browser/browser-page-script.test.ts`, `src-tauri/src/preview_pane/everyday/tests.rs` |
| LINKPOP-003 | At most one pop-up is open, it shows the link clicked last, and an event of an earlier pop-up changes nothing. A pop-up from a private page is private, and stays private once kept. A page belongs to the chat its link came from, which is the one that reaches a cloud address. | `src/desktop/browser/model/link-preview.test.ts` (every reachable state), `src/desktop/browser/browser-viewport.test.ts`, `src/desktop/workspace/adapters/store/link-commands.test.ts` |
| LINKPOP-004 | A kept page is the same live page: it has exactly one owner at every step, is never closed after it was taken, and is closed when nothing takes it. Keeping always makes a tab of its own, and an offer serves only the pop-up that made it. An open sign-in sheet moves with it. A pop-up that showed a page through a cloud port loads again where the person had got to, at its cloud address if it has one, because the port closes with the pop-up. | `src/desktop/browser/browser-handover.test.tsx`, `src/desktop/browser/model/link-preview.test.ts`, `src/desktop/browser/model/page-handover.test.ts` (every reachable state), `src/desktop/issues/adapters/store/page-panes-root.test.ts` |
| LINKPOP-005 | In the project view a chat link pops up over the chat, and a link a web page opens pops up over that page, a link inside the pop-up stays in it, Open as a tab shows that page as the project's front tab without loading it again, Open Beside puts it in a pane, and Esc, Close and a click outside each leave the chat as it was. | `spec-test: verification/eval/desktop/stories/link-preview-project.ts` |
| LINKPOP-006 | In the three-pane view the same pop-up offers Open in panel, which shows the page as a tab of that chat's right panel without loading it again. | `spec-test: verification/eval/desktop/stories/link-preview-panes.ts` |
| LINKPOP-007 | Escape and command-Enter pressed inside the pop-up's page close it and keep it, as they do from its bar, and the keyboard returns to the window. The page hands on no other key, and keeps one it handled, one held down, one used while composing text, and Escape while something is full screen. | `src/desktop/browser/browser-page-script.test.ts`, `src-tauri/src/preview_pane/everyday/tests.rs`; driven by LINKPOP-005's story |
| LINKPOP-008 | The pop-up grows out of the clicked link, and Close, Esc and a click outside shrink it back onto that link where the link now is. The live page is never drawn while anything flies. Closing halfway turns round from the size reached. With the link out of sight or gone, no picture of the page in time, or reduced motion, it opens and closes without flying. | `src/desktop/browser/model/link-flight.test.ts` (every reachable state), `src/desktop/browser/browser-viewport.test.ts`, `src/desktop/browser/overlay-hold.test.ts`, `src/desktop/workspace/adapters/dom/link-flight.test.ts`, `src/desktop/workspace/ui/link-preview/use-link-flight.test.tsx`; `spec-test: verification/eval/desktop/stories/link-preview-flight.ts`, `verification/eval/desktop/stories/link-preview-flight-webkit.ts` |
| LINKPOP-009 | A pop-up opened from a chat can show that chat at its side, and does so at once for a local address. | `spec-test: verification/eval/desktop/stories/page-element-to-chat.ts`, `src/desktop/workspace/ui/chat-views/chat-views.test.tsx` |

## Scenarios

- `link-preview-project-view` (`LINKPOP-005`)
- `link-preview-three-panes` (`LINKPOP-006`)
- `link-preview-flight`, `link-preview-flight-webkit` (`LINKPOP-008`)
