---
id: desktop-workspace-browser-everyday
title: Restore tabs, list a download, and remember a site's answer
kind: statechart
status: proposed
summary: After a restart each tab gets its own back and forward stack back. A
  finished download is listed once, and a failed one is not listed as saved. A
  permission answer is stored for the site that was asked, and that site is not
  asked again.
sourceRevision: "a4ea311a940789b29f9691b49cf1d8ff9359b7fa"
parent: desktop-workspace
sources:
  - design/features/desktop/browser.md
  - docs/state/tla/services/desktop/workspace/BrowserEveryday.tla
  - src/desktop/browser/browser-surface.tsx
  - src/desktop/browser/browser-residency.ts
  - src/desktop/browser/browser-address.ts
  - src-tauri/src/preview_pane.rs
  - src-tauri/src/preview_pane/everyday/store.rs
  - crates/nessa-browser-contracts/src/everyday/journal.rs
  - src-tauri/src/preview_pane/everyday/view_trail.rs
  - crates/nessa-browser-contracts/src/everyday/trail.rs
  - src/desktop/issues/ui/project-history.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserEveryday.tla
  config: tla/services/desktop/workspace/BrowserEveryday.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-12T21:15:26.963Z
  config: tla/services/desktop/workspace/BrowserEveryday.cfg
  modelDigest: acc75709f9147e2082057b4e6521c88ba991cd0922a81bf4c43117f2bca10c93
  states: 235
  held:
    - TypeOK
    - HistoryRestored
    - DownloadListed
    - AnswerIsPerSite
    - PromptRemembered
  broke: []
  unchecked: []
---
# Restore tabs, list a download, and remember a site's answer

This is the everyday browser on top of the kept profile: tabs that come back
with their back and forward history, a downloads list, and a permission
prompt that remembers the answer per site. The feature file is
[In-app browser](../../../../../design/features/desktop/browser.md).

The three owners are followed one at a time. `mode` is chosen in the initial
state and never changes, so a history step, a download and a permission answer
do not interleave. The model checks safety only. A restored window, a finished
download and an answered prompt are places the chart can rest, so deadlock
checking is off.

The stacks record a length and a cursor, up to three visits (`MaxVisit = 3`).
They do not record URLs. The download is one slot and a count. The permission
prompt covers two sites.

## History

The desktop tab owns the stacks. Visit, back and forward act on the front
tab. A new visit drops the entries that were ahead of the cursor. Switching
tabs exchanges which stack is front. Suspending saves both stacks. Restoring
copies each tab's own saved stack back.

```mermaid
stateDiagram-v2
    [*] --> Browsing
    Browsing --> Browsing: visit, back, forward, or switch tab
    Browsing --> Suspended: each tab's stack is saved
    Suspended --> Restored: each tab gets its own stack back
```

**HistoryRestored.** A restored window shows each tab's own saved length and
cursor.

A swipe can ask for a tab's trail: the pages one way, nearest first
([Swipe to go back and forward](../../../../../design/features/desktop/browser-swipe.md)).
The native view's own list is the truth for every page that view opened. What
the tab kept from before the view stands on each side of it. The saved stack is
written from the two together, and is what the next view starts from. Loading a
kept page puts a new entry in the native list, so the entries there until then
no longer count, and their pages move to the kept side they now stand on. No
page is matched by its address. Back, Forward and a swipe go to the first row.
In a view that never loaded a kept page, one step is the view's own, which
passes over pages a script added by itself. A step counts from the page on its way, and from the page still there once that
one failed. A row's request names the URL it expects there, so a tab that has
moved since refuses it. On Linux and Windows the native list is not read: Back
and Forward ask the native view first and the saved stack after.

The trail also says whether the page shown is a new visit: a page gone back to
or restored is not. The stack keeps the newest 50 pages, or older ones when the
page shown is among them.

A tab's stack is not the profile's history. The history is one journal in
the preview pane (`everyday/journal.rs`): each page the profile opened, with
the wall-clock time it was opened, the newest 2,000 kept and saved with the
profile. Opening the page already at the end again moves its time instead of
adding a row. The address field searches it; the History tab lists it newest
first in pages of 200, searches it, forgets one visit by id, or clears it
(which also empties every tab's stack). Each new visit raises
`nessa://browser-history`, and the History tab reloads on it. A private tab
keeps a journal of its own in memory, never saved and never listed. The
journal is outside this chart: it has one owner and no step that waits.

The journal, the stacks, the saved downloads and the site answers share one
file, `everyday.json`. A damaged one is kept beside the new one as
`everyday.unread.json`, and what could be read of it is carried over. One that
cannot be opened is left alone, and nothing is saved until Nessa opens again.
Clearing the history and signing out remove both, and are refused with a reason
when a file stays (BROWSER-044).

## Downloads

The downloads list owns the slot. A download goes from empty to going, then
to saved or failed. A saved download is listed once. A failed download is not
listed.

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Going: a download starts
    Going --> Saved: it finishes and the list holds it once
    Going --> Failed: it fails and the list does not hold it
```

**DownloadListed.** The saved registry holds at most one row for this
download. That row is present exactly when the download saved, and absent
when it failed. The panel also shows a download that is still saving, or
that failed or was canceled. Those rows are not saved rows.

## Permission answers

The prompt memory owns the answer for each site. Asking is offered when that
site has no answer. The answer, allow or deny, is stored for the site that
was asked. That site is not asked again.

```mermaid
stateDiagram-v2
    [*] --> Quiet
    Quiet --> Asking: this site has no answer
    Asking --> Quiet: the answer is stored for this site
```

- **AnswerIsPerSite.** The answer is recorded for the site that was asked.
- **PromptRemembered.** A site that has been answered keeps that answer, and
  the prompt does not return for it.

## What this model leaves out

Command-click, the context menu, pinning a site, the file upload picker, find,
zoom, print, full screen video, and registering Nessa as the default browser
are BROWSER-012. Searchable history is BROWSER-026. The download prompt,
before a file is listed, is BROWSER-025. Search-with is BROWSER-007. Private
browsing is outside this chart: leaving it does not record the page, and a
link opened from a private page stays private. None of those are states here.

## Negative controls

The probes are `scripts/state-docs/probes/browser-everyday.mjs`. Each one
turns one flag off. The confirming run stays near 235 states, and each control
breaks only the rule it names.

| Control | Rule it breaks |
| --- | --- |
| restore drops the current history entry | HistoryRestored |
| restore shares one history across tabs | HistoryRestored |
| a finished download is listed twice | DownloadListed |
| a failed download is listed as saved | DownloadListed |
| one site's answer is copied onto the other | AnswerIsPerSite |
| a denial is forgotten and the prompt returns | PromptRemembered |
