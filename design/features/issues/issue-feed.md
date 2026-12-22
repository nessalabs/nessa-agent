# Issues: following a project's issues and every project's counts

## User intent

The issues store owns every issue; the window keeps one copy of each
project's issues so the board, the list, the peek and the issue page can draw
them, and nothing else in the window keeps issue facts (issues-view:
`docs/state/services/desktop/workspace/issues-view.md`; #1540). A person
following a project gets every change after the moment they subscribed, in
order and once, each issue as it now stands; the board says Live only when it
holds the whole project; after a dropped connection it picks up where it was;
and when the person loses access the project leaves the screen (issues-view).
When the store is recreated or restored, the window swaps in a fresh copy
whole, never paints an empty board, and never sends a move based on the old
history (issues-store-history:
`docs/state/services/desktop/workspace/issues-store-history.md`).

The Issues sidebar shows every project's open count from one owner-wide feed:
whole lists, never a project the person may not read, nothing once the feed
is refused, and a list never cut to fit (issues-counts:
`docs/state/services/desktop/workspace/issues-counts.md`).

## Requirements

- **IFEED-001**: A project's feed, opened before its pages are read, brings every change after its head as frames that each start where the last one ended, each issue at its latest, so the pages and the frames together hold every issue exactly as it now stands.
  Required scenarios: pages-and-frames-hold-every-issue
  Tier: pr
- **IFEED-002**: A feed that is resumed after a dropped connection carries on from where it was without reading the pages again, and one refused because the person lost access to the project ends, and the project's issues leave the screen.
  Required scenarios: dropped-connection-resumes-where-it-was, lost-access-ends-the-feed
  Tier: pr
- **IFEED-003**: When the store is recreated or restored while the window is away, the board keeps showing its old copy marked as catching up, refuses drags, and swaps in the new copy whole once it is read.
  Required scenarios: recreated-store-swaps-the-copy-whole
  Tier: nightly
- **IFEED-004**: The owner-wide feed sends a whole list of open counts (Todo, Working, Review, Backlog) for every project the person may read that has issues; a new issue changes its project's count, a project the person may no longer read leaves the list, and a refused feed shows no counts.
  Required scenarios: new-issue-is-counted-in-its-project, unreadable-project-leaves-the-list
  Tier: pr
- **IFEED-005** [model]: In the model of pages, frames and one outage (a dropped connection, or an access end followed by the shared board opening again), the window's copy never goes back, never holds a change the store does not have, holds every issue at its latest change whenever it says Live, and holds nothing once its feed was refused.
  Model rules: desktop-workspace-issues-view#NeverBackwards, desktop-workspace-issues-view#HeldIsReal, desktop-workspace-issues-view#LiveIsComplete, desktop-workspace-issues-view#EndedHoldsNothing
  Tier: pr
- **IFEED-006** [model]: In the model of one recreate or restore while the window is away, a copy of the current history holds nothing newer than the store, Live means the current history, no move based on another history is taken, and the board never paints an empty copy.
  Model rules: desktop-workspace-issues-store-history#HeldIsReal, desktop-workspace-issues-store-history#LiveIsCurrentHistory, desktop-workspace-issues-store-history#NoCrossHistory, desktop-workspace-issues-store-history#NoEmptyPaint
  Tier: pr
- **IFEED-007** [model]: In the model of access taken away and given back, drops and refusals, no list names a project the person could not read when it was sent, a refused feed shows nothing, and once quiet the window shows the store's counts and every change of every project the person may read.
  Model rules: desktop-workspace-issues-counts#NoLeak, desktop-workspace-issues-counts#EndedShowsNothing, desktop-workspace-issues-counts#QuietAgrees, desktop-workspace-issues-counts#CardsAgree
  Tier: pr

## Chaos envelope

- IFEED-001, IFEED-004: jitter on client connections (fault proxy delay),
  and slow store. Frames may arrive while pages are in flight (issues-view).
- IFEED-002: client connection dropped and stalled through the fault proxy;
  gateway restart. Nightly for the restart.
- IFEED-003: store recreated, or restored without a new incarnation
  (issues-store-history). Nightly only.

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| stress-steps/issue.mjs | the project's feed, followed from before the hand-off, sends the issue again led by the new thread with the comments counted, each frame starting where the last ended | IFEED-001 pages-and-frames-hold-every-issue (frame contiguity is checked inside it) | gateway only |
| stress-steps/issueSidebar.mjs | a task made in a project is counted in Tasks and in its project from the owner-wide feed | IFEED-004 new-issue-is-counted-in-its-project (the drawn count, in Tasks only, is IBOARD-007) | agent.mock (a second project) |
| stress-steps/issueBoard.mjs | the board goes live | IFEED-001 pages-and-frames-hold-every-issue (Live itself is IFEED-005) | gateway only |

## Assumptions for Saurav

- None beyond the sources: every rule here restates a service doc.
