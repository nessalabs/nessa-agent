# The GitHub issues page

## User intent

A person opens an issue from the list of their repositories' issues and reads
it as GitHub shows it: its diagrams and tables fit the page and can be read in
the light and the dark scheme, and a diagram opened large leaves the window's
own buttons free. From an opened pull request they go to its code, in the view
chats use for changes, and come back to the pull request.

Sources:

- [The gateway's reads of GitHub](../../../docs/state/services/gateway/github-reads.md)
- What the gateway tells the page: WORKAREA-019 and WORKAREA-045 in
  [Work area](../gateway/work-area.md)

## Requirements

- **GHPAGE-001**: A diagram in an opened issue is drawn in its scheme's colors and no wider than the text beside it. Opened large, it stays below the titlebar row. Escape closes it and leaves the issue open. The page names each repository whose open issues it doesn't all show.
  Required scenarios: a-diagram-in-an-opened-issue
- **GHPAGE-002**: The window's policy lets a page's own inline styles apply, as it is written, so a diagram keeps its colors in the installed app.
  Required scenarios: the-policy-as-written
- **GHPAGE-003**: The Code row of an opened pull request tells the lines added and deleted. Pressing it puts the pull request's changed files in the review view in its place. Closing that view shows the pull request again, with Code focused. A file GitHub sent no lines for, or only the first lines of, says so. The lines told are those of the whole pull request, also while its files still arrive. The page says when files with changed lines are missing from the list.
  Required scenarios: a-large-pull-request-read-in-the-app, a-large-pull-request-read-in-the-app-webkit
- **GHPAGE-004**: The files shown belong to one commit. When the pull request moves on between two parts, all of them are read again; one that keeps moving is refused with that reason.
  Required scenarios: none
- **GHPAGE-005**: A line number of any length stays inside its column, in the unified and the split view.
  Required scenarios: a-large-pull-request-read-in-the-app, a-large-pull-request-read-in-the-app-webkit
- **GHPAGE-006**: A file marked as reviewed is open to review again once its change differs. Where its whole change is not known, any new commit reopens it.
  Required scenarios: none

## Plan

- [x] `eval` Story over `github-issues-preview.html`, which draws the page in a
  window surface with a stand-in gateway.
- [x] `unit` The policy in the window's and the panel's Tauri configuration.
- [x] `model` Joining parts and what each file shows:
  `src/desktop/github-issues/model/pull-changes.ts`, with no I/O.
- [x] `sample` Pull requests with code in the sample workspace, one of 271 files,
  answered in parts through the real adapter.
- [x] `eval` Story over the app's own window page and the sample workspace.
- [ ] A guide to a pull request, written when a person asks for one.

## Verification

- GHPAGE-001: `verification/eval/desktop/stories/github-issues-page.ts`
- GHPAGE-002: `a packaged window keeps the inline styles its policy allows` in
  `scripts/desktop/config.test.mjs`
- GHPAGE-003, GHPAGE-005: `verification/eval/desktop/pull-request-code.ts`, a
  story each, run in Chromium and WebKit
- GHPAGE-004, GHPAGE-006: `src/desktop/github-issues/adapters/github-feed-gateway.test.ts`
  and `src/desktop/github-issues/model/pull-changes.test.ts`
