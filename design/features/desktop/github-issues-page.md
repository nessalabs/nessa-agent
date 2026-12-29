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
- **GHPAGE-007**: An agent reads the files a pull request changes in parts, each with its lines when it asks for them. Every part names the version the guide is saved with, and one read while the pull request moved on is refused.
  Required scenarios: none
- **GHPAGE-008**: An agent saves a guide to a pull request. One that names files or lines the change does not have is refused with the reason. A pull request with more files than GitHub lists takes no guide. One written for older commits, or for another base branch, is refused with the version to write for. A guide saved while an agent wrote for older commits never replaces a newer one. Saving needs the same yes as an agent's other tools, and an agent-started turn cannot give it. The guide stays on the gateway's machine, is not sent to GitHub, and goes when the chat that wrote it is deleted.
  Required scenarios: none
- **GHPAGE-009**: The app reads the latest guide saved for a pull request, and is told whether it was written for the commit and the base branch it shows.
  Required scenarios: none
- **GHPAGE-010**: Guide offers to create a guide where there is none and to update one written for earlier commits. Only a press starts an agent, in a chat of its own on this computer, and the pull request stays open. While that agent works no second one can be started. While it works, waits for the person, or has stopped without a guide, Guide leads to its chat, and so does Overview when it shows a guide written for earlier commits. When it ends, the guide it saved is shown, or Guide says that the agent stopped. A guide that could not be read is not called missing.
  Required scenarios: a-guide-asked-for-in-the-app, a-guide-asked-for-in-the-app-webkit

## Plan

- [x] `eval` Story over `github-issues-preview.html`, which draws the page in a
  window surface with a stand-in gateway.
- [x] `unit` The policy in the window's and the panel's Tauri configuration.
- [x] `model` Joining parts and what each file shows:
  `src/desktop/github-issues/model/pull-changes.ts`, with no I/O.
- [x] `sample` Pull requests with code in the sample workspace, one of 271 files,
  answered in parts through the real adapter.
- [x] `eval` Story over the app's own window page and the sample workspace.
- [x] A guide to a pull request, written when a person asks for one.
- [x] `model` What Guide says and offers for each state of the guide and its
  agent: `src/desktop/github-issues/model/pull-guide.ts`, with no I/O.

## Verification

- GHPAGE-001: `verification/eval/desktop/stories/github-issues-page.ts`
- GHPAGE-002: `a packaged window keeps the inline styles its policy allows` in
  `scripts/desktop/config.test.mjs`
- GHPAGE-003, GHPAGE-005: `verification/eval/desktop/pull-request-code.ts`, a
  story each, run in Chromium and WebKit
- GHPAGE-004, GHPAGE-006: `src/desktop/github-issues/adapters/github-feed-gateway.test.ts`
  and `src/desktop/github-issues/model/pull-changes.test.ts`
- GHPAGE-007, GHPAGE-008: `crates/nessa-changes/tests/domain/pull.rs`,
  `crates/nessa-changes/tests/application/service.rs`,
  `crates/nessa-gateway-work/tests/github_methods.rs` and
  `crates/nessa-server/tests/composition/pull_guide.rs`
- GHPAGE-009: `crates/nessa-gateway-sessions/tests/changes.rs`
- GHPAGE-010: `src/desktop/github-issues/model/pull-guide.test.ts`,
  `src/desktop/github-issues/adapters/store/guide-writer.test.ts`, and
  `verification/eval/desktop/pull-request-code.ts`, run in Chromium and WebKit
