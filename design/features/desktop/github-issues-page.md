# The GitHub issues page

## User intent

A person opens an issue from the list of their repositories' issues and reads
it as GitHub shows it: its diagrams and tables fit the page and can be read in
the light and the dark scheme, and a diagram opened large leaves the window's
own buttons free.

Sources:

- [The gateway's reads of GitHub](../../../docs/state/services/gateway/github-reads.md)
- What the gateway tells the page: WORKAREA-019 and WORKAREA-045 in
  [Work area](../gateway/work-area.md)

## Requirements

- **GHPAGE-001**: A diagram in an opened issue is drawn in its scheme's colors and no wider than the text beside it. Opened large, it stays below the titlebar row. Escape closes it and leaves the issue open. The page names each repository whose open issues it doesn't all show.
  Required scenarios: a-diagram-in-an-opened-issue
- **GHPAGE-002**: The window's policy lets a page's own inline styles apply, as it is written, so a diagram keeps its colors in the installed app.
  Required scenarios: the-policy-as-written

## Plan

- [x] `eval` Story over `github-issues-preview.html`, which draws the page in a
  window surface with a stand-in gateway.
- [x] `unit` The policy in the window's and the panel's Tauri configuration.

## Verification

- GHPAGE-001: `verification/eval/desktop/stories/github-issues-page.ts`
- GHPAGE-002: `a packaged window keeps the inline styles its policy allows` in
  `scripts/desktop/config.test.mjs`
