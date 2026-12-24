---
id: gateway-issue-linked-work
title: Read an issue's linked GitHub work
kind: statechart
status: implemented
parent: gateway
summary: The gateway reads an issue's pull requests, checks and linked GitHub
  issues for the person who holds the GitHub sign-in, keeps one in-memory read
  per issue made by one fetch at a time within one sign-in generation, holds
  back while GitHub's rate limit answers, and tells who follows the issues when a read
  changed.
sources:
  - docs/state/tla/services/gateway/IssueLinkedWork.tla
  - crates/nessa-issues/src/domain/linked_work.rs
  - crates/nessa-issues/src/application/linked_work.rs
  - crates/nessa-issues/src/infrastructure/cedar/policies.cedar
  - crates/nessa-gateway-work/src/issues/linked.rs
  - crates/nessa-gateway/src/product/following/issues.rs
  - crates/nessa-server/src/composition/issues.rs
  - crates/nessa-server/src/composition/issue_linked_work.rs
  - crates/nessa-server/src/composition/github_relay.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueLinkedWork.tla
  config: tla/services/gateway/IssueLinkedWork.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T08:11:47.019Z
  config: tla/services/gateway/IssueLinkedWork.cfg
  modelDigest: abc197a86c24baa7630ea24ea560001f4eb2270d1518b3e535f8dd6b2303d793
  states: 427
  held:
    - SingleFlight
    - GenerationFence
    - BudgetRespected
    - NoLostInvalidation
    - WebhookHonoured
    - AnswerHonoursWebhook
  broke: []
  unchecked: []
---
# Read an issue's linked GitHub work

An issue links outside GitHub issues and pull requests (`external`). The
issue page's GitHub sheet ([Show an issue's linked GitHub work](../desktop/workspace/issues-github-sheet.md))
shows what GitHub says about them. GitHub owns every one of those facts.
Nessa keeps only the links on the issue. The gateway keeps what it last
read in memory, never on disk, and `LinkedWork` in `nessa-issues` is its
one owner.

## Who may read

`issues.getGithub` is a person's method. The person must be allowed the
issue's project, and Cedar's `readGithub` must permit them: the principal
is in the issue's owner (`principal in resource.owner`, in the same
organization) and holds the gateway's GitHub sign-in. The issue's owner is a
`NessaIssues::Owner` entity, `person:<id>` or `group:<id>`; a person's only
parent is their own `person:` owner until group ownership is turned on.
Agents are never permitted it; they read GitHub through their own tools.

## What one fetch reads

For each linked GitHub reference the fetch reads the issue. A pull request
is kept as one. A plain issue is kept as a linked issue, and its timeline
gives the pull requests that cross-reference it. Then each pull request
is read with its check runs and its combined commit status (both on its
head commit; each status context counts as one check) and its reviews. Timelines,
check runs and reviews are read page by page, up to ten pages of 100 each.
At most 10 pull requests and 50 checks each are kept, with `truncated` past
that. The roll-up and `checking` are worked out from every run read, before
the checks shown are cut: merged, else failed when any check failed, else
running when any check runs or is queued or the runs were too many to read,
else passed, else no checks. `checking` (not merged, and a check runs or is
queued, or the runs were too many to read) sets the faster freshness and
poll. A review decision is claimed only from every review; past ten pages
it is `unknown`.

## The held read

```mermaid
stateDiagram-v2
    [*] --> empty
    empty --> fetching: ask
    fetching --> fresh: GitHub answered, same generation
    fetching --> empty: unreachable, or the generation changed
    fetching --> limited: rate limited
    fresh --> stale: 30 s while a check runs, else 5 min
    stale --> fetching: ask
    fresh --> stale: a webhook for one of its repositories
    limited --> stale: a minute passed, something held
    limited --> empty: a minute passed, nothing held
    fresh --> empty: sign-in ended or vault locked
    stale --> empty: sign-in ended or vault locked
```

- **One fetch per issues.** An ask that finds a fetch running waits for it
  and takes its answer. At most four fetches run across all issues.
- **Fresh is the gateway's call.** `cached` takes a held read while it is
  fresh. `now` reads again unless the held read is under 10 seconds old.
- **The rate limit holds reads back.** After GitHub answers with its rate
  limit, nothing reads GitHub for a minute. An ask then gets the held read
  marked not fresh with `retryAtMs`, or `issue_source_rate_limited` when
  nothing is held.
- **A read belongs to its generation.** The sign-in generation is taken
  when a fetch starts. Every sign-in gets a new one, even the same account
  signing in again without the vault locking in between. When the sign-in ends or the vault locks, every held
  read is dropped, and a fetch from the old generation is thrown away when
  it lands. With no sign-in the answer is `issue_source_not_connected`,
  with no data.
- **A webhook is a speed-up.** A `pull_request`, `check_run`,
  `check_suite`, `workflow_run` or `pull_request_review` event for a
  repository bound to the gateway's GitHub inbox makes every held read that
  depends on that repository stale, and gives each such issue a new mark, which
  the project's follows tell. A held read depends on the issue's links and on the
  repositories of the pull requests and issues it found, so a pull request
  opened from another repository counts. It reads nothing itself; the next
  ask fetches. A fetch takes the webhook count when it starts, so what a
  fetch running when a webhook lands reads is held but not fresh, and the
  ask waiting on that fetch is answered not fresh too. Polls stay the
  freshness authority: a webhook that never comes only leaves the read to
  go stale on time.
- **Every read shares one budgets.** The reads go through the token's
  budget and answer cache ([Share one GitHub budget and answer cache per sign-in](github-read-budget.md)),
  with the agents' reads and the issue sync: nothing is sent while GitHub's
  rate limit holds reads back, and each unchanged part comes back as a 304.
- **A new read is told.** When a fetch reads something different from what
  was held, `LinkedWork` records the issue as changed and wakes the
  project's follows. Each tells its owner the issues read again last, newest
  first, each with a mark that differs after each change. Nothing reads GitHub
  because of a mark; a sheet whose mark is new asks again and is answered from
  the held read.

```mermaid
sequenceDiagram
    participant W as Window
    participant G as Gateway
    participant L as LinkedWork
    participant H as GitHub
    W->>G: issues.getGithub(issue, cached)
    G->>G: project allowed, Cedar readGithub
    G->>L: read(owner, issue, links, cached)
    alt held read is fresh
        L-->>G: held read
    else the issue's fetch runs already
        L->>L: wait for it
        L-->>G: its read
    else
        L->>H: issue, timeline, pull, check runs, reviews
        H-->>L: answers
        L->>L: hold it if the generation is unchanged
        L-)G: changed, wake the project's follows
        G-)W: the issue with a new mark, on each follow
        L-->>G: new read
    end
    G-->>W: read, readAtMs, fresh
```

## Model coverage

[IssueLinkedWork.tla](../../tla/services/gateway/IssueLinkedWork.tla)
models GitHub's facts moving, with or without a webhook, the held read going stale, the rate limit
holding and lifting, a disconnect and reconnect, fetches that answer,
fail or hit the limit, and open sheets taking notices. It checks:

| Rule | Meaning |
|---|---|
| SingleFlight | At most one fetch runs for the issue. |
| GenerationFence | A held read is from the current sign-in generation, while signed in. |
| BudgetRespected | No fetch starts while the rate limit holds reads back. |
| NoLostInvalidation | When the held read differs from what open sheets were last told, a notice is on its way. |
| WebhookHonoured | A held read taken before the last webhook is never fresh. |
| AnswerHonoursWebhook | The ask that waited on a fetch is never told fresh past a webhook. |

Negative controls are in `scripts/state-docs/probes/issues-github.mjs`.
