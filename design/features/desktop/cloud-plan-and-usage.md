# Plan and usage in Accounts

## User intent

Saurav (2026-12-22): the Library shows only artifacts, and "Nessa Cloud, like
seeing these details about how much it's published and what's copied and shown
could be in a different place". "We already have Nessa Cloud details in
accounts." So Settings › Accounts › Nessa Cloud says which plan the person is
on, how much of it they have used, and whether their artifacts are synced. It
lists no pages.

A person comes here to answer "am I about to run out?" and to turn syncing on or
off. They must not see another account's numbers, a figure that says there is
room when there is none, or a switch that claims a change that did not happen.

## Sources

- The numbers, the plan and whether publishing is paused: `UsageSource`. Whether
  artifacts are synced: `CopiesSource`. Both are ports of
  [what the desktop's cloud screens read](cloud-contract.md), which owns the
  order of reads and presses (`CLOUDUI-001` to `CLOUDUI-004`) and its state
  search. This feature adds no second state machine: what the group says and offers is one
  pure function of those reads and the open change (`account-cloud.ts`), checked
  over every combination of answers, refusals and changes.
- In a window on a gateway, `UsageSource` is the gateway's `nessaCloud.usage`
  (`src/desktop/cloud/adapters/gateway/usage.ts`), and the gateway asks Nessa
  Cloud for it each time ([its own rules](../gateway/nessa-cloud-usage.md)).
- Which account is connected: `nessaCloud.status`
  ([sign-in](nessa-cloud-sign-in.md)).
- The limits themselves are Nessa Cloud's and change there with no release.

## Requirements

- **CLOUDPLAN-001**: The line under Nessa Cloud names the account and the plan the usage source answered. While publishing is paused it says so in place of the plan. Until usage is read, and when it could not be read, it names no plan. The plan of the sign-in is never named.
  Required scenarios: plan-line, paused, no-usage-source
- **CLOUDPLAN-002** [property]: Published pages, live time and synced data each show what is used and the limit in one unit. A figure is rounded down, and never reads as the limit's own text before the limit is reached, even when the limit is no whole tenth, and use below a tenth shows as "<0.1". No limit shows the figure alone. A figure at or past its limit is marked.
  Required scenarios: units, tenths, never-full-early, no-limit, at-the-limit
- **CLOUDPLAN-003**: The numbers belong to the connected account, and are asked from the environment whose account is shown. They are gone once it disconnects or the vault locks, and an answer that was asked for another account is never shown. A read refused because the vault is locked or the session ended, or answered for another account, takes them away and asks again who is connected, every time. A new sign-in reads them again, for the same account too.
  Required scenarios: disconnected, another-account, another-environment, vault-locked
- **CLOUDPLAN-004**: While usage is being read its space is kept, so nothing below moves. A failed read says why with one Try again, or Sign in when the session ended; a failed later read keeps the last numbers above that line. One outage is said once for the whole group, and its Try again reads all of it.
  Required scenarios: reading, failed-read, session-ended, failed-reread, said-once
- **CLOUDPLAN-005**: No switch is drawn until it is known whether artifacts are synced. The switch, and Try again on a change, ask for the vault first and send one change, however often they are pressed. It rests until a read made after the change is answered, and the keyboard stays on the row's control meanwhile. A refusal says why and shows the real state, until something newer is heard. An answer that was lost says it may have changed, whatever a later try was refused for, and offers to send the same change again.
  Required scenarios: unread, turn-off, vault-asked, vault-declined, refused, lost-answer, keeps-focus, cloud-full
- **CLOUDPLAN-006**: The preview of Settings shows the account's plan, three figures and the sync switch, turning syncing off takes the storage figure to 0, and the figures stand in one row at the normal width and stay inside a narrow one.
  Required scenarios: preview-window, preview-window-webkit
  Tier: full

- **CLOUDPLAN-007**: A window on a gateway shows what Nessa Cloud answered through the gateway, and each of the gateway's refusals as its own reason. It asks again when the window is returned to.
  Required scenarios: gateway-answer, gateway-refusals, read-again-on-return, real-window
- **CLOUDPLAN-008**: Published and Storage close Settings and open the Library's Artifacts showing only those. A figure is no link in a window whose Library can't tell which artifacts it counts.
  Required scenarios: counted-artifacts, nothing-to-filter-by

## Alternatives

- The plan from the sign-in token beside the numbers. The token says who someone
  is and is as old as the sign-in, so the plan and its limits could disagree.
- A page of its own for usage. Three figures do not need one, and the account is
  already here.
- Moving the switch back at once when the answer is lost. It may have happened,
  so the row says it doesn't know.

- A search result of its own for "Sync my artifacts". The row is drawn only for a
  connected account, so the words find the Nessa Cloud row, which is always there
  and is where someone signs in.
- "MiB" and "GiB". The mock and Nessa Cloud's limits say MB and GB for the same
  binary sizes, and used and limit are always in the same unit.

## Plan

- [x] `model` Units, rounding, words and the switch in `cloud-usage.ts`, `cloud-sync.ts` and `account-cloud.ts` in `src/desktop/settings/model`.
- [x] `accounts` The figures and the switch in `src/desktop/settings/ui/cloud-usage.tsx`, on the stand-ins.
- [x] `library` Published and Synced open the Library's Artifacts with its Where filter set.
- [x] `gateway` `nessaCloud.usage` answered from Nessa Cloud, its desktop adapter, and an end-to-end story through a real gateway against a stand-in cloud.
- [ ] `unlock` "Who can unlock my things" from the vault, under the sync switch.
