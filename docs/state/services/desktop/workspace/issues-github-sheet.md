---
id: desktop-workspace-issues-github-sheet
title: Show an issue's linked GitHub work
kind: statechart
status: implemented
parent: desktop-workspace
summary: The issue page's GitHub chip and side sheet read an issue's pull
  requests, checks and linked GitHub issues through the gateway, which keeps one
  in-memory read per issue made by one fetch at a time; the window keeps only
  the newest answer and is told when another read changed what it shows.
sources:
  - docs/state/tla/services/desktop/workspace/GithubSheet.tla
  - src/desktop/issues/model/github-sheet.ts
  - src/desktop/issues/application/usecases/read-github.ts
  - src/desktop/issues/ui/sections/github-chip.tsx
  - src/desktop/issues/ui/github-sheet.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/GithubSheet.tla
  config: tla/services/desktop/workspace/GithubSheet.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T11:31:55.828Z
  config: tla/services/desktop/workspace/GithubSheet.cfg
  modelDigest: b10879b8b9af647cb14146b3bf168b13b85b365deb35f18fd4e105e70b930ccd
  states: 677
  held:
    - TypeOK
    - RefusalHasNoData
    - ReadAtMonotone
    - NoLostInvalidation
  broke: []
  unchecked: []
---
# Show an issue's linked GitHub work

An issue can link outside GitHub issues and pull requests (`external` on
the card). The issue page shows them as one quiet chip in the property
row: the GitHub mark, the first pull request's number, its check roll-up,
and `+N` for the other links. Pressing it opens a 440px side sheet with
each pull request (title, `repo#n · state · commits`, the checks and how
long each took, review and conflicts) and the linked GitHub issues.

GitHub owns every one of these facts. Nessa keeps only the links on the
issue, and the gateway keeps what it last read in memory, never on disk.
Only the person who holds the gateway's GitHub sign-in reads through it;
Cedar's `readGithub` decides that, and agents are not allowed it.

## What reads GitHub, and when

The board and the list never read GitHub. Only an issue's page or peek
asks, and only when the issue has GitHub links, with
`issues.getGithub {issueId, refresh}`; the chip shows the first pull
request's roll from that answer, and the sheet shows the same answer. The gateway's side, its held read,
its one fetch per issue, the rate limit and the sign-in generation, is in
[Read an issue's linked GitHub work](../../gateway/issue-linked-work.md).
When a fetch reads something new, every follow of the project tells its owner
which issues were read again last, each with a mark (`github` of
`issues.follow`). The window compares the marks with the ones it saw, and a
sheet whose mark is new asks again.

```mermaid
sequenceDiagram
    participant W as Sheet
    participant G as Gateway
    participant L as LinkedWork
    participant H as GitHub
    W->>G: issues.getGithub(issue, cached), seq 3
    G->>L: read(issue)
    alt held read is fresh
        L-->>G: held read
    else no fetch running
        L->>H: issue, timeline, pull, check runs, reviews
        H-->>L: answers
        L-->>G: new read, readAtMs now
        L-)G: changed, wake the project's feeds
        G-)W: the issue with a new mark, on other open sheets
    end
    G-->>W: read, readAtMs, fresh
    W->>W: keep only if seq 3 is the newest asked and readAtMs is not older
```

## The window's chart

```mermaid
stateDiagram-v2
    [*] --> idle
    idle --> loading: open
    loading --> fresh: answer fresh
    loading --> stale: answer not fresh
    loading --> rateLimited: rate limited, nothing held
    loading --> refused: not connected or refused
    loading --> failed: unreachable
    fresh --> revalidating: poll, refresh or new mark
    stale --> revalidating: poll, refresh or new mark
    revalidating --> fresh: answer fresh
    revalidating --> stale: answer not fresh, rate limited or unreachable
    revalidating --> refused: not connected or refused
    rateLimited --> loading: retry
    failed --> loading: retry
    refused --> loading: sign-in changed
    fresh --> idle: close
    stale --> idle: close
    revalidating --> idle: close
    refused --> idle: close
    failed --> idle: close
    rateLimited --> idle: close
```

The slice holds one sheet. Each ask takes the next sequence number; an
answer for any other number is dropped. One ask is out at a time: a
new mark or a poll that comes while one is out marks `again`, and
one more ask goes when the answer lands. A held read is replaced only by
one whose `readAtMs` is not older. A refusal drops what was held. The poll
runs only while the issue's page or peek is open, on the injected clock: 30 seconds while
a check runs, 5 minutes otherwise.

## Model coverage

[GithubSheet.tla](../../../tla/services/desktop/workspace/GithubSheet.tla)
models one opening of the sheet against a gateway whose held read only
moves forward, can be dropped when the sign-in ends, and raises a notice
each time it moves. Answers arrive in any order. It checks:

| Rule | Meaning |
|---|---|
| RefusalHasNoData | A refused sheet shows nothing read. |
| ReadAtMonotone | What the sheet shows never goes back to an older read. |
| NoLostInvalidation | An open sheet that shows something older than the gateway's read always has a new mark, an ask, or an owed ask on its way. |

The gateway's rules are checked in
[IssueLinkedWork.tla](../../../tla/services/gateway/IssueLinkedWork.tla).
The page's configuration stays inside the checker's bound (two asks, two
gateway reads). The same spec was also run with TLC directly at four asks
and three gateway reads: 203,016 distinct states, every rule held.
Together they give the end-to-end rule: the gateway raises a notice for
every new read, and the sheet asks again for every notice. Negative
controls for both are in `scripts/state-docs/probes/issues-github.mjs`.

The reducer is also checked over every sequence of seven events in
`src/desktop/issues/model/github-sheet.test.ts`. In a browser,
`verification/desktop/scripts/issues-github.mjs` opens the chip and the
sheet in both themes, and the conversation stress check's `github` step
reads a mirrored issue's linked work from a fake GitHub, sees a running
check pass after a read that asks GitHub now, and sees the
follow's new mark.
