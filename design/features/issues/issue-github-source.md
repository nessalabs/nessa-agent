# Issues: a project that takes its issues from GitHub

## User intent

Each project takes its issues from Nessa (the default) or from GitHub;
with GitHub, GitHub owns the issue and Nessa owns the agents, decisions and
updates on it (Saurav, 2026-11-29). The source is chosen in New project and
can be changed in the project's settings, and a GitHub mirror is read only
(Saurav, 2026-11-29, Issues feature notes). Nessa writes back to GitHub only
comments and reactions, through the built-in GitHub provider (Saurav,
2026-12-17, #2283); there is one mirror per GitHub issue, a renamed repository keeps its mirrors,
nobody in Nessa can edit a mirror's title or text, and a person cannot open a
top-level Nessa issue in a GitHub project, though a sub-issue under a mirror
is allowed (issue-source-sync: `docs/state/services/gateway/issue-source-sync.md`;
issue-tree: `docs/state/services/gateway/issue-tree.md`).

The sync follows what GitHub changed since it last looked and only that:
GitHub closing an issue closes its mirror, reopening reopens it, and a close
or reopen Nessa made stands until GitHub moves again; an issue GitHub no
longer lists closes its mirror only on the evidence of a full scan
(provider-mirror-sync: `docs/state/services/gateway/provider-mirror-sync.md`).
The sync runs in the built-in GitHub provider, which pages by GitHub's own
cursors and update times, and an issue the old sync mirrored keeps its id at
the switch (provider-cutover: `docs/state/services/gateway/provider-cutover.md`).
Changing the source moves on at once, and a sync of the old setting never
writes into the new one (issue-source-sync). One calm line under the
project's name says how the syncs stand (issue-source-sync).

An issue can link GitHub pull requests and issues; its page shows one quiet
chip and a side sheet of that work, read only through the gateway's GitHub
sign-in by a person in the issue's owner, never by an agent; GitHub owns
every one of those facts (issue-linked-work:
`docs/state/services/gateway/issue-linked-work.md`; issues-github-sheet:
`docs/state/services/desktop/workspace/issues-github-sheet.md`).

## Requirements

- **IGH-001**: In a project that takes its issues from GitHub, opening a top-level issue is refused and the window offers no New task, while a lead's split under a mirror opens a sub-issue.
  Required scenarios: github-project-refuses-a-top-level-issue, split-under-a-mirror-opens-a-sub-issue
  Tier: pr
- **IGH-002**: A sync gives each GitHub issue one mirror, open in Todo with nobody on it; GitHub closing it closes the mirror (Done, or Canceled when not planned); a close or reopen made in Nessa stands through later syncs until GitHub moves; and a person or a thread editing a mirror's title or text is refused.
  Required scenarios: github-issue-gets-one-mirror, github-close-closes-the-mirror, nessa-close-survives-the-next-sync
  Tier: pr
- **IGH-003**: The project's settings switch its issues to a GitHub repository, and the line under the project's name says how its syncs stand: syncing, synced some time ago, not connected with Connect, can't read the repository with Choose repository, or the last good time while retrying, with the issues kept as they were.
  Required scenarios: switch-to-github-shows-synced, unreadable-repository-says-it-cannot-read, failed-sync-keeps-the-last-good-time
  Tier: full
- **IGH-004**: An issue linked to GitHub shows a chip with its first pull request, a roll-up mark and how many more links it has; the chip opens a side sheet with each pull request's title, state, checks and reviews and the linked GitHub issues, Escape closes it with focus back on the chip; a merged pull request shows who merged it and no checks; and a reference in a comment is a quiet link to the issue on GitHub.
  Required scenarios: chip-opens-the-sheet-of-linked-work, merged-pull-request-shows-who-merged-it, comment-reference-links-to-github
  Tier: full
- **IGH-005**: Linked GitHub work is read only by a person in the issue's owner holding the gateway's GitHub sign-in: with no sign-in the answer is not connected and carries no data; while GitHub's rate limit holds, the answer is the held read marked not fresh with when to retry; and a GitHub event for a linked repository tells the open issue page once so it asks again.
  Required scenarios: signed-out-reads-no-linked-work, rate-limited-answer-is-not-fresh, webhook-tells-the-open-page
  Tier: pr
- **IGH-006** [model]: In the model of New project, arming, runs and source changes between two repositories, a project has one mirror per GitHub issue, a run writes mirrors of a repository only while the project takes its issues from it, synced for the current setting follows a read of it, nothing syncs into a project never made, every listed project has its source, no top-level Nessa issue opens in a GitHub project, and no trigger is left unread.
  Model rules: gateway-issue-source-sync#OneMirrorEach, gateway-issue-source-sync#NoCrossRepoWrite, gateway-issue-source-sync#MarkMatchesRead, gateway-issue-source-sync#NoWriteWithoutProject, gateway-issue-source-sync#VisibleHasSource, gateway-issue-source-sync#NoOwnTopLevelInTrackedProject, gateway-issue-source-sync#NoLostTrigger
  Tier: pr
- **IGH-007** [model]: In the models of the provider's pages, scans, removals, moves and revocation, and of the switch from the old sync, each provider item keeps one issue id for good, a mirror closes only on a removal or a full scan's evidence, a cursor is never ahead of what was saved, a caught-up scope matches GitHub, and an issue the old sync mirrored is adopted only at its own address and keeps its id across a transfer.
  Model rules: gateway-provider-mirror-sync#IdsAreStable, gateway-provider-mirror-sync#KnownKeepsItsId, gateway-provider-mirror-sync#RemovalOnlyFromEvidence, gateway-provider-mirror-sync#CursorNeverAhead, gateway-provider-mirror-sync#CaughtUpMatchesUpstream, gateway-provider-cutover#AdoptOnlyOwn, gateway-provider-cutover#IdsKeptAcrossMoves, gateway-provider-cutover#LegacyIdsKept
  Tier: pr
- **IGH-008** [model]: In the model of GitHub's facts moving with or without a webhook, the rate limit, sign-out and sign-in, at most one fetch runs per issue, a held read is from the current sign-in, no fetch starts while the rate limit holds, a changed read always has a notice on its way, and a read taken before the last webhook is never fresh; the window's sheet drops what it held on a refusal and never goes back to an older read.
  Model rules: gateway-issue-linked-work#SingleFlight, gateway-issue-linked-work#GenerationFence, gateway-issue-linked-work#BudgetRespected, gateway-issue-linked-work#NoLostInvalidation, gateway-issue-linked-work#WebhookHonoured, gateway-issue-linked-work#AnswerHonoursWebhook, desktop-workspace-issues-github-sheet#RefusalHasNoData, desktop-workspace-issues-github-sheet#ReadAtMonotone, desktop-workspace-issues-github-sheet#NoLostInvalidation
  Tier: pr

## Chaos envelope

All rules here run against the fake GitHub.

- IGH-002: gateway restart mid-sync (a trigger lost in the restart is made
  up by the first timer; issue-source-sync); fake GitHub deleting an issue
  before the scan's place, and answering 404 for a lost repository
  (provider-mirror-sync). Nightly.
- IGH-003: fake GitHub refusing, not answering, or rate-limiting
  (issue-source-sync, "What the window shows").
- IGH-005: rate limit; sign-out while a fetch runs (issue-linked-work).

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| issues-board.mjs source | the project's settings change its issues to a GitHub repository, and the bar stops offering New task | IGH-003 switch-to-github-shows-synced, IGH-001 github-project-refuses-a-top-level-issue | window, fake GitHub |
| issues-github.mjs chip | a linked issue shows its first pull request, a roll mark and how many more links | IGH-004 chip-opens-the-sheet-of-linked-work | window, fake GitHub |
| issues-github.mjs references | owner/repo#n in a comment is a quiet link to github.com, never a pill | IGH-004 comment-reference-links-to-github | window |
| issues-github.mjs sheet, escape | a 440px sheet with each pull request's title, meta, checks and footer and the linked issues; passing checks folded, running open; Escape returns focus to the chip | IGH-004 chip-opens-the-sheet-of-linked-work (sizes and folding are mock parity) | window, fake GitHub |
| issues-github.mjs merged | a merged pull request shows no checks, only who merged it | IGH-004 merged-pull-request-shows-who-merged-it | window, fake GitHub |
| issues-github.mjs console | no console error | run-level check, not a rule | window |

## Assumptions for Saurav

- Passing checks start folded and running checks start open in the sheet
  (old issues-github check). No source states it. Rule or mock parity?
