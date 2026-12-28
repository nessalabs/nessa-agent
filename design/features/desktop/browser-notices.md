# Feature: One notice at a time in the browser view

## User intent

Saurav, 2026-12-25: the browser's banners should take the page's colour like the bar above them, look better, never stack up, and be closable. "This site is blocked." must not stand over a site that loaded.

## Observations and assumptions

- "This site is blocked." showed over doordash.com because WebKit asks about every frame through the same hook as the page itself, and the page makes frames with no address of their own (`about:blank`). The refusal was one of those, not the site.
- The page is a native view placed over the page slot, and the window reads the slot's place every 100 ms while the page is shown, so a notice that takes or gives back room moves the page with it. The notice's height is not animated, because the native page can't follow an animation frame by frame.
- A read says how many times a passkey was asked for in this view, so the host counts the asks and the window shows each one once.
- A refusal can arrive before the read that notices the new address, so a notice outlives the first two reads after it (one of them may have been under way already), even when they find a new address.

## State

One owner, `stepNotice` in `src/desktop/browser/model/browser-notice.ts`, for what the browser itself has to say. Above it in the same place come questions that wait for an answer: a site's permission question, then an agent's question. Below it come the site's remembered answers.

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Said: something is refused or fails
    None --> Passkey: a page asks for a passkey
    Said --> Passkey: a page asks for a passkey
    Passkey --> Said: something is refused or fails
    Said --> None: closed, or another page
    Passkey --> None: closed, or another page
```

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| BROWSERNOTICE-001 | The newest notice replaces the one before it. One ask for a passkey is shown once, whatever is read or opened after it. Another page clears a notice, except one that arrived within the last two reads. | `src/desktop/browser/model/browser-notice.test.ts` (every reachable state) |
| BROWSERNOTICE-002 | Only one line shows under the bar, in the page's colour and ink, with a Dismiss button unless it asks a question. The page slot takes back the room once it closes. | `spec-test: verification/eval/desktop/stories/browser-one-notice-chromium.ts`, `verification/eval/desktop/stories/browser-one-notice-webkit.ts`, `src/desktop/browser/browser-view.test.tsx` |
| BROWSERNOTICE-003 | A site's or an agent's question takes no click for its first half second in the place, so a press meant for what was there before does not answer it. | `src/desktop/browser/browser-notices.test.tsx` |
| BROWSERNOTICE-004 | Closed remembered answers come back when an answer changes, when another site is opened, or on Reload, so Reset stays reachable. | `src/desktop/browser/browser-notices.test.tsx` |

What a refusal says is [BENF-006 and BENF-007](browser-enforcement.md); the passkey sentence is [BRENT-005](browser-enterprise-auth.md).

## Scenarios

- `browser-one-notice-in-page-color-chromium`, `browser-one-notice-in-page-color-webkit` (`BROWSERNOTICE-002`): open a coloured page that asks for a passkey, make a refusal arrive, count what shows, close it, and measure the page slot before, during and after.
