---
id: desktop-workspace-usage-limits
title: See usage and set cost limits
kind: statechart
status: implemented
sourceRevision: "8fdac35e690cf63bc83772c8fbde3631352d3a63"
parent: desktop-workspace
summary: Settings › Usage and limits and a team's Cost limit section read
  budgets.list and usage.getSummary and show what they answer. A limit change is
  sent one at a time, naming the revision the window read and a request id
  minted once; the gateway alone decides whether it is saved and who may read.
  An answer to an older read or an older change moves nothing, and a refusal
  keeps what was typed.
sources:
  - design/features/desktop/usage-and-limits.md
  - src/desktop/usage/model/limit-editor.ts
  - src/desktop/usage/model/limit-editor.test.ts
  - src/desktop/usage/model/limits.ts
  - src/desktop/usage/model/usage-window.ts
  - src/desktop/usage/ui/limit-editor.tsx
  - src/desktop/usage/ui/usage-view.tsx
  - src/desktop/settings/adapters/usage-gateway.ts
  - src/desktop/settings/ui/use-limits.ts
  - src/desktop/settings/ui/usage-tab.tsx
  - src/desktop/settings/ui/teams-tab.tsx
  - src/desktop/teams/ui/use-team-read.ts
diagramLinks: {}
---

# See usage and set cost limits

An organization admin opens Settings › Usage and limits. The tab shows
what the organization spent in a period, the cost of each UTC day as bars,
and a table by team or by person with only cost and limit. A team row opens that team's people. The organization, a team and
a person can each hold a cost limit for a day and for a month. A team's page
has a Cost limit section, and a person's ⋯ menu there and in People has Set cost limit….

The gateway's side is [cost limits](../../gateway/cost-limits.md). The
requirements are in `design/features/desktop/usage-and-limits.md`.

## One owner for each fact

| Fact | Owner | The window |
| --- | --- | --- |
| Which limits exist, their amounts, what was spent and when they reset | the gateway's budget store | shows `budgets.list` at its revision |
| Whether a change is saved | the gateway (`budgets.set`, `budgets.delete`) | sends it at the revision it read and shows the refusal |
| Cost per team, person and day | the gateway (`usage.getSummary`) | shows the rows and totals as answered, sorted by cost |
| Who may read usage and limits | the gateway | shows "Only an admin of this organization sees usage." on `not_allowed`, and no Cost limit section |
| Which period and grouping are shown | the tab | one button each, naming the choice |
| What is typed in the editor | the limit editor | kept through a refusal |
| The revision a change names | `useLimits` | the larger of the last read and the last change's answer |

The window never works out whether a limit is reached before the gateway
says what was spent, never adds rows up into a total, and never decides
whether an amount is allowed beyond it being dollars and cents.

## The limit editor

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Editing: open a scope / period and amount of its fuller limit
    Editing --> Editing: type, or switch day and month
    Editing --> Editing: open another scope
    Editing --> Closed: cancel or dismiss
    Editing --> Sending: Save with an amount in dollars and cents / seq + 1
    Editing --> Sending: Remove limit / seq + 1
    Sending --> Closed: settled with this seq / limits read again
    Sending --> Editing: refused with this seq / reason shown, scope, period and draft kept, limits read again
    Sending --> Sending: any other event, or an answer with an older seq / dropped
```

While a change is in flight nothing else moves the editor: typing, opening
another scope, cancelling and an answer to an older change are all dropped.
Save does nothing for a draft that is not dollars and cents. A
`revision_moved` reads "Limits changed just now. Try again.", and the next
Save names the revision read after the refusal.

## A read and what it shows

```mermaid
stateDiagram-v2
    [*] --> Reading: open the tab, pick a period, a grouping or a team
    Reading --> Shown: answer for the key asked, newer than the one shown
    Reading --> Reading: answer for another key or an older ask / dropped
    Reading --> Unread: failed / "Usage couldn’t be read." with Try again
    Reading --> Refused: forbidden / only the admin line is shown
    Unread --> Reading: Try again / every failed read is asked again
    Shown --> Unread: reading the same key again failed / limits are hidden, Try again shown
    Shown --> Reading: another pick, or a limit change settled or was refused
```

The tab reads the summary, the limits, the day bars, the teams and the people.
Each of them follows this chart, and the tab shows one Try again line for all
that failed, so no read can fail without a way back. Limits cannot be changed
until the limits read answers. A read keeps what it showed when reading the
same key again fails and carries that failure (`stale` in `team-reads.ts`), so
the reread after a change cannot fail unseen: limits that are stale are hidden
like limits never read. The team page's cost limit section shows the
same line for its limits read.

A read is keyed by the period's two UTC dates, the grouping and the team. A
pick changes the key, so an answer asked for the pick before is never shown
(`useTeamRead`, the rule Settings › Teams already follows in
[team owners](team-owners.md)). The day bars ask one organization total per
UTC day, six at a time, and none for Today.

## Who is shown the tab

```mermaid
stateDiagram-v2
    [*] --> Unknown: the window connects with Teams on / one limits read is asked
    [*] --> Open: no gateway
    Unknown --> Open: the read answers, or fails for a reason other than forbidden
    Unknown --> Closed: the read is refused as forbidden
    Open --> Closed: asked again when Settings opens / refused as forbidden
    Closed --> Open: asked again when Settings opens / answered
```

The gateway owns who may see usage and limits (`usage.manage`); the window has no fact of its own about who is an admin.
The window asks the limits when it connects and again each time Settings
opens, showing the last answer while it asks so the tab strip is settled
before a person reaches the organization's tab. That read is the one limits read of the window
(`useLimits`, held by `TeamsProvider`): the tab strip, the Usage and limits tab
and the team page all show it, so a Try again on a page and the tab's gate
cannot disagree. The
tab strip and Settings search list Usage and limits only while the answer is
Open (`usageAccess` in `src/desktop/usage/model/usage-access.ts`). Unknown
hides the tab, so a member never sees it appear and go. The tab itself still
shows the admin line when a read is refused while it is open.

## Verification

The editor's reducer is small enough to check whole.
`src/desktop/usage/model/limit-editor.test.ts` walks every state reachable
in six events from two scopes, two periods and parsable and unparsable
drafts, and holds on each step: the sequence number rises only when a change
is sent; a change in flight is moved only by its own answer; a refusal keeps
the scope, the period and the draft; a sent amount is the draft in cents.
The page tests in `src/desktop/usage/ui/usage-ui.test.tsx` and
`src/desktop/settings/ui/usage-tab.test.tsx` cover the dropped older read,
the reread after a refusal and the member's view. The eval stories
`usage-limits-set.ts` and `usage-tab-admin.ts` in
`verification/eval/enterprise/stories/` set and remove limits from the window
against a real gateway; eval story `verification/eval/enterprise/stories/usage-limits-set.ts` checks the tab's total and limits end to end.

A turn the gateway ended as `budgetExhausted` ends on one line in the chat
("This team reached its cost limit.") in place of its Failed mark and its
Send again, with Change limit only when the window may open Usage and limits.
`turn-outcomes.mjs` checks it in the browser and stress step
`budgetExhausted` checks it against a real gateway.

## Model coverage

Disposition: shared owner model. The reads go through `useTeamRead`, whose rules (`ShownIsNewest`, `ShownIsOwnKey`) and whose change-at-the-revision-read rule (`SavedFromCurrent`) are checked there. [desktop-workspace-team-owners](team-owners.md)

Excluded: The limit editor's own steps are not in that model. They are checked whole by the reducer's reachable-state test named under Verification. The gateway's counters and refusals are owned by the cost limits page.
