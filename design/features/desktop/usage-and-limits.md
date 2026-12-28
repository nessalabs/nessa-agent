# Usage and cost limits in the desktop

## User intent

An organization admin opens Settings › Usage and limits and sees what
the organization spent in a period, by team and by person: cost and limit
only, with nothing else in the table. The admin sets, changes or removes
a cost limit on the organization, a team or a person, from that table or
from a team's page. When a limit ends a turn, the chat says so in one line.
A member sees none of the amounts.

The limits, their counters and who may read them are the gateway's
(`design/features/gateway/budget-limits.md`,
`docs/state/services/gateway/cost-limits.md`). The window reads
`budgets.list` and `usage.getSummary`, shows what they answer, and sends
`budgets.set` and `budgets.delete` naming the revision it read. The mock Saurav
approved on 2026-12-06 is `claude.ai/artifact/KBKmxmKdrysJJpBZJhL8Bj`; the
window's own chart is
[the state page](../../../docs/state/services/desktop/workspace/usage-limits.md).

## Requirements

- **USAGE-001** [property]: The limit editor sends one change at a time. An answer to an older change moves nothing, a refusal keeps the scope, the period and what was typed, a change is sent only for an amount that parses to cents, nothing but its own answer moves a change in flight, and every limit the gateway holds opens as an amount Save accepts.
- **USAGE-002**: A change names the revision the window last read or learned and a request id minted once for that change; after a refusal or a settle the limits are read again, and `revision_moved` shows as "changed just now".
  Required scenarios: names-revision-and-one-request-id, rereads-after-refusal
- **USAGE-003**: A limit shows its share as a percent, with no meter, in a row, on the team page and under the total ("64% of $2,000"); the team page also names its amount and period ("$5 a day"); what was spent and the reset day show in the editor. A scope with a day and a month limit shows the fuller one.
  Required scenarios: quiet-limit-cell, editor-shows-detail
  Tier: pr
- **USAGE-004**: The period and the grouping are each one button that names the current choice and opens the others; picking one reads that window or grouping, and an answer to an older pick is not shown.
  Required scenarios: one-button-filters, older-read-dropped
- **USAGE-005**: Rows are the gateway's: the cost and the limit of each team or person, sorted by cost, with no counts of chats or tasks, a team row opening its people; the days of the period are drawn as bars from one organization total per UTC day.
  Required scenarios: rows-as-answered, team-opens-people, bars-per-day
- **USAGE-006** [property]: The gateway decides who sees usage and limits, and the window keeps no copy of who is an admin. Settings shows the Usage and limits tab, and finds it in search, only once the gateway has answered a limits read with anything but forbidden. The window asks when it connects and again each time Settings opens, and keeps showing the last answer while it asks, so the tab strip does not move under an admin. It is the same limits read the pages show, so the tab and its page never disagree; a read that fails for another reason still shows the tab, which offers Try again. When the gateway refuses the reads as forbidden the tab is not shown, an open tab says only an admin sees usage, and the team page shows no cost limit section and no cost limit item.
  Required scenarios: tab-follows-refusal, member-sees-no-tab, admin-sees-tab, asked-again-on-open, one-limits-read, member-sees-no-amounts
  Tier: pr
- **USAGE-007**: A turn the gateway ended as `budgetExhausted` shows one line naming whose limit it was, with Change limit only where the window may open Usage and limits.
  Required scenarios: chat-line, chat-wire, chat-line-in-transcript
- **USAGE-008**: A read the tab or the team page's cost limit section depends on that fails for any reason but forbidden shows one line with Try again, which asks again for every read that failed; limits cannot be changed until the limits read answers. Limits that could not be read again after a change are treated as unread, not shown as they were.
  Required scenarios: limits-read-retried, team-limit-read-retried, limits-reread-retried
- **USAGE-009**: A team or person with no name to show is called in words, never by its ID: "Deleted team" and "Former member" when the lists were read and it is not in them, "Unnamed team" and "Unnamed person" when they could not be read. Rows wait while the names are being read. A row for a team or person that is gone opens nothing and takes no limit.
  Required scenarios: gone-in-words, unread-is-not-gone, rows-wait-for-names

## Plan

- [x] `model` Money, limits, the editor step and the UTC windows as pure functions in `src/desktop/usage/model`.
- [x] `filter` A quiet tone for `ChoiceMenu`, the one button-then-menu control.
- [x] `tab` `usage-gateway.ts`, the Usage and limits tab and the limit editor.
- [x] `team-page` Cost limit section and the person menu item.
- [x] `chat-line` `costLimitWords`, the words a chat shows.
- [x] `chat-wire` A turn with `SessionMessage.budgetExhausted` ends on the line in the transcript, drawn like the other turn endings, with no Send again and no Failed mark; Change limit opens Usage and limits only when the gateway answered the limits read. Checked by `turn-outcomes.mjs` (`terminals`) and `verification/eval/enterprise/stories/budget-exhausted-window.ts`.
- [x] `eval` Stories `usage-tab-admin.ts`, `usage-limits-set.ts`, and `budget-exhausted-window.ts` in `verification/eval/enterprise/stories/` replace stress steps `usageTab` and `budgetExhausted`, including checking `[data-usage-total]` against `usage.getSummary` and verifying the budget stop line in the window.

## Verification

- `src/desktop/usage/model/*.test.ts`, `src/desktop/usage/ui/usage-ui.test.tsx`, `src/desktop/settings/ui/usage-tab.test.tsx`, `src/desktop/settings/adapters/usage-gateway.test.ts`.
- Eval stories in `verification/eval/enterprise/stories/`, an owner's window on a running gateway: `usage-tab-admin.ts` (USAGE-006 `admin-sees-tab`: the tab opens and the period is one button), `usage-limits-set.ts` (USAGE-003 `quiet-limit-cell`: the tab's total matches `usage.getSummary`, the organization's monthly limit set and removed from the tab, a team's daily limit set from its page, each checked on the gateway's `budgets.list`, and no meter), `budget-exhausted-window.ts` (USAGE-007 `chat-wire`: a team turn over its daily limit shows `[data-usage-stop="team"]` in the window, and removing the limit lets the next turn succeed).
- The window over a fake gateway for screenshots: `verification/desktop/fixtures/cost-limits/`.
